use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{BillingSummary, Invoice, InvoiceFilter, InvoicePage, InvoiceLine, InvoicePayment, InvoiceRow};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct BillingQuery;

// ── Helper: load payments for an invoice ──────────────────────────────────────
pub async fn load_invoice_payments(pool: &PgPool, invoice_id: Uuid) -> Result<Vec<InvoicePayment>, AppError> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid, invoice_id: Uuid, amount_cents: i64,
        payment_date: chrono::NaiveDate, payment_method: Option<String>,
        notes: Option<String>, created_at: chrono::DateTime<chrono::Utc>,
    }
    let rows = sqlx::query_as_unchecked!(Row,
        "SELECT id, invoice_id, amount_cents, payment_date, payment_method, notes, created_at
         FROM invoice_payments WHERE invoice_id = $1 ORDER BY payment_date, created_at", invoice_id)
        .fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.into_iter().map(|r| InvoicePayment {
        id: r.id, invoice_id: r.invoice_id, amount_cents: r.amount_cents,
        payment_date: r.payment_date, payment_method: r.payment_method,
        notes: r.notes, created_at: r.created_at,
    }).collect())
}

pub async fn build_invoice(pool: &PgPool, row: InvoiceRow) -> Result<Invoice, AppError> {
    let (payments, lines) = tokio::try_join!(
        load_invoice_payments(pool, row.id),
        load_invoice_lines(pool, row.id),
    )?;
    Ok(Invoice::build(row, payments, lines))
}

pub async fn load_invoice_lines(pool: &PgPool, invoice_id: Uuid) -> Result<Vec<InvoiceLine>, AppError> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid, invoice_id: Uuid, treatment_id: Option<Uuid>,
        quantity: i32, unit_price_cents: i64, line_total_cents: i64,
        treatment_name: Option<String>,
    }
    let rows = sqlx::query_as_unchecked!(Row,
        "SELECT il.id, il.invoice_id, il.treatment_id, il.quantity,
                il.unit_price_cents, il.line_total_cents,
                t.name AS treatment_name
         FROM invoice_lines il
         LEFT JOIN treatments t ON t.id = il.treatment_id
         WHERE il.invoice_id = $1
         ORDER BY il.created_at", invoice_id)
        .fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.into_iter().map(|r| InvoiceLine {
        id: r.id, invoice_id: r.invoice_id, treatment_id: r.treatment_id,
        quantity: r.quantity, unit_price_cents: r.unit_price_cents,
        line_total_cents: r.line_total_cents, treatment_name: r.treatment_name,
    }).collect())
}

#[Object]
impl BillingQuery {
    async fn invoice(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<Invoice> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            InvoiceRow,
            r#"SELECT i.id, i.invoice_number, i.patient_id, i.appointment_id,
                      i.subtotal_cents, i.discount_cents, i.tax_cents, i.total_cents,
                      i.status AS "status: _", i.due_date, i.paid_at, i.notes,
                      i.created_at, i.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name
               FROM invoices i
               LEFT JOIN patients p ON p.id = i.patient_id
               WHERE i.id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Invoice {} not found", id)).extend())?;

        Ok(build_invoice(pool, row).await.gql()?)
    }

    async fn invoices(
        &self,
        ctx: &Context<'_>,
        filter: Option<InvoiceFilter>,
    ) -> AppResult<InvoicePage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let f = filter.unwrap_or(InvoiceFilter {
            patient_id: None,
            status: None,
            date_from: None,
            date_to: None,
            page: None,
            page_size: None,
        });

        let page = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as!(
            InvoiceRow,
            r#"SELECT i.id, i.invoice_number, i.patient_id, i.appointment_id,
                      i.subtotal_cents, i.discount_cents, i.tax_cents, i.total_cents,
                      i.status AS "status: _", i.due_date, i.paid_at, i.notes,
                      i.created_at, i.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name
               FROM invoices i
               LEFT JOIN patients p ON p.id = i.patient_id
               WHERE
                 ($1::uuid IS NULL OR i.patient_id = $1)
                 AND ($2::invoice_status IS NULL OR i.status = $2)
                 AND ($3::date IS NULL OR i.created_at::date >= $3)
                 AND ($4::date IS NULL OR i.created_at::date <= $4)
               ORDER BY i.created_at DESC
               LIMIT $5 OFFSET $6"#,
            f.patient_id,
            f.status as Option<crate::domains::billing::model::InvoiceStatus>,
            f.date_from,
            f.date_to,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM invoices i
               WHERE
                 ($1::uuid IS NULL OR i.patient_id = $1)
                 AND ($2::invoice_status IS NULL OR i.status = $2)
                 AND ($3::date IS NULL OR i.created_at::date >= $3)
                 AND ($4::date IS NULL OR i.created_at::date <= $4)"#,
            f.patient_id,
            f.status as Option<crate::domains::billing::model::InvoiceStatus>,
            f.date_from,
            f.date_to,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(build_invoice(pool, row).await.gql()?);
        }

        Ok(InvoicePage { items, total, page, page_size })
    }

    /// Billing summary for a given month (defaults to current month).
    async fn billing_summary(
        &self,
        ctx: &Context<'_>,
        year: Option<i32>,
        month: Option<i32>,
    ) -> AppResult<BillingSummary> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query!(
            r#"SELECT
                 COALESCE(SUM(i.total_cents), 0)::BIGINT AS "total_billed!: i64",
                 COALESCE((SELECT SUM(ip.amount_cents) FROM invoice_payments ip
                            WHERE ($1::int IS NULL OR EXTRACT(YEAR FROM ip.payment_date) = $1)
                              AND ($2::int IS NULL OR EXTRACT(MONTH FROM ip.payment_date) = $2)
                 ), 0)::BIGINT AS "total_collected!: i64",
                 COALESCE(SUM(i.total_cents - COALESCE(p.paid, 0)) FILTER (WHERE i.status IN ('pending','overdue')), 0)::BIGINT AS "total_outstanding!: i64"
               FROM invoices i
               LEFT JOIN (
                 SELECT invoice_id, SUM(amount_cents) AS paid
                 FROM invoice_payments
                 GROUP BY invoice_id
               ) p ON p.invoice_id = i.id
               WHERE
                 ($1::int IS NULL OR EXTRACT(YEAR  FROM i.created_at) = $1)
                 AND ($2::int IS NULL OR EXTRACT(MONTH FROM i.created_at) = $2)"#,
            year,
            month,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(BillingSummary {
            total_billed_cents:       row.total_billed,
            total_collected_cents:    row.total_collected,
            total_outstanding_cents:  row.total_outstanding,
        })
    }
}
