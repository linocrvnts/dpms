use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    CreateTreatmentRecordInput, TreatmentRecord,
    TreatmentRecordRow, UpdateTreatmentRecordInput,
};
use super::query::build_record_pub;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct TreatmentRecordMutation;

// ── Helpers ───────────────────────────────────────────────────────────────────

async fn save_dentists(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    record_id: Uuid,
    dentists: &[super::model::TreatmentRecordDentistInput],
) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM treatment_record_dentists WHERE record_id = $1", record_id)
        .execute(&mut **tx).await.map_err(AppError::Database)?;
    for d in dentists {
        let role = d.role.as_deref().unwrap_or("primary");
        sqlx::query!(
            "INSERT INTO treatment_record_dentists (record_id, user_id, dentist_name, role)
             VALUES ($1,$2,$3,$4) ON CONFLICT (record_id, dentist_name) DO UPDATE SET role=$4",
            record_id, d.user_id, d.dentist_name, role)
            .execute(&mut **tx).await.map_err(AppError::Database)?;
    }
    Ok(())
}

async fn save_lines(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    record_id: Uuid,
    lines: &[super::model::TreatmentRecordLineInput],
) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM treatment_record_lines WHERE record_id = $1", record_id)
        .execute(&mut **tx).await.map_err(AppError::Database)?;
    for (i, l) in lines.iter().enumerate() {
        let tooth_json: serde_json::Value = l.tooth_numbers.as_deref()
            .map(|s| serde_json::from_str(s).unwrap_or(serde_json::json!([])))
            .unwrap_or(serde_json::json!([]));
        let sort = l.sort_order.unwrap_or(i as i32);
        sqlx::query!(
            "INSERT INTO treatment_record_lines
             (id, record_id, tooth_numbers, treatment_id, procedure_name, amount_charged_cents, sort_order, plan_id, session_number)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            Uuid::new_v4(), record_id, tooth_json,
            l.treatment_id, l.procedure_name,
            l.amount_charged_cents, sort,
            l.plan_id, l.session_number)
            .execute(&mut **tx).await.map_err(AppError::Database)?;
    }
    Ok(())
}

async fn fetch_row(pool: &PgPool, id: Uuid) -> Result<TreatmentRecordRow, AppError> {
    sqlx::query_as!(TreatmentRecordRow,
        r#"SELECT tr.id, tr.patient_id, tr.appointment_id, tr.invoice_id,
                  tr.date, tr.procedure_notes, tr.next_appointment_date,
                  tr.created_at, tr.updated_at,
                  p.first_name AS patient_first_name, p.last_name AS patient_last_name
           FROM treatment_records tr
           LEFT JOIN patients p ON p.id = tr.patient_id
           WHERE tr.id = $1"#, id)
        .fetch_optional(pool).await.map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound(format!("Treatment record {} not found", id)))
}

// ── Mutations ─────────────────────────────────────────────────────────────────

#[Object]
impl TreatmentRecordMutation {
    async fn create_treatment_record(
        &self, ctx: &Context<'_>, input: CreateTreatmentRecordInput,
    ) -> AppResult<TreatmentRecord> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Guard: reject treatment records when medical history is incomplete
        let completion = sqlx::query_scalar!(
            "SELECT completion_status FROM patient_medical_history WHERE patient_id = $1",
            input.patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        match completion.as_deref() {
            Some("complete") => { /* OK — proceed */ }
            Some(_) => {
                return Err(AppError::BadRequest(
                    "Medical history is incomplete. Please complete required questions before proceeding.".to_string()
                ).extend());
            }
            None => {
                return Err(AppError::BadRequest(
                    "Medical history is incomplete. Please complete required questions before proceeding.".to_string()
                ).extend());
            }
        }

        // Guard: reject treatment records for unresolved unverified appointments
        if let Some(appt_id) = input.appointment_id {
            let patient_id: Option<Uuid> = sqlx::query_scalar!(
                "SELECT patient_id FROM appointments WHERE id = $1",
                appt_id
            )
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .ok_or_else(|| AppError::NotFound(format!("Appointment {} not found", appt_id)).extend())?;

            if patient_id.is_none() {
                return Err(AppError::BadRequest(
                    "Cannot create treatment record for unresolved unverified appointment. Resolve the patient first.".to_string()
                ).extend());
            }
        }

        let record_id = Uuid::new_v4();
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            "INSERT INTO treatment_records
             (id, patient_id, appointment_id, date, procedure_notes, next_appointment_date)
             VALUES ($1,$2,$3,$4,$5,$6)",
            record_id, input.patient_id, input.appointment_id,
            input.date, input.procedure_notes, input.next_appointment_date)
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        save_dentists(&mut tx, record_id, &input.dentists).await.gql()?;
        save_lines(&mut tx, record_id, &input.lines).await.gql()?;
        tx.commit().await.map_err(AppError::Database).gql()?;

        let row = fetch_row(pool, record_id).await.gql()?;
        let record = build_record_pub(pool, row).await.gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "treatment_record", Some(&record.id.to_string()),
            record.patient_name.as_deref(),
            Some(&format!("Date: {}", record.date))).await;

        Ok(record)
    }

    async fn update_treatment_record(
        &self, ctx: &Context<'_>, id: Uuid, input: UpdateTreatmentRecordInput,
    ) -> AppResult<TreatmentRecord> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // If lines with amounts are being updated, require admin role
        if let Some(lines) = &input.lines {
            let has_amount_change = lines.iter().any(|l| l.amount_charged_cents != 0);
            if has_amount_change {
                app_ctx.require_role("admin").gql()?;
            }
        }
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        let rows = sqlx::query!(
            "UPDATE treatment_records SET
               date                  = COALESCE($1, date),
               procedure_notes       = COALESCE($2, procedure_notes),
               next_appointment_date = COALESCE($3, next_appointment_date),
               updated_at            = NOW()
             WHERE id = $4",
            input.date, input.procedure_notes, input.next_appointment_date, id)
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?.rows_affected();

        if rows == 0 {
            return Err(AppError::NotFound(format!("Treatment record {} not found", id)).extend());
        }

        if let Some(dentists) = &input.dentists {
            save_dentists(&mut tx, id, dentists).await.gql()?;
        }
        if let Some(lines) = &input.lines {
            save_lines(&mut tx, id, lines).await.gql()?;
        }
        tx.commit().await.map_err(AppError::Database).gql()?;

        let row = fetch_row(pool, id).await.gql()?;
        let record = build_record_pub(pool, row).await.gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "treatment_record", Some(&record.id.to_string()),
            record.patient_name.as_deref(), Some("Treatment record updated")).await;

        Ok(record)
    }

    async fn delete_treatment_record(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let rows = sqlx::query!("DELETE FROM treatment_records WHERE id = $1", id)
            .execute(pool).await.map_err(AppError::Database).gql()?.rows_affected();
        if rows == 0 {
            return Err(AppError::NotFound(format!("Treatment record {} not found", id)).extend());
        }

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "deleted", "treatment_record", Some(&id.to_string()),
            None, Some("Treatment record deleted")).await;

        Ok(true)
    }
}
