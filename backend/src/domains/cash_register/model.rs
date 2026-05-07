use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Enums ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "cash_entry_type", rename_all = "snake_case")]
pub enum CashEntryType {
    CashIn,
    CashOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "cash_entry_category", rename_all = "snake_case")]
pub enum CashEntryCategory {
    PatientPayment,
    EmergencyPurchase,
    Utilities,
    Food,
    PettyCashDraw,
    PettyCashReplenishment,
    Other,
}

/// Derived classification for reporting — not stored in DB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum MovementNature {
    Income,
    Expense,
    InternalTransfer,
}

impl CashEntryCategory {
    /// Classify a cash-out category into its movement nature for reporting.
    pub fn movement_nature(&self) -> MovementNature {
        match self {
            CashEntryCategory::PatientPayment => MovementNature::Income,
            CashEntryCategory::EmergencyPurchase
            | CashEntryCategory::Utilities
            | CashEntryCategory::Food
            | CashEntryCategory::Other => MovementNature::Expense,
            CashEntryCategory::PettyCashDraw
            | CashEntryCategory::PettyCashReplenishment => MovementNature::InternalTransfer,
        }
    }
}

// ── Row types (sqlx) ──────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
pub struct CashRegisterEntryRow {
    pub id:               Uuid,
    pub branch_id:        Option<Uuid>,
    pub entry_type:       CashEntryType,
    pub category:         CashEntryCategory,
    pub amount_cents:     i64,
    pub description:      Option<String>,
    pub reference_type:   Option<String>,
    pub reference_id:     Option<Uuid>,
    pub source:           String,
    pub date:             NaiveDate,
    pub recorded_by:      Option<Uuid>,
    pub recorded_by_name: Option<String>,
    pub voided_at:        Option<DateTime<Utc>>,
    pub created_at:       DateTime<Utc>,
}

// ── GraphQL output types ──────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct CashRegisterEntry {
    pub id:               Uuid,
    pub branch_id:        Option<Uuid>,
    pub entry_type:       CashEntryType,
    pub category:         CashEntryCategory,
    pub amount_cents:     i64,
    pub description:      Option<String>,
    pub reference_type:   Option<String>,
    pub reference_id:     Option<Uuid>,
    pub source:           String,
    pub movement_nature:  MovementNature,
    pub date:             NaiveDate,
    pub recorded_by:      Option<Uuid>,
    pub recorded_by_name: Option<String>,
    pub voided_at:        Option<DateTime<Utc>>,
    pub created_at:       DateTime<Utc>,
}

impl From<CashRegisterEntryRow> for CashRegisterEntry {
    fn from(r: CashRegisterEntryRow) -> Self {
        let movement_nature = r.category.movement_nature();
        CashRegisterEntry {
            id:               r.id,
            branch_id:        r.branch_id,
            entry_type:       r.entry_type,
            category:         r.category,
            amount_cents:     r.amount_cents,
            description:      r.description,
            reference_type:   r.reference_type,
            reference_id:     r.reference_id,
            source:           r.source,
            movement_nature,
            date:             r.date,
            recorded_by:      r.recorded_by,
            recorded_by_name: r.recorded_by_name,
            voided_at:        r.voided_at,
            created_at:       r.created_at,
        }
    }
}

#[derive(SimpleObject, Debug)]
pub struct CashRegisterPage {
    pub items:     Vec<CashRegisterEntry>,
    pub total:     i64,
    pub page:      i32,
    pub page_size: i32,
}

/// Daily / period summary — the "Cash to God" figure.
#[derive(SimpleObject, Debug)]
pub struct CashRegisterSummary {
    pub date_from:                  NaiveDate,
    pub date_to:                    NaiveDate,
    /// Total cash received (all cash_in entries)
    pub total_cash_in_cents:        i64,
    /// Total true expenses (emergency_purchase, utilities, food, other)
    pub total_expenses_cents:       i64,
    /// Total internal transfers (petty_cash_draw, petty_cash_replenishment)
    pub total_internal_transfers_cents: i64,
    /// Total cash disbursed (all cash_out entries) — kept for backward compat
    pub total_cash_out_cents:       i64,
    /// Net = cash_in − cash_out  ("Cash to God")
    pub net_cash_cents:             i64,
    /// Current petty cash fund balance (real-time, not period-scoped)
    pub petty_cash_balance_cents:   i64,
}

#[derive(SimpleObject, Debug)]
pub struct PettyCashFund {
    pub id:                        Uuid,
    pub branch_id:                 Option<Uuid>,
    pub balance_cents:             i64,
    pub replenishment_amount_cents: i64,
    pub last_reconciled_at:        Option<DateTime<Utc>>,
    pub updated_at:                DateTime<Utc>,
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct RecordCashOutInput {
    pub branch_id:    Option<Uuid>,
    pub category:     CashEntryCategory,
    pub amount_cents: i64,
    pub description:  Option<String>,
    pub date:         NaiveDate,
}

#[derive(InputObject)]
pub struct RecordCashInInput {
    pub branch_id:    Option<Uuid>,
    pub amount_cents: i64,
    pub description:  Option<String>,
    pub date:         NaiveDate,
}

#[derive(InputObject)]
pub struct ReconcilePettyCashInput {
    pub branch_id:                 Option<Uuid>,
    pub replenishment_amount_cents: i64,
    pub notes:                     Option<String>,
}

#[derive(InputObject)]
pub struct CashRegisterFilter {
    pub branch_id:  Option<Uuid>,
    pub date_from:  Option<NaiveDate>,
    pub date_to:    Option<NaiveDate>,
    pub entry_type: Option<CashEntryType>,
    pub category:   Option<CashEntryCategory>,
    pub page:       Option<i32>,
    pub page_size:  Option<i32>,
}
