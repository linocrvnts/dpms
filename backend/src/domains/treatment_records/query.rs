use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    TreatmentRecord, TreatmentRecordStaff, TreatmentRecordFilter,
    TreatmentRecordLine, TreatmentRecordPage, TreatmentRecordRow,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct TreatmentRecordQuery;

// ── Helpers ───────────────────────────────────────────────────────────────────

pub async fn load_dentists(pool: &PgPool, record_id: Uuid) -> Result<Vec<TreatmentRecordStaff>, AppError> {
    #[derive(sqlx::FromRow)]
    struct Row { user_id: Option<Uuid>, staff_name: String, role: String }
    let rows = sqlx::query_as_unchecked!(Row,
        "SELECT user_id, staff_name, role FROM treatment_record_staff
         WHERE record_id = $1
         ORDER BY CASE role WHEN 'primary' THEN 0 ELSE 1 END, staff_name", record_id)
        .fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.into_iter().map(|r| TreatmentRecordStaff {
        user_id: r.user_id, staff_name: r.staff_name, role: r.role,
    }).collect())
}

pub async fn load_lines(pool: &PgPool, record_id: Uuid) -> Result<Vec<TreatmentRecordLine>, AppError> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid, record_id: Uuid, tooth_numbers: serde_json::Value,
        treatment_id: Option<Uuid>, procedure_name: Option<String>,
        amount_charged_cents: i64, sort_order: i32,
        plan_id: Option<Uuid>, session_number: Option<i32>,
        lab_fee_cents: Option<i64>, quantity: i32,
    }
    let rows = sqlx::query_as_unchecked!(Row,
        "SELECT id, record_id, tooth_numbers, treatment_id, procedure_name,
                amount_charged_cents, sort_order, plan_id, session_number,
                lab_fee_cents, quantity
         FROM treatment_record_lines WHERE record_id = $1 ORDER BY sort_order", record_id)
        .fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.into_iter().map(|r| TreatmentRecordLine {
        id: r.id, record_id: r.record_id,
        tooth_numbers: r.tooth_numbers.to_string(),
        treatment_id: r.treatment_id, procedure_name: r.procedure_name,
        amount_charged_cents: r.amount_charged_cents, sort_order: r.sort_order,
        plan_id: r.plan_id, session_number: r.session_number,
        lab_fee_cents: r.lab_fee_cents, quantity: r.quantity,
    }).collect())
}

async fn build_record(pool: &PgPool, row: TreatmentRecordRow) -> Result<TreatmentRecord, AppError> {
    let id = row.id;
    let (dentists, lines) = tokio::try_join!(
        load_dentists(pool, id),
        load_lines(pool, id),
    )?;
    Ok(TreatmentRecord::build(row, dentists, lines))
}

pub async fn build_record_pub(pool: &PgPool, row: TreatmentRecordRow) -> Result<TreatmentRecord, AppError> {
    build_record(pool, row).await
}

// ── Queries ───────────────────────────────────────────────────────────────────

#[Object]
impl TreatmentRecordQuery {
    async fn treatment_record(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<TreatmentRecord> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(TreatmentRecordRow,
            r#"SELECT tr.id, tr.patient_id, tr.appointment_id, tr.invoice_id,
                      tr.date, tr.procedure_notes, tr.next_appointment_date,
                      tr.created_at, tr.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name
               FROM treatment_records tr
               LEFT JOIN patients p ON p.id = tr.patient_id
               WHERE tr.id = $1"#, id)
            .fetch_optional(pool).await.map_err(AppError::Database).gql()?
            .ok_or_else(|| AppError::NotFound(format!("Treatment record {} not found", id)).extend())?;

        let record = build_record(pool, row).await.gql()?;

        let _ = audit(pool, Uuid::parse_str(&claims.sub).ok(), Some(claims.name.as_str()),
            "accessed", "treatment_record", Some(&record.id.to_string()),
            record.patient_name.as_deref(), Some("Viewed treatment record"), app_ctx).await;

        Ok(record)
    }

    async fn treatment_records(
        &self, ctx: &Context<'_>, filter: Option<TreatmentRecordFilter>,
    ) -> AppResult<TreatmentRecordPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(TreatmentRecordFilter {
            patient_id: None, appointment_id: None,
            date_from: None, date_to: None, page: None, page_size: None,
        });
        let page      = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset    = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as!(TreatmentRecordRow,
            r#"SELECT tr.id, tr.patient_id, tr.appointment_id, tr.invoice_id,
                      tr.date, tr.procedure_notes, tr.next_appointment_date,
                      tr.created_at, tr.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name
               FROM treatment_records tr
               LEFT JOIN patients p ON p.id = tr.patient_id
               WHERE
                 ($1::uuid IS NULL OR tr.patient_id     = $1)
                 AND ($2::uuid IS NULL OR tr.appointment_id = $2)
                 AND ($3::date IS NULL OR tr.date >= $3)
                 AND ($4::date IS NULL OR tr.date <= $4)
               ORDER BY tr.date DESC, tr.created_at DESC
               LIMIT $5 OFFSET $6"#,
            f.patient_id, f.appointment_id, f.date_from, f.date_to,
            page_size as i64, offset)
            .fetch_all(pool).await.map_err(AppError::Database).gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM treatment_records tr
               WHERE ($1::uuid IS NULL OR tr.patient_id = $1)
                 AND ($2::uuid IS NULL OR tr.appointment_id = $2)
                 AND ($3::date IS NULL OR tr.date >= $3)
                 AND ($4::date IS NULL OR tr.date <= $4)"#,
            f.patient_id, f.appointment_id, f.date_from, f.date_to)
            .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(build_record(pool, row).await.gql()?);
        }

        let _ = audit(pool, Uuid::parse_str(&claims.sub).ok(), Some(claims.name.as_str()),
            "accessed", "treatment_record", None, None, Some("Listed treatment records"), app_ctx).await;

        Ok(TreatmentRecordPage { items, total, page, page_size })
    }
}
