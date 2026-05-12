use async_graphql::{Context, Object};
use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    CashEntryCategory, CashEntryType, CashRegisterEntryRow,
    CashRegisterFilter, CashRegisterPage, CashRegisterSummary, PettyCashFund,
};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct CashRegisterQuery;

#[Object]
impl CashRegisterQuery {
    /// Paginated list of cash register entries with optional filters.
    /// Excludes voided entries by default.
    async fn cash_register_entries(
        &self,
        ctx: &Context<'_>,
        filter: Option<CashRegisterFilter>,
    ) -> AppResult<CashRegisterPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(CashRegisterFilter {
            branch_id:  None,
            date_from:  None,
            date_to:    None,
            entry_type: None,
            category:   None,
            page:       None,
            page_size:  None,
        });

        let page      = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(50).clamp(1, 200);
        let offset    = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as_unchecked!(
            CashRegisterEntryRow,
            r#"SELECT
                 cre.id,
                 cre.branch_id,
                 cre.entry_type      AS "entry_type: CashEntryType",
                 cre.category        AS "category: CashEntryCategory",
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
               WHERE
                 cre.voided_at IS NULL
                 AND ($1::uuid IS NULL OR cre.branch_id = $1)
                 AND ($2::date IS NULL OR cre.date >= $2)
                 AND ($3::date IS NULL OR cre.date <= $3)
                 AND ($4::cash_entry_type IS NULL OR cre.entry_type = $4)
                 AND ($5::cash_entry_category IS NULL OR cre.category = $5)
               ORDER BY cre.date DESC, cre.created_at DESC
               LIMIT $6 OFFSET $7"#,
            f.branch_id,
            f.date_from,
            f.date_to,
            f.entry_type as Option<CashEntryType>,
            f.category   as Option<CashEntryCategory>,
            page_size as i64,
            offset,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM cash_register_entries cre
               WHERE
                 cre.voided_at IS NULL
                 AND ($1::uuid IS NULL OR cre.branch_id = $1)
                 AND ($2::date IS NULL OR cre.date >= $2)
                 AND ($3::date IS NULL OR cre.date <= $3)"#,
            f.branch_id,
            f.date_from,
            f.date_to,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        Ok(CashRegisterPage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page,
            page_size,
        })
    }

    /// Daily/period summary — total cash in, expenses, internal transfers, net ("Cash to God"),
    /// and current petty cash fund balance.
    async fn cash_register_summary(
        &self,
        ctx: &Context<'_>,
        date_from:  NaiveDate,
        date_to:    NaiveDate,
        branch_id:  Option<Uuid>,
    ) -> AppResult<CashRegisterSummary> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query!(
            r#"SELECT
                 COALESCE(SUM(amount_cents) FILTER (WHERE entry_type = 'cash_in'),  0)::BIGINT AS "cash_in!: i64",
                 COALESCE(SUM(amount_cents) FILTER (WHERE entry_type = 'cash_out'), 0)::BIGINT AS "cash_out!: i64",
                 COALESCE(SUM(amount_cents) FILTER (
                   WHERE entry_type = 'cash_out'
                     AND category IN ('emergency_purchase', 'utilities', 'food', 'other')
                 ), 0)::BIGINT AS "expenses!: i64",
                 COALESCE(SUM(amount_cents) FILTER (
                   WHERE entry_type = 'cash_out'
                     AND category IN ('petty_cash_draw', 'petty_cash_replenishment')
                 ), 0)::BIGINT AS "internal_transfers!: i64"
               FROM cash_register_entries
               WHERE voided_at IS NULL
                 AND date BETWEEN $1 AND $2
                 AND ($3::uuid IS NULL OR branch_id = $3)"#,
            date_from,
            date_to,
            branch_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Petty cash balance for the branch (or clinic-wide if no branch) — real-time
        let petty_cash_balance: i64 = sqlx::query_scalar!(
            r#"SELECT COALESCE(balance_cents, 0)::BIGINT
               FROM petty_cash_fund
               WHERE ($1::uuid IS NULL AND branch_id IS NULL)
                  OR branch_id = $1
               LIMIT 1"#,
            branch_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .flatten()
        .unwrap_or(0);

        Ok(CashRegisterSummary {
            date_from,
            date_to,
            total_cash_in_cents:            row.cash_in,
            total_expenses_cents:           row.expenses,
            total_internal_transfers_cents: row.internal_transfers,
            total_cash_out_cents:           row.cash_out,
            net_cash_cents:                 row.cash_in - row.cash_out,
            petty_cash_balance_cents:       petty_cash_balance,
        })
    }

    /// Current petty cash fund state (per branch or clinic-wide).
    async fn petty_cash_fund(
        &self,
        ctx: &Context<'_>,
        branch_id: Option<Uuid>,
    ) -> AppResult<Option<PettyCashFund>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query!(
            r#"SELECT id, branch_id, balance_cents, replenishment_amount_cents,
                      last_reconciled_at, updated_at
               FROM petty_cash_fund
               WHERE ($1::uuid IS NULL AND branch_id IS NULL)
                  OR branch_id = $1
               LIMIT 1"#,
            branch_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.map(|r| PettyCashFund {
            id:                         r.id,
            branch_id:                  r.branch_id,
            balance_cents:              r.balance_cents,
            replenishment_amount_cents: r.replenishment_amount_cents,
            last_reconciled_at:         r.last_reconciled_at,
            updated_at:                 r.updated_at,
        }))
    }
}
