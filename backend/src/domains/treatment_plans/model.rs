use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct TreatmentPlanRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub treatment_id: Uuid,
    pub tooth_numbers: serde_json::Value,
    pub estimated_sessions: Option<i32>,
    pub status: String,
    pub payment_mode: String,
    pub agreed_price_cents: Option<i64>,
    pub session_price_cents: Option<i64>,
    pub down_payment_cents: Option<i64>,
    pub final_price_cents: Option<i64>,
    pub down_payment_invoice_id: Option<Uuid>,
    pub balance_invoice_id: Option<Uuid>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Joined
    pub patient_first_name: Option<String>,
    pub patient_last_name: Option<String>,
    pub treatment_name: Option<String>,
}

// ── GraphQL output ────────────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct TreatmentPlan {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub treatment_id: Uuid,
    pub tooth_numbers: String,
    pub estimated_sessions: Option<i32>,
    pub completed_sessions: i32,
    pub status: String,
    pub payment_mode: String,
    pub agreed_price_cents: Option<i64>,
    pub session_price_cents: Option<i64>,
    pub down_payment_cents: Option<i64>,
    pub final_price_cents: Option<i64>,
    pub down_payment_invoice_id: Option<Uuid>,
    pub balance_invoice_id: Option<Uuid>,
    pub notes: Option<String>,
    pub patient_name: Option<String>,
    pub treatment_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TreatmentPlan {
    pub fn build(row: TreatmentPlanRow, completed_sessions: i32) -> Self {
        let patient_name = match (&row.patient_first_name, &row.patient_last_name) {
            (Some(f), Some(l)) => Some(format!("{} {}", f, l)),
            _ => None,
        };
        TreatmentPlan {
            id: row.id,
            patient_id: row.patient_id,
            treatment_id: row.treatment_id,
            tooth_numbers: row.tooth_numbers.to_string(),
            estimated_sessions: row.estimated_sessions,
            completed_sessions,
            status: row.status,
            payment_mode: row.payment_mode,
            agreed_price_cents: row.agreed_price_cents,
            session_price_cents: row.session_price_cents,
            down_payment_cents: row.down_payment_cents,
            final_price_cents: row.final_price_cents,
            down_payment_invoice_id: row.down_payment_invoice_id,
            balance_invoice_id: row.balance_invoice_id,
            notes: row.notes,
            patient_name,
            treatment_name: row.treatment_name,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct TreatmentPlanPage {
    pub items: Vec<TreatmentPlan>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateTreatmentPlanInput {
    pub patient_id: Uuid,
    pub treatment_id: Uuid,
    pub tooth_numbers: Option<String>,
    pub estimated_sessions: Option<i32>,
    /// One of: per_session, half_down, deposit_balance
    pub payment_mode: String,
    /// Required for half_down
    pub agreed_price_cents: Option<i64>,
    /// Required for per_session
    pub session_price_cents: Option<i64>,
    /// Required for deposit_balance
    pub down_payment_cents: Option<i64>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateTreatmentPlanInput {
    pub estimated_sessions: Option<i32>,
    pub payment_mode: Option<String>,
    pub agreed_price_cents: Option<i64>,
    pub session_price_cents: Option<i64>,
    pub down_payment_cents: Option<i64>,
    pub final_price_cents: Option<i64>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct TreatmentPlanFilter {
    pub patient_id: Option<Uuid>,
    pub treatment_id: Option<Uuid>,
    pub status: Option<String>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}
