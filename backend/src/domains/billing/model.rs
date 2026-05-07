use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "invoice_status", rename_all = "snake_case")]
pub enum InvoiceStatus {
    Draft,
    Pending,
    Paid,
    Overdue,
    Cancelled,
}

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct InvoiceRow {
    pub id: Uuid,
    pub invoice_number: String,
    pub patient_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub status: InvoiceStatus,
    pub due_date: Option<NaiveDate>,
    pub paid_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Joined
    pub patient_first_name: Option<String>,
    pub patient_last_name: Option<String>,
}

#[derive(SimpleObject, Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceLine {
    pub id:               Uuid,
    pub invoice_id:       Uuid,
    pub treatment_id:     Option<Uuid>,
    pub quantity:         i32,
    pub unit_price_cents: i64,
    pub line_total_cents: i64,
    pub treatment_name:   Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct Invoice {
    pub id: Uuid,
    pub invoice_number: String,
    pub patient_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub status: InvoiceStatus,
    pub due_date: Option<NaiveDate>,
    pub paid_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub patient_name: Option<String>,
    /// Sum of all payments
    pub paid_cents: i64,
    /// total_cents - paid_cents
    pub balance_cents: i64,
    pub payments: Vec<InvoicePayment>,
    pub lines: Vec<InvoiceLine>,
}

#[derive(SimpleObject, Debug, Clone, Serialize, Deserialize)]
pub struct InvoicePayment {
    pub id:             Uuid,
    pub invoice_id:     Uuid,
    pub amount_cents:   i64,
    pub payment_date:   NaiveDate,
    pub payment_method: Option<String>,
    pub notes:          Option<String>,
    pub created_at:     DateTime<Utc>,
}

impl Invoice {
    pub fn build(r: InvoiceRow, payments: Vec<InvoicePayment>, lines: Vec<InvoiceLine>) -> Self {
        let patient_name = match (&r.patient_first_name, &r.patient_last_name) {
            (Some(f), Some(l)) => Some(format!("{} {}", f, l)),
            _ => None,
        };
        let paid_cents: i64 = payments.iter().map(|p| p.amount_cents).sum();
        let balance_cents = r.total_cents - paid_cents;
        Invoice {
            id: r.id,
            invoice_number: r.invoice_number,
            patient_id: r.patient_id,
            appointment_id: r.appointment_id,
            subtotal_cents: r.subtotal_cents,
            discount_cents: r.discount_cents,
            tax_cents: r.tax_cents,
            total_cents: r.total_cents,
            status: r.status,
            due_date: r.due_date,
            paid_at: r.paid_at,
            notes: r.notes,
            created_at: r.created_at,
            patient_name,
            paid_cents,
            balance_cents,
            payments,
            lines,
        }
    }
}

#[derive(SimpleObject)]
pub struct InvoicePage {
    pub items: Vec<Invoice>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(SimpleObject)]
pub struct BillingSummary {
    pub total_billed_cents: i64,
    pub total_collected_cents: i64,
    pub total_outstanding_cents: i64,
}

// ── Input types ──────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct InvoiceLineInput {
    pub treatment_id: Uuid,
    pub quantity: i32,
    pub unit_price_cents: i64,
}

#[derive(InputObject)]
pub struct CreateInvoiceInput {
    pub patient_id: Uuid,
    pub appointment_id: Option<Uuid>,
    pub lines: Vec<InvoiceLineInput>,
    pub discount_cents: Option<i64>,
    pub tax_cents: Option<i64>,
    pub due_date: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct InvoiceFilter {
    pub patient_id: Option<Uuid>,
    pub status: Option<InvoiceStatus>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

#[derive(InputObject)]
pub struct AddInvoicePaymentInput {
    pub invoice_id:     Uuid,
    pub amount_cents:   i64,
    pub payment_date:   Option<NaiveDate>,
    pub payment_method: Option<String>,
    pub notes:          Option<String>,
}
