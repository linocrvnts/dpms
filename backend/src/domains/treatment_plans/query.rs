use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{TreatmentPlan, TreatmentPlanFilter, TreatmentPlanPage, TreatmentPlanRow};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct TreatmentPlanQuery;

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Count completed sessions for a plan (lines linked to this plan_id).
async fn count_sessions(pool: &PgPool, plan_id: Uuid) -> Result<i32, AppError> {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_record_lines WHERE plan_id = $1",
        plan_id
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::Database)?
    .unwrap_or(0);
    Ok(count as i32)
}

pub async fn build_plan(pool: &PgPool, row: TreatmentPlanRow) -> Result<TreatmentPlan, AppError> {
    let completed_sessions = count_sessions(pool, row.id).await?;
    Ok(TreatmentPlan::build(row, completed_sessions))
}

// ── Queries ───────────────────────────────────────────────────────────────────

#[Object]
impl TreatmentPlanQuery {
    async fn treatment_plan(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<TreatmentPlan> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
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
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Treatment plan {} not found", id)).extend())?;

        let plan = build_plan(pool, row).await.gql()?;

        let _ = audit(
            pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed",
            "treatment_plan",
            Some(&plan.id.to_string()),
            plan.patient_name.as_deref(),
            Some("Viewed treatment plan"),
            app_ctx,
        )
        .await;

        Ok(plan)
    }

    async fn treatment_plans(
        &self,
        ctx: &Context<'_>,
        filter: Option<TreatmentPlanFilter>,
    ) -> AppResult<TreatmentPlanPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(TreatmentPlanFilter {
            patient_id: None,
            treatment_id: None,
            status: None,
            page: None,
            page_size: None,
        });
        let page = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as!(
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
               WHERE
                 ($1::uuid IS NULL OR tp.patient_id = $1)
                 AND ($2::uuid IS NULL OR tp.treatment_id = $2)
                 AND ($3::text IS NULL OR tp.status = $3)
               ORDER BY tp.created_at DESC
               LIMIT $4 OFFSET $5"#,
            f.patient_id,
            f.treatment_id,
            f.status,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM treatment_plans tp
               WHERE ($1::uuid IS NULL OR tp.patient_id = $1)
                 AND ($2::uuid IS NULL OR tp.treatment_id = $2)
                 AND ($3::text IS NULL OR tp.status = $3)"#,
            f.patient_id,
            f.treatment_id,
            f.status
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(build_plan(pool, row).await.gql()?);
        }

        let _ = audit(
            pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed",
            "treatment_plan",
            None,
            None,
            Some("Listed treatment plans"),
            app_ctx,
        )
        .await;

        Ok(TreatmentPlanPage {
            items,
            total,
            page,
            page_size,
        })
    }
}
