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

/// Valid roles for treatment record staff entries.
const VALID_STAFF_ROLES: &[&str] = &["primary", "assisting", "assistant", "assistant_2", "receptionist"];

async fn save_dentists(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    record_id: Uuid,
    dentists: &[super::model::TreatmentRecordStaffInput],
) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM treatment_record_staff WHERE record_id = $1", record_id)
        .execute(&mut **tx).await.map_err(AppError::Database)?;
    for d in dentists {
        let role = d.role.as_deref().unwrap_or("primary");
        if !VALID_STAFF_ROLES.contains(&role) {
            return Err(AppError::BadRequest(format!(
                "Invalid staff role '{}'. Valid roles: primary, assisting, assistant, assistant_2, receptionist.",
                role
            )));
        }
        sqlx::query!(
            "INSERT INTO treatment_record_staff (record_id, user_id, staff_name, role)
             VALUES ($1,$2,$3,$4) ON CONFLICT (record_id, staff_name) DO UPDATE SET role=$4",
            record_id, d.user_id, d.staff_name, role)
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
        let quantity = l.quantity.unwrap_or(1);
        sqlx::query!(
            "INSERT INTO treatment_record_lines
             (id, record_id, tooth_numbers, treatment_id, procedure_name, amount_charged_cents, sort_order, plan_id, session_number, lab_fee_cents, quantity)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            Uuid::new_v4(), record_id, tooth_json,
            l.treatment_id, l.procedure_name,
            l.amount_charged_cents, sort,
            l.plan_id, l.session_number,
            l.lab_fee_cents, quantity)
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

        // ── Input validation ──────────────────────────────────────────────────
        // Validate patient exists
        let patient_exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1) AS \"exists!\"",
            input.patient_id
        ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
        if !patient_exists {
            return Err(AppError::BadRequest("Patient not found.".to_string()).extend());
        }

        // Validate at least one dentist with a primary role
        if input.dentists.is_empty() {
            return Err(AppError::BadRequest("At least one staff member is required.".to_string()).extend());
        }
        let has_primary = input.dentists.iter().any(|d| d.role.as_deref() == Some("primary") || d.role.is_none());
        if !has_primary {
            return Err(AppError::BadRequest("At least one Primary staff member is required.".to_string()).extend());
        }

        // Validate staff IDs exist and are active
        for d in &input.dentists {
            if let Some(uid) = d.user_id {
                let active: bool = sqlx::query_scalar!(
                    "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND is_active = true) AS \"exists!\"",
                    uid
                ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
                if !active {
                    return Err(AppError::BadRequest(format!("Staff member {} is not active.", d.staff_name)).extend());
                }
            }
        }

        // Validate at least one procedure line
        if input.lines.is_empty() {
            return Err(AppError::BadRequest("At least one procedure line is required.".to_string()).extend());
        }

        // Validate each line
        for l in &input.lines {
            if l.treatment_id.is_none() && l.procedure_name.is_none() {
                return Err(AppError::BadRequest("Each procedure line must have a selected procedure.".to_string()).extend());
            }
            if l.amount_charged_cents < 0 {
                return Err(AppError::BadRequest("Amount charged must be zero or greater.".to_string()).extend());
            }
            // Validate treatment exists and is active
            if let Some(tid) = l.treatment_id {
                let active: bool = sqlx::query_scalar!(
                    "SELECT EXISTS(SELECT 1 FROM treatments WHERE id = $1 AND is_active = true) AS \"exists!\"",
                    tid
                ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
                if !active {
                    return Err(AppError::BadRequest("One or more selected treatments are inactive.".to_string()).extend());
                }
            }
            // Validate plan linkage
            if let Some(plan_id) = l.plan_id {
                let plan_valid: bool = sqlx::query_scalar!(
                    "SELECT EXISTS(SELECT 1 FROM treatment_plans WHERE id = $1 AND patient_id = $2 AND status = 'in_progress') AS \"exists!\"",
                    plan_id, input.patient_id
                ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
                if !plan_valid {
                    return Err(AppError::BadRequest("Linked treatment plan is not valid for this patient.".to_string()).extend());
                }
            }
        }

        // Validate next_appointment_date is not before treatment date
        if let Some(next_date) = input.next_appointment_date {
            if next_date < input.date {
                return Err(AppError::BadRequest("Next appointment date cannot be earlier than the treatment date.".to_string()).extend());
            }
        }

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
            Some(&format!("Date: {}", record.date)), app_ctx).await;

        Ok(record)
    }

    async fn update_treatment_record(
        &self, ctx: &Context<'_>, id: Uuid, input: UpdateTreatmentRecordInput,
    ) -> AppResult<TreatmentRecord> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let is_admin_user = matches!(claims.role.as_str(), "owner" | "admin");

        // Fetch existing record to check lock state
        let existing = fetch_row(pool, id).await.gql()?;

        // Check if record is invoiced
        let is_invoiced = existing.invoice_id.is_some();

        // Check if record has payments (via invoice)
        let has_payments = if let Some(inv_id) = existing.invoice_id {
            let paid: Option<i64> = sqlx::query_scalar!(
                "SELECT COALESCE(SUM(amount_cents)::BIGINT, 0) FROM invoice_payments WHERE invoice_id = $1",
                inv_id
            ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
            paid.unwrap_or(0) > 0
        } else {
            false
        };

        // ── Lock enforcement ──────────────────────────────────────────────────
        // Paid records: fully locked unless admin with override reason
        if has_payments {
            if !is_admin_user {
                return Err(AppError::Forbidden(
                    "This record has been paid. Contact an administrator to make changes.".to_string()
                ).extend());
            }
            // Admin must provide override reason
            let reason = input.override_reason.as_deref().unwrap_or("").trim();
            if reason.is_empty() {
                return Err(AppError::BadRequest(
                    "Override reason is required when editing a paid record.".to_string()
                ).extend());
            }
        }

        // Invoiced records: procedures/amounts locked (even for admin without override)
        if is_invoiced && !has_payments {
            if input.lines.is_some() {
                if !is_admin_user {
                    return Err(AppError::Forbidden(
                        "Procedures and amounts are locked after invoicing.".to_string()
                    ).extend());
                }
                // Admin editing invoiced lines also needs override reason
                let reason = input.override_reason.as_deref().unwrap_or("").trim();
                if reason.is_empty() {
                    return Err(AppError::BadRequest(
                        "Override reason is required when editing invoiced procedures.".to_string()
                    ).extend());
                }
            }
        }

        // Non-admin cannot change amounts on any existing record
        if let Some(lines) = &input.lines {
            if !is_admin_user {
                // Load existing lines to compare amounts
                let existing_lines = super::query::load_lines(pool, id).await.gql()?;
                let existing_total: i64 = existing_lines.iter().map(|l| l.amount_charged_cents).sum();
                let new_total: i64 = lines.iter().map(|l| l.amount_charged_cents).sum();
                if new_total != existing_total {
                    return Err(AppError::Forbidden(
                        "Only administrators can modify charged amounts.".to_string()
                    ).extend());
                }
            }
        }

        // ── Validate dentists if provided ─────────────────────────────────────
        if let Some(dentists) = &input.dentists {
            if dentists.is_empty() {
                return Err(AppError::BadRequest("At least one staff member is required.".to_string()).extend());
            }
            let has_primary = dentists.iter().any(|d| d.role.as_deref() == Some("primary") || d.role.is_none());
            if !has_primary {
                return Err(AppError::BadRequest("At least one Primary staff member is required.".to_string()).extend());
            }
            for d in dentists {
                if let Some(uid) = d.user_id {
                    let active: bool = sqlx::query_scalar!(
                        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND is_active = true) AS \"exists!\"",
                        uid
                    ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
                    if !active {
                        return Err(AppError::BadRequest(format!("Staff member {} is not active.", d.staff_name)).extend());
                    }
                }
            }
        }

        // ── Validate lines if provided ────────────────────────────────────────
        if let Some(lines) = &input.lines {
            if lines.is_empty() {
                return Err(AppError::BadRequest("At least one procedure line is required.".to_string()).extend());
            }
            for l in lines {
                if l.treatment_id.is_none() && l.procedure_name.is_none() {
                    return Err(AppError::BadRequest("Each procedure line must have a selected procedure.".to_string()).extend());
                }
                if l.amount_charged_cents < 0 {
                    return Err(AppError::BadRequest("Amount charged must be zero or greater.".to_string()).extend());
                }
                if let Some(tid) = l.treatment_id {
                    let active: bool = sqlx::query_scalar!(
                        "SELECT EXISTS(SELECT 1 FROM treatments WHERE id = $1 AND is_active = true) AS \"exists!\"",
                        tid
                    ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
                    if !active {
                        return Err(AppError::BadRequest("One or more selected treatments are inactive.".to_string()).extend());
                    }
                }
                if let Some(plan_id) = l.plan_id {
                    let plan_valid: bool = sqlx::query_scalar!(
                        "SELECT EXISTS(SELECT 1 FROM treatment_plans WHERE id = $1 AND patient_id = $2 AND status = 'in_progress') AS \"exists!\"",
                        plan_id, existing.patient_id
                    ).fetch_one(pool).await.map_err(AppError::Database).gql()?;
                    if !plan_valid {
                        return Err(AppError::BadRequest("Linked treatment plan is not valid for this patient.".to_string()).extend());
                    }
                }
            }
        }

        // ── Validate next_appointment_date ────────────────────────────────────
        if let Some(next_date) = input.next_appointment_date {
            let treatment_date = input.date.unwrap_or(existing.date);
            if next_date < treatment_date {
                return Err(AppError::BadRequest("Next appointment date cannot be earlier than the treatment date.".to_string()).extend());
            }
        }

        // ── Perform update ────────────────────────────────────────────────────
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

        // ── Audit with override reason if applicable ──────────────────────────
        let override_reason = input.override_reason.as_deref().unwrap_or("").trim();
        let audit_details = if !override_reason.is_empty() {
            format!("Treatment record updated (admin override: {})", override_reason)
        } else {
            "Treatment record updated".to_string()
        };

        let _ = audit(pool,
            Some(Uuid::parse_str(&claims.sub).ok()).flatten(),
            Some(claims.name.as_str()),
            "updated", "treatment_record", Some(&record.id.to_string()),
            record.patient_name.as_deref(), Some(&audit_details), app_ctx).await;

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
            None, Some("Treatment record deleted"), app_ctx).await;

        Ok(true)
    }
}
