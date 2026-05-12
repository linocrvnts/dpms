use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    CommissionLedgerEntry, CommissionLedgerEntryRow, CommissionRule, CommissionRuleRow,
    CreateCommissionRuleInput, OverrideCommissionInput, UpdateCommissionRuleInput,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct CommissionMutation;

#[Object]
impl CommissionMutation {
    /// Create a new commission rule (admin only).
    async fn create_commission_rule(
        &self,
        ctx: &Context<'_>,
        input: CreateCommissionRuleInput,
    ) -> AppResult<CommissionRule> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims = app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        // ── Duplicate/conflict validation ─────────────────────────────────────
        // If treatment_id is set, check for existing active rule with same
        // treatment_id + clinical_role combination.
        if let Some(tid) = input.treatment_id {
            let conflict: Option<Uuid> = sqlx::query_scalar!(
                r#"SELECT id FROM commission_rules
                   WHERE treatment_id = $1
                     AND clinical_role = $2
                     AND is_active = true
                   LIMIT 1"#,
                tid,
                input.clinical_role,
            )
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

            if let Some(existing_id) = conflict {
                return Err(AppError::BadRequest(format!(
                    "An active commission rule already exists for this treatment and role (rule ID: {}). Deactivate or edit the existing rule instead.",
                    existing_id
                )).extend());
            }
        }

        // ── Threshold scope validation ────────────────────────────────────────
        if input.threshold_cents.is_some() && input.threshold_scope.is_none() {
            return Err(AppError::BadRequest(
                "threshold_scope is required when threshold_cents is set. Specify 'line' or 'record'.".into()
            ).extend());
        }

        let id = Uuid::new_v4();
        let per_unit_type = input.per_unit_type.unwrap_or_else(|| "procedure".to_string());

        let row = sqlx::query_as_unchecked!(
            CommissionRuleRow,
            r#"INSERT INTO commission_rules
                   (id, treatment_id, category, procedure_match, clinical_role,
                    rate_type, rate_value, per_unit_type, threshold_cents,
                    threshold_scope, formula, notes)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
               RETURNING id, treatment_id, category, procedure_match, clinical_role,
                         rate_type, rate_value, per_unit_type, threshold_cents,
                         threshold_scope, formula, is_active, notes, created_at, updated_at,
                         (SELECT name FROM treatments WHERE id = treatment_id) AS treatment_name,
                         (SELECT base_price_cents FROM treatments WHERE id = treatment_id) AS treatment_base_price_cents"#,
            id,
            input.treatment_id,
            input.category,
            input.procedure_match,
            input.clinical_role,
            input.rate_type,
            input.rate_value,
            per_unit_type,
            input.threshold_cents,
            input.threshold_scope,
            input.formula,
            input.notes,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let rule: CommissionRule = row.into();

        // Audit — non-fatal
        let admin_id = Uuid::parse_str(&claims.sub).ok();
        let details = format!(
            "role={}, rate_type={}, rate_value={}",
            rule.clinical_role, rule.rate_type, rule.rate_value
        );
        let _ = audit(
            pool,
            admin_id,
            Some(&claims.name),
            "created",
            "commission_rule",
            Some(&rule.id.to_string()),
            rule.procedure_match.as_deref().or(rule.category.as_deref()),
            Some(&details),
            app_ctx,
        )
        .await;

        Ok(rule)
    }

    /// Update an existing commission rule (admin only). Partial update — only
    /// provided fields are changed.
    async fn update_commission_rule(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateCommissionRuleInput,
    ) -> AppResult<CommissionRule> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims = app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        // ── Duplicate/conflict validation ─────────────────────────────────────
        // If treatment_id is being set, check for existing active rule with same
        // treatment_id + clinical_role (excluding this rule itself).
        if let Some(tid) = input.treatment_id {
            // Determine the clinical_role that will apply after update
            let effective_role = if let Some(ref role) = input.clinical_role {
                role.clone()
            } else {
                // Fetch current role from DB
                sqlx::query_scalar!(
                    "SELECT clinical_role FROM commission_rules WHERE id = $1",
                    id
                )
                .fetch_optional(pool)
                .await
                .map_err(AppError::Database)
                .gql()?
                .ok_or_else(|| AppError::NotFound(format!("Commission rule {} not found", id)).extend())?
            };

            let conflict: Option<Uuid> = sqlx::query_scalar!(
                r#"SELECT id FROM commission_rules
                   WHERE treatment_id = $1
                     AND clinical_role = $2
                     AND is_active = true
                     AND id != $3
                   LIMIT 1"#,
                tid,
                effective_role,
                id,
            )
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

            if let Some(existing_id) = conflict {
                return Err(AppError::BadRequest(format!(
                    "An active commission rule already exists for this treatment and role (rule ID: {}). Deactivate or edit the existing rule instead.",
                    existing_id
                )).extend());
            }
        }

        // ── Threshold scope validation ────────────────────────────────────────
        if input.threshold_cents.is_some() && input.threshold_scope.is_none() {
            // Check if threshold_scope is already set on the existing rule
            let existing_scope: Option<String> = sqlx::query_scalar!(
                "SELECT threshold_scope FROM commission_rules WHERE id = $1",
                id
            )
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .flatten();

            if existing_scope.is_none() {
                return Err(AppError::BadRequest(
                    "threshold_scope is required when threshold_cents is set. Specify 'line' or 'record'.".into()
                ).extend());
            }
        }

        let row = sqlx::query_as_unchecked!(
            CommissionRuleRow,
            r#"UPDATE commission_rules SET
                 treatment_id    = COALESCE($1, treatment_id),
                 category        = COALESCE($2, category),
                 procedure_match = COALESCE($3, procedure_match),
                 clinical_role   = COALESCE($4, clinical_role),
                 rate_type       = COALESCE($5, rate_type),
                 rate_value      = COALESCE($6, rate_value),
                 per_unit_type   = COALESCE($7, per_unit_type),
                 threshold_cents = COALESCE($8, threshold_cents),
                 threshold_scope = COALESCE($9, threshold_scope),
                 formula         = COALESCE($10, formula),
                 is_active       = COALESCE($11, is_active),
                 notes           = COALESCE($12, notes),
                 updated_at      = NOW()
               WHERE id = $13
               RETURNING id, treatment_id, category, procedure_match, clinical_role,
                         rate_type, rate_value, per_unit_type, threshold_cents,
                         threshold_scope, formula, is_active, notes, created_at, updated_at,
                         (SELECT name FROM treatments WHERE id = treatment_id) AS treatment_name,
                         (SELECT base_price_cents FROM treatments WHERE id = treatment_id) AS treatment_base_price_cents"#,
            input.treatment_id,
            input.category,
            input.procedure_match,
            input.clinical_role,
            input.rate_type,
            input.rate_value,
            input.per_unit_type,
            input.threshold_cents,
            input.threshold_scope,
            input.formula,
            input.is_active,
            input.notes,
            id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Commission rule {} not found", id)).extend())?;

        let rule: CommissionRule = row.into();

        // Audit — non-fatal
        let admin_id = Uuid::parse_str(&claims.sub).ok();
        let details = format!(
            "role={}, rate_type={}, rate_value={}",
            rule.clinical_role, rule.rate_type, rule.rate_value
        );
        let _ = audit(
            pool,
            admin_id,
            Some(&claims.name),
            "updated",
            "commission_rule",
            Some(&rule.id.to_string()),
            rule.procedure_match.as_deref().or(rule.category.as_deref()),
            Some(&details),
            app_ctx,
        )
        .await;

        Ok(rule)
    }

    /// Deactivate a commission rule (admin only). Sets is_active = false.
    async fn deactivate_commission_rule(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
    ) -> AppResult<CommissionRule> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims = app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as_unchecked!(
            CommissionRuleRow,
            r#"UPDATE commission_rules SET
                 is_active  = false,
                 updated_at = NOW()
               WHERE id = $1
               RETURNING id, treatment_id, category, procedure_match, clinical_role,
                         rate_type, rate_value, per_unit_type, threshold_cents,
                         threshold_scope, formula, is_active, notes, created_at, updated_at,
                         (SELECT name FROM treatments WHERE id = treatment_id) AS treatment_name,
                         (SELECT base_price_cents FROM treatments WHERE id = treatment_id) AS treatment_base_price_cents"#,
            id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Commission rule {} not found", id)).extend())?;

        let rule: CommissionRule = row.into();

        // Audit — non-fatal
        let admin_id = Uuid::parse_str(&claims.sub).ok();
        let details = format!(
            "Deactivated. role={}, rate_type={}, rate_value={}",
            rule.clinical_role, rule.rate_type, rule.rate_value
        );
        let _ = audit(
            pool,
            admin_id,
            Some(&claims.name),
            "updated",
            "commission_rule",
            Some(&rule.id.to_string()),
            rule.procedure_match.as_deref().or(rule.category.as_deref()),
            Some(&details),
            app_ctx,
        )
        .await;

        Ok(rule)
    }

    /// Override a commission ledger entry's amount (admin only).
    /// Sets override_amount_cents, updates final_amount_cents, records who/when/why.
    /// Preserves the original computed_amount_cents.
    async fn override_commission(
        &self,
        ctx: &Context<'_>,
        input: OverrideCommissionInput,
    ) -> AppResult<CommissionLedgerEntry> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims = app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let admin_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::BadRequest("Invalid user ID in token".into()).extend())?;

        // Verify the entry exists and is not voided
        let current_status: Option<String> = sqlx::query_scalar!(
            "SELECT status FROM commission_ledger WHERE id = $1",
            input.commission_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        match current_status.as_deref() {
            None => {
                return Err(AppError::NotFound(format!(
                    "Commission entry {} not found",
                    input.commission_id
                ))
                .extend());
            }
            Some("voided") => {
                return Err(AppError::BadRequest(
                    "Cannot override a voided commission entry".into(),
                )
                .extend());
            }
            _ => {}
        }

        let row = sqlx::query_as_unchecked!(
            CommissionLedgerEntryRow,
            r#"UPDATE commission_ledger SET
                 override_amount_cents = $1,
                 final_amount_cents    = $1,
                 status                = 'overridden',
                 overridden_by         = $2,
                 overridden_at         = NOW(),
                 override_reason       = $3,
                 updated_at            = NOW()
               WHERE id = $4
               RETURNING id, user_id, clinical_role, treatment_record_id,
                         treatment_record_line_id, invoice_id, rule_id, rule_snapshot,
                         computed_amount_cents, override_amount_cents, final_amount_cents,
                         computation_details, status, earned_at, voided_at, voided_reason,
                         overridden_by, overridden_at, override_reason, created_at, updated_at"#,
            input.override_amount_cents,
            admin_id,
            input.reason,
            input.commission_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let entry: CommissionLedgerEntry = row.into();

        // Audit — non-fatal
        let details = format!(
            "Override: amount={}¢, reason={}",
            input.override_amount_cents,
            input.reason
        );
        let _ = audit(
            pool,
            Some(admin_id),
            Some(&claims.name),
            "updated",
            "commission_ledger",
            Some(&entry.id.to_string()),
            None,
            Some(&details),
            app_ctx,
        )
        .await;

        Ok(entry)
    }
}
