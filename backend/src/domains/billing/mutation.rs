use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{AddInvoicePaymentInput, CreateInvoiceInput, Invoice, InvoiceRow};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::domains::commissions::{compute_commissions, void_commissions_for_invoice};
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};
use super::query::build_invoice;

#[derive(Default)]
pub struct BillingMutation;

#[Object]
impl BillingMutation {
    /// Create a new invoice. Lines are inserted into invoice_lines and the
    /// totals are computed server-side to prevent client-side tampering.
    async fn create_invoice(
        &self,
        ctx: &Context<'_>,
        input: CreateInvoiceInput,
    ) -> AppResult<Invoice> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Compute subtotal from lines
        let subtotal_cents: i64 = input.lines.iter()
            .map(|l| l.unit_price_cents * l.quantity as i64)
            .sum();

        let discount_cents = input.discount_cents.unwrap_or(0);
        let tax_cents = input.tax_cents.unwrap_or(0);
        let total_cents = subtotal_cents - discount_cents + tax_cents;

        // Generate invoice number: INV-YYYYMMDD-XXXX
        let invoice_number: String = sqlx::query_scalar!(
            r#"SELECT 'INV-' || TO_CHAR(NOW(), 'YYYYMMDD') || '-' ||
                      LPAD(NEXTVAL('invoice_number_seq')::text, 4, '0')"#
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or_else(|| format!("INV-{}", Uuid::new_v4()));

        let invoice_id = Uuid::new_v4();

        // Use a transaction so lines + invoice are atomic
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"INSERT INTO invoices (id, invoice_number, patient_id, appointment_id,
                                     subtotal_cents, discount_cents, tax_cents, total_cents,
                                     due_date, notes)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
            invoice_id,
            invoice_number,
            input.patient_id,
            input.appointment_id,
            subtotal_cents,
            discount_cents,
            tax_cents,
            total_cents,
            input.due_date,
            input.notes,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        for line in &input.lines {
            sqlx::query!(
                r#"INSERT INTO invoice_lines (id, invoice_id, treatment_id, quantity, unit_price_cents, line_total_cents)
                   VALUES ($1,$2,$3,$4,$5,$6)"#,
                Uuid::new_v4(),
                invoice_id,
                line.treatment_id,
                line.quantity,
                line.unit_price_cents,
                line.unit_price_cents * line.quantity as i64,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Fetch the full row with joins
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
            invoice_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let invoice = build_invoice(pool, row).await.gql()?;

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = invoice.patient_name.clone().unwrap_or_default();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "invoice",
            Some(&invoice.id.to_string()),
            Some(&invoice.invoice_number),
            Some(&format!("Patient: {}", patient_name)), app_ctx).await;

        Ok(invoice)
    }

    /// Record a payment against an invoice.
    /// Auto-updates status to 'paid' when balance reaches zero.
    async fn add_invoice_payment(
        &self,
        ctx: &Context<'_>,
        input: AddInvoicePaymentInput,
    ) -> AppResult<Invoice> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let payment_date = input.payment_date
            .unwrap_or_else(|| chrono::Local::now().date_naive());

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let created_by = claims.as_ref()
            .and_then(|c| Uuid::parse_str(&c.sub).ok());

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Insert payment
        let payment_id = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO invoice_payments (id, invoice_id, amount_cents, payment_date, payment_method, notes, created_by)
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
            payment_id,
            input.invoice_id,
            input.amount_cents,
            payment_date,
            input.payment_method,
            input.notes,
            created_by,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Check if fully paid — sum all payments
        let total_paid: i64 = sqlx::query_scalar!(
            "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT FROM invoice_payments WHERE invoice_id = $1",
            input.invoice_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let invoice_total: i64 = sqlx::query_scalar!(
            "SELECT total_cents FROM invoices WHERE id = $1",
            input.invoice_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Auto-update status
        let became_paid = total_paid >= invoice_total;
        if became_paid {
            sqlx::query!(
                "UPDATE invoices SET status = 'paid', paid_at = NOW(), updated_at = NOW() WHERE id = $1",
                input.invoice_id
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Compute commissions when invoice transitions to fully paid.
        // Non-blocking: log error but don't fail the payment response.
        if became_paid {
            if let Err(e) = compute_commissions(pool, input.invoice_id, chrono::Utc::now()).await {
                tracing::error!(
                    invoice_id = %input.invoice_id,
                    error = ?e,
                    "Failed to compute commissions for paid invoice"
                );
            }
        }

        // Auto-record cash-in entry when payment method is cash — non-fatal.
        // Uses ON CONFLICT to prevent duplicate entries (idempotency).
        if input.payment_method.as_deref() == Some("cash") {
            let _ = sqlx::query!(
                r#"INSERT INTO cash_register_entries
                     (id, branch_id, entry_type, category, amount_cents, description,
                      reference_type, reference_id, source, date, recorded_by)
                   SELECT gen_random_uuid(),
                          i.branch_id,
                          'cash_in',
                          'patient_payment',
                          $1,
                          'Invoice ' || i.invoice_number,
                          'invoice_payment',
                          $2,
                          'billing',
                          $3,
                          $4
                   FROM invoices i WHERE i.id = $5
                   ON CONFLICT (reference_type, reference_id)
                      WHERE reference_type IS NOT NULL AND reference_id IS NOT NULL AND voided_at IS NULL
                   DO NOTHING"#,
                input.amount_cents,
                payment_id,
                payment_date,
                created_by,
                input.invoice_id,
            )
            .execute(pool)
            .await;
        }

        // Fetch updated invoice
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
            input.invoice_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let invoice = build_invoice(pool, row).await.gql()?;

        // Audit
        let _ = audit(pool,
            created_by,
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "invoice",
            Some(&invoice.id.to_string()),
            Some(&invoice.invoice_number),
            Some(&format!("Payment ₱{:.2}", input.amount_cents as f64 / 100.0)), app_ctx).await;

        Ok(invoice)
    }

    /// Void/cancel an invoice.
    async fn cancel_invoice(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        let result = sqlx::query!(
            "UPDATE invoices SET status = 'cancelled', updated_at = NOW() WHERE id = $1",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(format!("Invoice {} not found", id)).extend());
        }

        // Unlink treatment records so they can be re-invoiced
        sqlx::query!(
            "UPDATE treatment_records SET invoice_id = NULL WHERE invoice_id = $1",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Void all commission entries linked to this invoice.
        // Non-blocking: log errors but don't fail the cancellation.
        if let Err(e) = void_commissions_for_invoice(pool, id, "Invoice cancelled", chrono::Utc::now()).await {
            tracing::error!(
                invoice_id = %id,
                error = ?e,
                "Failed to void commissions for cancelled invoice"
            );
        }

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let invoice_number = sqlx::query_scalar!(
            "SELECT invoice_number FROM invoices WHERE id = $1",
            id
        ).fetch_optional(pool).await.ok().flatten();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "deleted", "invoice",
            Some(&id.to_string()),
            invoice_number.as_deref(),
            Some("Cancelled"), app_ctx).await;

        Ok(true)
    }

    /// Generate an invoice from one or more treatment records.
    /// Copies each record's lines as invoice lines and links the records to the invoice.
    async fn generate_invoice_from_records(
        &self,
        ctx: &Context<'_>,
        record_ids: Vec<Uuid>,
    ) -> AppResult<Invoice> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        if record_ids.is_empty() {
            return Err(AppError::BadRequest("No treatment records selected.".into()).extend());
        }

        // Fetch patient_id from first record — all must belong to same patient
        let first = sqlx::query!(
            "SELECT patient_id, appointment_id FROM treatment_records WHERE id = $1",
            record_ids[0]
        )
        .fetch_optional(pool).await.map_err(AppError::Database).gql()?
        .ok_or_else(|| AppError::NotFound("Treatment record not found".into()).extend())?;

        let patient_id = first.patient_id;

        // Verify all records belong to same patient and have no invoice yet
        for rid in &record_ids {
            let r = sqlx::query!(
                "SELECT patient_id, invoice_id FROM treatment_records WHERE id = $1", rid
            )
            .fetch_optional(pool).await.map_err(AppError::Database).gql()?
            .ok_or_else(|| AppError::NotFound(format!("Treatment record {} not found", rid)).extend())?;

            if r.patient_id != patient_id {
                return Err(AppError::BadRequest(
                    "All treatment records must belong to the same patient.".into()
                ).extend());
            }
            if r.invoice_id.is_some() {
                return Err(AppError::BadRequest(
                    format!("Treatment record {} already has an invoice.", rid)
                ).extend());
            }
        }

        // Fetch all lines from all records
        let lines = sqlx::query!(
            "SELECT treatment_id, procedure_name, amount_charged_cents
             FROM treatment_record_lines
             WHERE record_id = ANY($1)
             ORDER BY record_id, sort_order",
            &record_ids
        )
        .fetch_all(pool).await.map_err(AppError::Database).gql()?;

        if lines.is_empty() {
            return Err(AppError::BadRequest(
                "Selected treatment records have no procedure lines.".into()
            ).extend());
        }

        let subtotal_cents: i64 = lines.iter().map(|l| l.amount_charged_cents).sum();

        let invoice_number: String = sqlx::query_scalar!(
            r#"SELECT 'INV-' || TO_CHAR(NOW(), 'YYYYMMDD') || '-' ||
                      LPAD(NEXTVAL('invoice_number_seq')::text, 4, '0')"#
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?
        .unwrap_or_else(|| format!("INV-{}", Uuid::new_v4()));

        let invoice_id = Uuid::new_v4();
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"INSERT INTO invoices (id, invoice_number, patient_id,
                                     subtotal_cents, discount_cents, tax_cents, total_cents)
               VALUES ($1,$2,$3,$4,0,0,$4)"#,
            invoice_id, invoice_number, patient_id, subtotal_cents,
        )
        .execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        for line in &lines {
            sqlx::query!(
                r#"INSERT INTO invoice_lines (id, invoice_id, treatment_id, quantity, unit_price_cents, line_total_cents)
                   VALUES ($1,$2,$3,1,$4,$4)"#,
                Uuid::new_v4(), invoice_id, line.treatment_id, line.amount_charged_cents,
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        // Link all treatment records to this invoice
        for rid in &record_ids {
            sqlx::query!(
                "UPDATE treatment_records SET invoice_id = $1 WHERE id = $2",
                invoice_id, rid
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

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
            invoice_id
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?;

        let invoice = build_invoice(pool, row).await.gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "invoice",
            Some(&invoice.id.to_string()),
            Some(&invoice.invoice_number),
            Some(&format!("Generated from {} treatment record(s)", record_ids.len())), app_ctx).await;

        Ok(invoice)
    }
}
