use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Staff entry ───────────────────────────────────────────────────────────────

/// A staff member assigned to a treatment record.
///
/// Valid roles:
/// - `primary` — the lead dentist performing the procedure
/// - `assisting` — a second dentist assisting the primary
/// - `assistant` — 1st dental assistant (suctions, surgeon's right hand)
/// - `assistant_2` — 2nd dental assistant (roving)
/// - `receptionist` — front-desk staff credited for select procedures
#[derive(SimpleObject, Debug, Clone, Serialize, Deserialize)]
#[graphql(name = "TreatmentRecordStaff")]
pub struct TreatmentRecordStaff {
    pub user_id:    Option<Uuid>,
    pub staff_name: String,
    pub role:       String,
}

#[derive(InputObject)]
#[graphql(name = "TreatmentRecordStaffInput")]
pub struct TreatmentRecordStaffInput {
    pub user_id:    Option<Uuid>,
    pub staff_name: String,
    pub role:       Option<String>,
}

// ── Procedure line ────────────────────────────────────────────────────────────

#[derive(SimpleObject, Debug, Clone, Serialize, Deserialize)]
pub struct TreatmentRecordLine {
    pub id:                   Uuid,
    pub record_id:            Uuid,
    /// JSON array of FDI tooth numbers, e.g. ["11","12"]
    pub tooth_numbers:        String,
    pub treatment_id:         Option<Uuid>,
    pub procedure_name:       Option<String>,
    pub amount_charged_cents: i64,
    pub sort_order:           i32,
    pub plan_id:              Option<Uuid>,
    pub session_number:       Option<i32>,
    /// Lab fee in centavos for denture procedures (nullable)
    pub lab_fee_cents:        Option<i64>,
    /// Unit count for per-unit commissions (defaults to 1)
    pub quantity:             i32,
}

#[derive(InputObject, Clone)]
pub struct TreatmentRecordLineInput {
    pub tooth_numbers:        Option<String>,
    pub treatment_id:         Option<Uuid>,
    pub procedure_name:       Option<String>,
    pub amount_charged_cents: i64,
    pub sort_order:           Option<i32>,
    pub plan_id:              Option<Uuid>,
    pub session_number:       Option<i32>,
    /// Lab fee in centavos for denture procedures (optional)
    pub lab_fee_cents:        Option<i64>,
    /// Unit count for per-unit commissions (defaults to 1 if not provided)
    pub quantity:             Option<i32>,
}

// ── Payment — now on invoices, not treatment records ──────────────────────────
// (Removed TreatmentRecordPayment — payments are tracked via invoice_payments)

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct TreatmentRecordRow {
    pub id:                   Uuid,
    pub patient_id:           Uuid,
    pub appointment_id:       Option<Uuid>,
    pub invoice_id:           Option<Uuid>,
    pub date:                 NaiveDate,
    pub procedure_notes:      Option<String>,
    pub next_appointment_date: Option<NaiveDate>,
    pub created_at:           DateTime<Utc>,
    pub updated_at:           DateTime<Utc>,
    // Joined
    pub patient_first_name:   Option<String>,
    pub patient_last_name:    Option<String>,
}

// ── GraphQL output ────────────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct TreatmentRecord {
    pub id:                   Uuid,
    pub patient_id:           Uuid,
    pub appointment_id:       Option<Uuid>,
    pub invoice_id:           Option<Uuid>,
    pub date:                 NaiveDate,
    pub procedure_notes:      Option<String>,
    pub next_appointment_date: Option<NaiveDate>,
    pub patient_name:         Option<String>,
    // TODO: rename to `staff` once frontend is updated (Phase 9, Task 54)
    #[graphql(deprecation = "Use `staff` field in future — this will be renamed once the frontend migrates (Phase 9).")]
    pub dentists:             Vec<TreatmentRecordStaff>,
    pub lines:                Vec<TreatmentRecordLine>,
    /// Computed: sum of line charges
    pub total_charged_cents:  i64,
    pub created_at:           DateTime<Utc>,
    pub updated_at:           DateTime<Utc>,
}

impl TreatmentRecord {
    pub fn build(
        r: TreatmentRecordRow,
        dentists: Vec<TreatmentRecordStaff>,
        lines: Vec<TreatmentRecordLine>,
    ) -> Self {
        let patient_name = match (&r.patient_first_name, &r.patient_last_name) {
            (Some(f), Some(l)) => Some(format!("{} {}", f, l)),
            _ => None,
        };
        let total_charged: i64 = lines.iter().map(|l| l.amount_charged_cents).sum();
        TreatmentRecord {
            id:                   r.id,
            patient_id:           r.patient_id,
            appointment_id:       r.appointment_id,
            invoice_id:           r.invoice_id,
            date:                 r.date,
            procedure_notes:      r.procedure_notes,
            next_appointment_date: r.next_appointment_date,
            patient_name,
            dentists,
            lines,
            total_charged_cents:  total_charged,
            created_at:           r.created_at,
            updated_at:           r.updated_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct TreatmentRecordPage {
    pub items:     Vec<TreatmentRecord>,
    pub total:     i64,
    pub page:      i32,
    pub page_size: i32,
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateTreatmentRecordInput {
    pub patient_id:            Uuid,
    pub appointment_id:        Option<Uuid>,
    pub date:                  NaiveDate,
    pub procedure_notes:       Option<String>,
    pub next_appointment_date: Option<NaiveDate>,
    // TODO: rename to `staff` once frontend is updated (Phase 9, Task 54)
    pub dentists:              Vec<TreatmentRecordStaffInput>,
    pub lines:                 Vec<TreatmentRecordLineInput>,
}

#[derive(InputObject)]
pub struct UpdateTreatmentRecordInput {
    pub date:                  Option<NaiveDate>,
    pub procedure_notes:       Option<String>,
    pub next_appointment_date: Option<NaiveDate>,
    // TODO: rename to `staff` once frontend is updated (Phase 9, Task 54)
    pub dentists:              Option<Vec<TreatmentRecordStaffInput>>,
    pub lines:                 Option<Vec<TreatmentRecordLineInput>>,
    /// Required when admin overrides a paid/locked record. Recorded in audit log.
    pub override_reason:       Option<String>,
}

#[derive(InputObject)]
pub struct TreatmentRecordFilter {
    pub patient_id:     Option<Uuid>,
    pub appointment_id: Option<Uuid>,
    pub date_from:      Option<NaiveDate>,
    pub date_to:        Option<NaiveDate>,
    pub page:           Option<i32>,
    pub page_size:      Option<i32>,
}
