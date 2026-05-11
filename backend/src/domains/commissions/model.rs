use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Database row for commission_rules table.
#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct CommissionRuleRow {
    pub id: Uuid,
    pub treatment_id: Option<Uuid>,
    pub category: Option<String>,
    pub procedure_match: Option<String>,
    pub clinical_role: String,
    pub rate_type: String,
    pub rate_value: i64,
    pub per_unit_type: String,
    pub threshold_cents: Option<i64>,
    pub threshold_scope: Option<String>,
    pub formula: Option<String>,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Joined from treatments table (nullable — rule may not have treatment_id)
    pub treatment_name: Option<String>,
    pub treatment_base_price_cents: Option<i64>,
}

/// GraphQL output type for commission rules.
#[derive(Debug, SimpleObject, Serialize, Deserialize)]
pub struct CommissionRule {
    pub id: Uuid,
    pub treatment_id: Option<Uuid>,
    pub category: Option<String>,
    pub procedure_match: Option<String>,
    pub clinical_role: String,
    pub rate_type: String,
    pub rate_value: i64,
    pub per_unit_type: String,
    pub threshold_cents: Option<i64>,
    pub threshold_scope: Option<String>,
    pub formula: Option<String>,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Name of the linked treatment (if treatment_id is set)
    pub treatment_name: Option<String>,
    /// Base price of the linked treatment in cents (for preview calculations)
    pub treatment_base_price_cents: Option<i64>,
}

impl From<CommissionRuleRow> for CommissionRule {
    fn from(row: CommissionRuleRow) -> Self {
        Self {
            id: row.id,
            treatment_id: row.treatment_id,
            category: row.category,
            procedure_match: row.procedure_match,
            clinical_role: row.clinical_role,
            rate_type: row.rate_type,
            rate_value: row.rate_value,
            per_unit_type: row.per_unit_type,
            threshold_cents: row.threshold_cents,
            threshold_scope: row.threshold_scope,
            formula: row.formula,
            is_active: row.is_active,
            notes: row.notes,
            created_at: row.created_at,
            updated_at: row.updated_at,
            treatment_name: row.treatment_name,
            treatment_base_price_cents: row.treatment_base_price_cents,
        }
    }
}

/// Database row for commission_ledger table.
#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct CommissionLedgerEntryRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub clinical_role: String,
    pub treatment_record_id: Uuid,
    pub treatment_record_line_id: Option<Uuid>,
    pub invoice_id: Uuid,
    pub rule_id: Option<Uuid>,
    pub rule_snapshot: serde_json::Value,
    pub computed_amount_cents: i64,
    pub override_amount_cents: Option<i64>,
    pub final_amount_cents: i64,
    pub computation_details: Option<serde_json::Value>,
    pub status: String,
    pub earned_at: DateTime<Utc>,
    pub voided_at: Option<DateTime<Utc>>,
    pub voided_reason: Option<String>,
    pub overridden_by: Option<Uuid>,
    pub overridden_at: Option<DateTime<Utc>>,
    pub override_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// GraphQL output type for commission ledger entries.
#[derive(Debug, SimpleObject, Serialize, Deserialize)]
pub struct CommissionLedgerEntry {
    pub id: Uuid,
    pub user_id: Uuid,
    pub clinical_role: String,
    pub treatment_record_id: Uuid,
    pub treatment_record_line_id: Option<Uuid>,
    pub invoice_id: Uuid,
    pub rule_id: Option<Uuid>,
    pub rule_snapshot: serde_json::Value,
    pub computed_amount_cents: i64,
    pub override_amount_cents: Option<i64>,
    pub final_amount_cents: i64,
    pub computation_details: Option<serde_json::Value>,
    pub status: String,
    pub earned_at: DateTime<Utc>,
    pub voided_at: Option<DateTime<Utc>>,
    pub voided_reason: Option<String>,
    pub overridden_by: Option<Uuid>,
    pub overridden_at: Option<DateTime<Utc>>,
    pub override_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CommissionLedgerEntryRow> for CommissionLedgerEntry {
    fn from(row: CommissionLedgerEntryRow) -> Self {
        Self {
            id: row.id,
            user_id: row.user_id,
            clinical_role: row.clinical_role,
            treatment_record_id: row.treatment_record_id,
            treatment_record_line_id: row.treatment_record_line_id,
            invoice_id: row.invoice_id,
            rule_id: row.rule_id,
            rule_snapshot: row.rule_snapshot,
            computed_amount_cents: row.computed_amount_cents,
            override_amount_cents: row.override_amount_cents,
            final_amount_cents: row.final_amount_cents,
            computation_details: row.computation_details,
            status: row.status,
            earned_at: row.earned_at,
            voided_at: row.voided_at,
            voided_reason: row.voided_reason,
            overridden_by: row.overridden_by,
            overridden_at: row.overridden_at,
            override_reason: row.override_reason,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Input for creating a commission rule.
#[derive(Debug, InputObject)]
pub struct CreateCommissionRuleInput {
    pub treatment_id: Option<Uuid>,
    pub category: Option<String>,
    pub procedure_match: Option<String>,
    pub clinical_role: String,
    pub rate_type: String,
    pub rate_value: i64,
    pub per_unit_type: Option<String>,
    pub threshold_cents: Option<i64>,
    pub threshold_scope: Option<String>,
    pub formula: Option<String>,
    pub notes: Option<String>,
}

/// Input for updating a commission rule.
#[derive(Debug, InputObject)]
pub struct UpdateCommissionRuleInput {
    pub treatment_id: Option<Uuid>,
    pub category: Option<String>,
    pub procedure_match: Option<String>,
    pub clinical_role: Option<String>,
    pub rate_type: Option<String>,
    pub rate_value: Option<i64>,
    pub per_unit_type: Option<String>,
    pub threshold_cents: Option<i64>,
    pub threshold_scope: Option<String>,
    pub formula: Option<String>,
    pub is_active: Option<bool>,
    pub notes: Option<String>,
}

/// Input for overriding a commission entry.
#[derive(Debug, InputObject)]
pub struct OverrideCommissionInput {
    pub commission_id: Uuid,
    pub override_amount_cents: i64,
    pub reason: String,
}
