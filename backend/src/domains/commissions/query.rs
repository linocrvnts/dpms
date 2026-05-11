use async_graphql::{Context, Object};
use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{CommissionLedgerEntry, CommissionLedgerEntryRow, CommissionRule, CommissionRuleRow};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct CommissionQuery;

#[Object]
impl CommissionQuery {
    /// List all commission rules (admin only).
    /// Optionally filter by is_active and/or clinical_role.
    async fn commission_rules(
        &self,
        ctx: &Context<'_>,
        is_active: Option<bool>,
        clinical_role: Option<String>,
    ) -> AppResult<Vec<CommissionRule>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let rows = sqlx::query_as_unchecked!(
            CommissionRuleRow,
            r#"SELECT cr.id, cr.treatment_id, cr.category, cr.procedure_match, cr.clinical_role,
                      cr.rate_type, cr.rate_value, cr.per_unit_type, cr.threshold_cents,
                      cr.threshold_scope, cr.formula, cr.is_active, cr.notes, cr.created_at, cr.updated_at,
                      t.name AS treatment_name, t.base_price_cents AS treatment_base_price_cents
               FROM commission_rules cr
               LEFT JOIN treatments t ON t.id = cr.treatment_id
               WHERE ($1::bool IS NULL OR cr.is_active = $1)
                 AND ($2::text IS NULL OR cr.clinical_role = $2)
               ORDER BY cr.clinical_role, cr.created_at"#,
            is_active,
            clinical_role,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Check for conflicting commission rules (admin only).
    /// Returns active rules that match the same treatment_id + clinical_role,
    /// excluding the specified rule_id (for edit mode).
    async fn commission_rule_conflicts(
        &self,
        ctx: &Context<'_>,
        treatment_id: Option<Uuid>,
        clinical_role: String,
        exclude_rule_id: Option<Uuid>,
    ) -> AppResult<Vec<CommissionRule>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        if treatment_id.is_none() {
            return Ok(vec![]);
        }

        let exclude_id = exclude_rule_id.unwrap_or(Uuid::nil());

        let rows = sqlx::query_as_unchecked!(
            CommissionRuleRow,
            r#"SELECT cr.id, cr.treatment_id, cr.category, cr.procedure_match, cr.clinical_role,
                      cr.rate_type, cr.rate_value, cr.per_unit_type, cr.threshold_cents,
                      cr.threshold_scope, cr.formula, cr.is_active, cr.notes, cr.created_at, cr.updated_at,
                      t.name AS treatment_name, t.base_price_cents AS treatment_base_price_cents
               FROM commission_rules cr
               LEFT JOIN treatments t ON t.id = cr.treatment_id
               WHERE cr.treatment_id = $1
                 AND cr.clinical_role = $2
                 AND cr.is_active = true
                 AND cr.id != $3
               ORDER BY cr.created_at"#,
            treatment_id,
            clinical_role,
            exclude_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Commission breakdown for a specific user within a date range (admin only).
    /// Used in the payroll breakdown view.
    async fn commission_breakdown(
        &self,
        ctx: &Context<'_>,
        user_id: Uuid,
        date_from: NaiveDate,
        date_to: NaiveDate,
    ) -> AppResult<Vec<CommissionLedgerEntry>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let rows = sqlx::query_as_unchecked!(
            CommissionLedgerEntryRow,
            r#"SELECT id, user_id, clinical_role, treatment_record_id,
                      treatment_record_line_id, invoice_id, rule_id, rule_snapshot,
                      computed_amount_cents, override_amount_cents, final_amount_cents,
                      computation_details, status, earned_at, voided_at, voided_reason,
                      overridden_by, overridden_at, override_reason, created_at, updated_at
               FROM commission_ledger
               WHERE user_id = $1
                 AND earned_at::date >= $2
                 AND earned_at::date <= $3
               ORDER BY earned_at DESC"#,
            user_id,
            date_from,
            date_to,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Self-service: returns the authenticated user's own commission entries
    /// for a date range.
    async fn my_commissions(
        &self,
        ctx: &Context<'_>,
        date_from: NaiveDate,
        date_to: NaiveDate,
    ) -> AppResult<Vec<CommissionLedgerEntry>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::BadRequest("Invalid user ID in token".into()).extend())?;

        let rows = sqlx::query_as_unchecked!(
            CommissionLedgerEntryRow,
            r#"SELECT id, user_id, clinical_role, treatment_record_id,
                      treatment_record_line_id, invoice_id, rule_id, rule_snapshot,
                      computed_amount_cents, override_amount_cents, final_amount_cents,
                      computation_details, status, earned_at, voided_at, voided_reason,
                      overridden_by, overridden_at, override_reason, created_at, updated_at
               FROM commission_ledger
               WHERE user_id = $1
                 AND earned_at::date >= $2
                 AND earned_at::date <= $3
               ORDER BY earned_at DESC"#,
            user_id,
            date_from,
            date_to,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
