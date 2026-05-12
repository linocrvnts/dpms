use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{CreateTreatmentPlanInput, TreatmentPlan, TreatmentPlanRow, UpdateTreatmentPlanInput};
use super::query::build_plan;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct TreatmentPlanMutation;

// ── Helpers ───────────────────────────────────────────────────────────────────

const VALID_PAYMENT_MODES: &[&str] = &["per_session", "half_down", "deposit_balance"];

fn validate_payment_mode(mode: &str) -> Result<(), AppError> {
    if !VALID_PAYMENT_MODES.contains(&mode) {
        return Err(AppError::BadRequest(format!(
            "Invalid payment_mode '{}'. Must be one of: per_session, half_down, deposit_balance",
            mode
        )));
    }
    Ok(())
}

fn validate_pricing(input: &CreateTreatmentPlanInput) -> Result<(), AppError> {
    match input.payment_mode.as_str() {
        "per_session" => {
            if input.session_price_cents.is_none() {
                return Err(AppError::BadRequest(
                    "session_price_cents is required for per_session payment mode".to_string(),
                ));
            }
        }
        "half_down" => {
            if input.agreed_price_cents.is_none() {
                return Err(AppError::BadRequest(
                    "agreed_price_cents is required for half_down payment mode".to_string(),
                ));
            }
        }
        "deposit_balance" => {
            if input.down_payment_cents.is_none() {
                return Err(AppError::BadRequest(
                    "down_payment_cents is required for deposit_balance payment mode".to_string(),
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

async fn fetch_row(pool: &PgPool, id: Uuid) -> Result<TreatmentPlanRow, AppError> {
    sqlx::query_as!(
        TreatmentPlanRow,
        r#"SELECT tp.id, tp.patient_id, tp.treatment_id, tp.tooth_numbers,
                  tp.estimated_sessions, tp.status, tp.payment_mode,
                  tp.agreed_price_cents, tp.session_price_cents,
                  tp.down_payment_cents, tp.final_price_cents,
                  tp.down_payment_invoice_id, tp.balance_invoice_id,
                  tp.notes, tp.created_at, tp.updated_at,
                  p.first_name AS patient_first_name,
                  p.last_name AS patient_last_name,
                  t.name AS treatment_name
           FROM treatment_plans tp
           LEFT JOIN patients p ON p.id = tp.patient_id
           LEFT JOIN treatments t ON t.id = tp.treatment_id
           WHERE tp.id = $1"#,
        id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?
    .ok_or_else(|| AppError::NotFound(format!("Treatment plan {} not found", id)))
}

// ── Mutations ─────────────────────────────────────────────────────────────────

#[Object]
impl TreatmentPlanMutation {
    async fn create_treatment_plan(
        &self,
        ctx: &Context<'_>,
        input: CreateTreatmentPlanInput,
    ) -> AppResult<TreatmentPlan> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        validate_payment_mode(&input.payment_mode).gql()?;
        validate_pricing(&input).gql()?;

        // Verify treatment exists and is multi-session
        let is_multi = sqlx::query_scalar!(
            "SELECT is_multi_session FROM treatments WHERE id = $1",
            input.treatment_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| {
            AppError::NotFound(format!("Treatment {} not found", input.treatment_id)).extend()
        })?;

        if !is_multi {
            return Err(AppError::BadRequest(
                "Cannot create a treatment plan for a single-session treatment. Mark the treatment as multi-session first.".to_string(),
            )
            .extend());
        }

        let tooth_json: serde_json::Value = input
            .tooth_numbers
            .as_deref()
            .map(|s| serde_json::from_str(s).unwrap_or(serde_json::json!([])))
            .unwrap_or(serde_json::json!([]));

        let plan_id = Uuid::new_v4();

        sqlx::query!(
            "INSERT INTO treatment_plans
             (id, patient_id, treatment_id, tooth_numbers, estimated_sessions,
              payment_mode, agreed_price_cents, session_price_cents,
              down_payment_cents, notes)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
            plan_id,
            input.patient_id,
            input.treatment_id,
            tooth_json,
            input.estimated_sessions,
            input.payment_mode,
            input.agreed_price_cents,
            input.session_price_cents,
            input.down_payment_cents,
            input.notes,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Auto-generate down payment invoice for half_down and deposit_balance modes
        let down_payment_amount = match input.payment_mode.as_str() {
            "half_down" => input.agreed_price_cents.map(|p| p / 2),
            "deposit_balance" => input.down_payment_cents,
            _ => None,
        };

        if let Some(amount) = down_payment_amount {
            if amount > 0 {
                // Get treatment name for invoice line description
                let treatment_name: String = sqlx::query_scalar!(
                    "SELECT name FROM treatments WHERE id = $1",
                    input.treatment_id
                )
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                let description = match input.payment_mode.as_str() {
                    "half_down" => format!("{} — Down payment (50%)", treatment_name),
                    _ => format!("{} — Deposit", treatment_name),
                };

                // Generate invoice number
                let inv_num: i64 = sqlx::query_scalar!(
                    "SELECT nextval('invoice_number_seq')"
                )
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)
                .gql()?
                .unwrap_or(1);

                let invoice_number = format!("INV-{:06}", inv_num);
                let invoice_id = Uuid::new_v4();

                sqlx::query!(
                    "INSERT INTO invoices (id, invoice_number, patient_id, subtotal_cents, total_cents, status, notes)
                     VALUES ($1, $2, $3, $4, $4, 'pending', $5)",
                    invoice_id,
                    invoice_number,
                    input.patient_id,
                    amount,
                    format!("Auto-generated for treatment plan: {}", description),
                )
                .execute(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                sqlx::query!(
                    "INSERT INTO invoice_lines (id, invoice_id, treatment_id, quantity, unit_price_cents, line_total_cents)
                     VALUES ($1, $2, $3, 1, $4, $4)",
                    Uuid::new_v4(),
                    invoice_id,
                    input.treatment_id,
                    amount,
                )
                .execute(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                // Link invoice to plan
                sqlx::query!(
                    "UPDATE treatment_plans SET down_payment_invoice_id = $1 WHERE id = $2",
                    invoice_id,
                    plan_id,
                )
                .execute(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                // Audit the auto-generated invoice
                let claims_for_inv = app_ctx.require_auth_checked(pool).await.ok();
                let _ = audit(
                    pool,
                    claims_for_inv.as_ref().and_then(|c| Uuid::parse_str(&c.sub).ok()),
                    claims_for_inv.as_ref().map(|c| c.name.as_str()),
                    "created",
                    "invoice",
                    Some(&invoice_id.to_string()),
                    None,
                    Some(&format!("Auto-generated down payment invoice {} for treatment plan", invoice_number)),
                    app_ctx,
                )
                .await;
            }
        }

        let row = fetch_row(pool, plan_id).await.gql()?;
        let plan = build_plan(pool, row).await.gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(
            pool,
            claims.as_ref().and_then(|c| Uuid::parse_str(&c.sub).ok()),
            claims.as_ref().map(|c| c.name.as_str()),
            "created",
            "treatment_plan",
            Some(&plan.id.to_string()),
            plan.patient_name.as_deref(),
            Some(&format!("Payment mode: {}", plan.payment_mode)),
            app_ctx,
        )
        .await;

        Ok(plan)
    }

    async fn update_treatment_plan(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateTreatmentPlanInput,
    ) -> AppResult<TreatmentPlan> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        if let Some(ref mode) = input.payment_mode {
            validate_payment_mode(mode).gql()?;
        }

        let rows = sqlx::query!(
            "UPDATE treatment_plans SET
               estimated_sessions   = COALESCE($1, estimated_sessions),
               payment_mode         = COALESCE($2, payment_mode),
               agreed_price_cents   = COALESCE($3, agreed_price_cents),
               session_price_cents  = COALESCE($4, session_price_cents),
               down_payment_cents   = COALESCE($5, down_payment_cents),
               final_price_cents    = COALESCE($6, final_price_cents),
               notes                = COALESCE($7, notes),
               updated_at           = NOW()
             WHERE id = $8",
            input.estimated_sessions,
            input.payment_mode,
            input.agreed_price_cents,
            input.session_price_cents,
            input.down_payment_cents,
            input.final_price_cents,
            input.notes,
            id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .rows_affected();

        if rows == 0 {
            return Err(AppError::NotFound(format!("Treatment plan {} not found", id)).extend());
        }

        let row = fetch_row(pool, id).await.gql()?;
        let plan = build_plan(pool, row).await.gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(
            pool,
            claims.as_ref().and_then(|c| Uuid::parse_str(&c.sub).ok()),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated",
            "treatment_plan",
            Some(&plan.id.to_string()),
            plan.patient_name.as_deref(),
            Some("Treatment plan updated"),
            app_ctx,
        )
        .await;

        Ok(plan)
    }

    /// Mark a treatment plan as completed. For deposit_balance mode,
    /// final_price_cents must be provided.
    async fn complete_treatment_plan(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        final_price_cents: Option<i64>,
    ) -> AppResult<TreatmentPlan> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Fetch current plan to validate
        let current = fetch_row(pool, id).await.gql()?;

        if current.status == "completed" {
            return Err(
                AppError::BadRequest("Treatment plan is already completed".to_string()).extend()
            );
        }

        // For deposit_balance, final_price_cents is required at completion
        if current.payment_mode == "deposit_balance" && final_price_cents.is_none() {
            return Err(AppError::BadRequest(
                "final_price_cents is required when completing a deposit_balance plan".to_string(),
            )
            .extend());
        }

        sqlx::query!(
            "UPDATE treatment_plans SET
               status = 'completed',
               final_price_cents = COALESCE($1, final_price_cents),
               updated_at = NOW()
             WHERE id = $2",
            final_price_cents,
            id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Auto-generate balance invoice on completion for half_down and deposit_balance
        let balance_amount = match current.payment_mode.as_str() {
            "half_down" => {
                // Balance = agreed_price - down_payment (50%)
                current.agreed_price_cents.map(|p| p - (p / 2))
            }
            "deposit_balance" => {
                // Balance = final_price - down_payment
                let final_p = final_price_cents.or(current.final_price_cents).unwrap_or(0);
                let down_p = current.down_payment_cents.unwrap_or(0);
                if final_p > down_p { Some(final_p - down_p) } else { None }
            }
            _ => None,
        };

        if let Some(amount) = balance_amount {
            if amount > 0 {
                let treatment_name: String = sqlx::query_scalar!(
                    "SELECT name FROM treatments WHERE id = $1",
                    current.treatment_id
                )
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                let description = format!("{} — Balance payment", treatment_name);

                let inv_num: i64 = sqlx::query_scalar!(
                    "SELECT nextval('invoice_number_seq')"
                )
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)
                .gql()?
                .unwrap_or(1);

                let invoice_number = format!("INV-{:06}", inv_num);
                let invoice_id = Uuid::new_v4();

                sqlx::query!(
                    "INSERT INTO invoices (id, invoice_number, patient_id, subtotal_cents, total_cents, status, notes)
                     VALUES ($1, $2, $3, $4, $4, 'pending', $5)",
                    invoice_id,
                    invoice_number,
                    current.patient_id,
                    amount,
                    format!("Auto-generated for treatment plan completion: {}", description),
                )
                .execute(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                sqlx::query!(
                    "INSERT INTO invoice_lines (id, invoice_id, treatment_id, quantity, unit_price_cents, line_total_cents)
                     VALUES ($1, $2, $3, 1, $4, $4)",
                    Uuid::new_v4(),
                    invoice_id,
                    current.treatment_id,
                    amount,
                )
                .execute(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                sqlx::query!(
                    "UPDATE treatment_plans SET balance_invoice_id = $1 WHERE id = $2",
                    invoice_id,
                    id,
                )
                .execute(pool)
                .await
                .map_err(AppError::Database)
                .gql()?;

                // Audit the auto-generated balance invoice
                let claims_for_inv = app_ctx.require_auth_checked(pool).await.ok();
                let _ = audit(
                    pool,
                    claims_for_inv.as_ref().and_then(|c| Uuid::parse_str(&c.sub).ok()),
                    claims_for_inv.as_ref().map(|c| c.name.as_str()),
                    "created",
                    "invoice",
                    Some(&invoice_id.to_string()),
                    None,
                    Some(&format!("Auto-generated balance invoice {} for treatment plan completion", invoice_number)),
                    app_ctx,
                )
                .await;
            }
        }

        let row = fetch_row(pool, id).await.gql()?;
        let plan = build_plan(pool, row).await.gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(
            pool,
            claims.as_ref().and_then(|c| Uuid::parse_str(&c.sub).ok()),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated",
            "treatment_plan",
            Some(&plan.id.to_string()),
            plan.patient_name.as_deref(),
            Some("Treatment plan marked as completed"),
            app_ctx,
        )
        .await;

        Ok(plan)
    }
}
