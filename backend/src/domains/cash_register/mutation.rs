use async_graphql::{Context, Object};
use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    CashEntryCategory, CashRegisterEntry, CashRegisterEntryRow,
    PettyCashFund, ReconcilePettyCashInput, RecordCashInInput, RecordCashOutInput,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct CashRegisterMutation;

#[Object]
impl CashRegisterMutation {
    /// Record a cash disbursement (cash out).
    /// Categories: emergency_purchase, utilities, food, petty_cash_draw, other.
    async fn record_cash_out(
        &self,
        ctx: &Context<'_>,
        input: RecordCashOutInput,
    ) -> AppResult<CashRegisterEntry> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        if input.amount_cents <= 0 {
            return Err(AppError::BadRequest("Amount must be greater than zero.".into()).extend());
        }

        // Disallow cash_in categories via this mutation
        if matches!(
            input.category,
            CashEntryCategory::PatientPayment | CashEntryCategory::PettyCashReplenishment
        ) {
            return Err(AppError::BadRequest(
                "Use the billing payment flow for patient payments, and reconcilePettyCash for replenishments.".into()
            ).extend());
        }

        let today = chrono::Local::now().date_naive();
        if input.date > today {
            return Err(AppError::BadRequest("Date cannot be in the future.".into()).extend());
        }

        // "Other" category requires a description
        if input.category == CashEntryCategory::Other && input.description.as_ref().map_or(true, |d| d.trim().is_empty()) {
            return Err(AppError::BadRequest("Description is required when category is Other.".into()).extend());
        }

        let recorded_by = Uuid::parse_str(&claims.sub).ok();
        let date = input.date;
        let entry_id = Uuid::new_v4();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"INSERT INTO cash_register_entries
                 (id, branch_id, entry_type, category, amount_cents, description, reference_type, source, date, recorded_by)
               VALUES ($1, $2, 'cash_out', $3, $4, $5, 'manual', 'manual', $6, $7)"#,
            entry_id,
            input.branch_id,
            input.category as CashEntryCategory,
            input.amount_cents,
            input.description,
            date,
            recorded_by,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // If this is a petty cash draw, deduct from the fund balance
        if input.category == CashEntryCategory::PettyCashDraw {
            sqlx::query!(
                r#"UPDATE petty_cash_fund
                   SET balance_cents = balance_cents - $1, updated_at = NOW()
                   WHERE ($2::uuid IS NULL AND branch_id IS NULL) OR branch_id = $2"#,
                input.amount_cents,
                input.branch_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        let row = fetch_entry(pool, entry_id).await.gql()?;

        let _ = audit(
            pool,
            recorded_by,
            Some(claims.name.as_str()),
            "created", "cash_register_entry",
            Some(&entry_id.to_string()),
            None,
            Some(&format!(
                "Cash out ₱{:.2} — {:?}",
                input.amount_cents as f64 / 100.0,
                input.category,
            )),
        ).await;

        Ok(row.into())
    }

    /// Reconcile / replenish the petty cash fund.
    /// Records a cash_out entry (petty_cash_replenishment) and resets the fund balance.
    async fn reconcile_petty_cash(
        &self,
        ctx: &Context<'_>,
        input: ReconcilePettyCashInput,
    ) -> AppResult<PettyCashFund> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims  = app_ctx.require_role("admin").gql()?;
        let pool    = ctx.data_unchecked::<PgPool>();

        if input.replenishment_amount_cents <= 0 {
            return Err(AppError::BadRequest("Replenishment amount must be greater than zero.".into()).extend());
        }

        let recorded_by = Uuid::parse_str(&claims.sub).ok();
        let today: NaiveDate = chrono::Local::now().date_naive();
        let entry_id = Uuid::new_v4();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Record the replenishment as a cash_out entry (money leaves the main cash drawer
        // to top up the petty cash fund)
        sqlx::query!(
            r#"INSERT INTO cash_register_entries
                 (id, branch_id, entry_type, category, amount_cents, description, reference_type, source, date, recorded_by)
               VALUES ($1, $2, 'cash_out', 'petty_cash_replenishment', $3, $4, 'petty_cash_reconciliation', 'petty_cash_reconciliation', $5, $6)"#,
            entry_id,
            input.branch_id,
            input.replenishment_amount_cents,
            input.notes,
            today,
            recorded_by,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Upsert the petty cash fund — reset balance to replenishment amount
        let existing_id: Option<Uuid> = sqlx::query_scalar!(
            r#"SELECT id FROM petty_cash_fund
               WHERE ($1::uuid IS NULL AND branch_id IS NULL) OR branch_id = $1
               LIMIT 1"#,
            input.branch_id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let fund_id = if let Some(eid) = existing_id {
            sqlx::query!(
                r#"UPDATE petty_cash_fund
                   SET balance_cents              = $1,
                       replenishment_amount_cents = $1,
                       last_reconciled_at         = NOW(),
                       updated_at                 = NOW()
                   WHERE id = $2"#,
                input.replenishment_amount_cents,
                eid,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
            eid
        } else {
            let new_id = Uuid::new_v4();
            sqlx::query!(
                r#"INSERT INTO petty_cash_fund
                     (id, branch_id, balance_cents, replenishment_amount_cents, last_reconciled_at)
                   VALUES ($1, $2, $3, $3, NOW())"#,
                new_id,
                input.branch_id,
                input.replenishment_amount_cents,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
            new_id
        };

        let fund = sqlx::query!(
            r#"SELECT id, branch_id, balance_cents, replenishment_amount_cents,
                      last_reconciled_at, updated_at
               FROM petty_cash_fund WHERE id = $1"#,
            fund_id,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        let _ = audit(
            pool,
            recorded_by,
            Some(claims.name.as_str()),
            "updated", "petty_cash_fund",
            Some(&fund.id.to_string()),
            None,
            Some(&format!(
                "Replenished ₱{:.2}",
                input.replenishment_amount_cents as f64 / 100.0,
            )),
        ).await;

        Ok(PettyCashFund {
            id:                         fund.id,
            branch_id:                  fund.branch_id,
            balance_cents:              fund.balance_cents,
            replenishment_amount_cents: fund.replenishment_amount_cents,
            last_reconciled_at:         fund.last_reconciled_at,
            updated_at:                 fund.updated_at,
        })
    }

    /// Record a cash-in entry manually (e.g. miscellaneous income not tied to an invoice).
    /// Patient payments are auto-recorded via the billing payment flow.
    async fn record_cash_in(
        &self,
        ctx: &Context<'_>,
        input: RecordCashInInput,
    ) -> AppResult<CashRegisterEntry> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims  = app_ctx.require_role("admin").gql()?;
        let pool    = ctx.data_unchecked::<PgPool>();

        if input.amount_cents <= 0 {
            return Err(AppError::BadRequest("Amount must be greater than zero.".into()).extend());
        }

        let today = chrono::Local::now().date_naive();
        if input.date > today {
            return Err(AppError::BadRequest("Date cannot be in the future.".into()).extend());
        }

        let recorded_by = Uuid::parse_str(&claims.sub).ok();
        let entry_id = Uuid::new_v4();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"INSERT INTO cash_register_entries
                 (id, branch_id, entry_type, category, amount_cents, description, reference_type, source, date, recorded_by)
               VALUES ($1, $2, 'cash_in', 'other', $3, $4, 'manual', 'manual', $5, $6)"#,
            entry_id,
            input.branch_id,
            input.amount_cents,
            input.description,
            input.date,
            recorded_by,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        let row = fetch_entry(pool, entry_id).await.gql()?;

        let _ = audit(
            pool,
            recorded_by,
            Some(claims.name.as_str()),
            "created", "cash_register_entry",
            Some(&entry_id.to_string()),
            None,
            Some(&format!("Manual cash in ₱{:.2}", input.amount_cents as f64 / 100.0)),
        ).await;

        Ok(row.into())
    }
}

// ── Helper ────────────────────────────────────────────────────────────────────

async fn fetch_entry(pool: &PgPool, id: Uuid) -> Result<CashRegisterEntryRow, AppError> {
    sqlx::query_as_unchecked!(
        CashRegisterEntryRow,
        r#"SELECT
             cre.id,
             cre.branch_id,
             cre.entry_type   AS "entry_type: CashEntryType",
             cre.category     AS "category: CashEntryCategory",
             cre.amount_cents,
             cre.description,
             cre.reference_type,
             cre.reference_id,
             cre.source,
             cre.date,
             cre.recorded_by,
             u.first_name || ' ' || u.last_name AS recorded_by_name,
             cre.voided_at,
             cre.created_at
           FROM cash_register_entries cre
           LEFT JOIN users u ON u.id = cre.recorded_by
           WHERE cre.id = $1"#,
        id,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::Database)
}
