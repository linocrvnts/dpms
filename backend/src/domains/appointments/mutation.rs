use async_graphql::{Context, Object};
use chrono::{Datelike, NaiveDate, NaiveTime};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Appointment, AppointmentRow, AppointmentStatus, CreateAppointmentInput, PatientResolutionStatus, ResolveUnverifiedInput, UpdateAppointmentInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::domains::notifications::create::notify_appointment_created;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct AppointmentMutation;

/// Validate that the given date and time fall within clinic working hours.
/// day_of_week: 0=Sunday … 6=Saturday (matches PostgreSQL's EXTRACT(DOW ...)).
async fn validate_working_hours(
    pool: &PgPool,
    date: NaiveDate,
    start_time: NaiveTime,
    duration_minutes: i32,
) -> Result<(), AppError> {
    // PostgreSQL DOW: 0=Sunday, 1=Monday … 6=Saturday
    let dow = date.weekday().num_days_from_sunday() as i16;

    let hours = sqlx::query!(
        "SELECT is_open, open_time, close_time FROM clinic_hours WHERE day_of_week = $1",
        dow
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    let hours = match hours {
        Some(h) => h,
        // No hours configured for this day — allow booking (fail open)
        None => return Ok(()),
    };

    if !hours.is_open {
        return Err(AppError::BadRequest(format!(
            "The clinic is closed on {}s.",
            date.format("%A")
        )));
    }

    let open  = hours.open_time.ok_or_else(|| AppError::BadRequest("Clinic opening time not configured.".into()))?;
    let close = hours.close_time.ok_or_else(|| AppError::BadRequest("Clinic closing time not configured.".into()))?;

    if start_time < open {
        return Err(AppError::BadRequest(format!(
            "Appointment starts before clinic opens at {}.",
            open.format("%H:%M")
        )));
    }

    // Check that the appointment ends by closing time
    let end_time = start_time
        + chrono::Duration::minutes(duration_minutes as i64);

    if end_time > close {
        return Err(AppError::BadRequest(format!(
            "Appointment ends at {} which is after clinic closes at {}.",
            end_time.format("%H:%M"),
            close.format("%H:%M")
        )));
    }

    Ok(())
}

#[Object]
impl AppointmentMutation {
    async fn create_appointment(
        &self,
        ctx: &Context<'_>,
        input: CreateAppointmentInput,
    ) -> AppResult<Appointment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Validate: exactly one of patient_id or unverified_name must be provided
        match (&input.patient_id, &input.unverified_name) {
            (Some(_), Some(_)) => {
                return Err(AppError::BadRequest("Provide patientId or unverifiedName, not both".into()).extend());
            }
            (None, None) => {
                return Err(AppError::BadRequest("Provide either patientId or unverifiedName".into()).extend());
            }
            _ => {}
        }

        // Validate unverified patient name is not blank
        if let Some(ref name) = input.unverified_name {
            if name.trim().is_empty() {
                return Err(AppError::BadRequest("Unverified patient name cannot be blank".into()).extend());
            }
        }

        // Derive patient_resolution_status for unverified patient appointments
        let patient_resolution_status: Option<PatientResolutionStatus> =
            input.unverified_name.as_ref().map(|_| PatientResolutionStatus::Unresolved);

        // Validate against clinic working hours before inserting
        validate_working_hours(pool, input.date, input.start_time, input.duration_minutes)
            .await
            .gql()?;

        let row = sqlx::query_as_unchecked!(
            AppointmentRow,
            r#"WITH ins AS (
                 INSERT INTO appointments
                   (id, branch_id, patient_id, dentist_id, treatment_id,
                    date, start_time, duration_minutes, notes,
                    unverified_name, unverified_phone, patient_resolution_status)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
                 RETURNING *
               )
               SELECT ins.id, ins.branch_id, ins.patient_id, ins.dentist_id, ins.treatment_id,
                      ins.date, ins.start_time, ins.duration_minutes,
                      ins.status AS "status: _", ins.notes,
                      ins.unverified_name, ins.unverified_phone,
                      ins.patient_resolution_status AS "patient_resolution_status: _",
                      ins.created_at, ins.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name,
                      d.first_name AS dentist_first_name, d.last_name AS dentist_last_name,
                      t.name AS treatment_name,
                      b.name AS branch_name
               FROM ins
               LEFT JOIN patients   p ON p.id = ins.patient_id
               LEFT JOIN users      d ON d.id = ins.dentist_id
               LEFT JOIN treatments t ON t.id = ins.treatment_id
               LEFT JOIN branches   b ON b.id = ins.branch_id"#,
            Uuid::new_v4(),
            input.branch_id,
            input.patient_id,
            input.dentist_id,
            input.treatment_id,
            input.date,
            input.start_time,
            input.duration_minutes,
            input.notes,
            input.unverified_name,
            input.unverified_phone,
            patient_resolution_status as Option<PatientResolutionStatus>,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let appointment: Appointment = row.into();

        // Fire notification to the dentist — non-fatal if it fails
        let patient_name = appointment.patient_name.clone()
            .unwrap_or_else(|| appointment.unverified_name.clone()
                .unwrap_or_else(|| "Patient".into()));
        if let Some(dentist_id) = appointment.dentist_id {
            let _ = notify_appointment_created(
                pool,
                dentist_id,
                &patient_name,
                &appointment.date.format("%b %-d, %Y").to_string(),
                &appointment.start_time.format("%I:%M %p").to_string(),
            ).await;
        }

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "appointment",
            Some(&appointment.id.to_string()),
            Some(&patient_name),
            Some(&format!("{} at {}", appointment.date, appointment.start_time)), app_ctx).await;

        Ok(appointment)
    }

    async fn update_appointment(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        mut input: UpdateAppointmentInput,
    ) -> AppResult<Appointment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // If date or time is being changed, re-validate working hours.
        // Fetch the current appointment to fill in any unchanged fields.
        if input.date.is_some() || input.start_time.is_some() || input.duration_minutes.is_some() {
            let current = sqlx::query!(
                "SELECT date, start_time, duration_minutes FROM appointments WHERE id = $1",
                id
            )
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .ok_or_else(|| AppError::NotFound(format!("Appointment {} not found", id)).extend())?;

            let date     = input.date.unwrap_or(current.date);
            let time     = input.start_time.unwrap_or(current.start_time);
            let duration = input.duration_minutes.unwrap_or(current.duration_minutes);

            validate_working_hours(pool, date, time, duration)
                .await
                .gql()?;
        }

        // Unverified patient guard: if this appointment has a patient_resolution_status
        // (i.e. it is an unverified patient), silently ignore any patient_id change.
        // Patient linking must go through resolveUnverifiedAppointment instead.
        if input.patient_id.is_some() {
            let resolution = sqlx::query_scalar!(
                r#"SELECT patient_resolution_status AS "patient_resolution_status: PatientResolutionStatus" FROM appointments WHERE id = $1"#,
                id
            )
            .fetch_optional(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .ok_or_else(|| AppError::NotFound(format!("Appointment {} not found", id)).extend())?;

            if resolution.is_some() {
                input.patient_id = None;
            }
        }

        let row = sqlx::query_as_unchecked!(
            AppointmentRow,
            r#"WITH upd AS (
                 UPDATE appointments SET
                   branch_id        = COALESCE($1, branch_id),
                   patient_id       = COALESCE($2, patient_id),
                   dentist_id       = COALESCE($3, dentist_id),
                   treatment_id     = COALESCE($4, treatment_id),
                   date             = COALESCE($5, date),
                   start_time       = COALESCE($6, start_time),
                   duration_minutes = COALESCE($7, duration_minutes),
                   status           = COALESCE($8, status),
                   notes            = COALESCE($9, notes),
                   updated_at       = NOW()
                 WHERE id = $10
                 RETURNING *
               )
               SELECT upd.id, upd.branch_id, upd.patient_id, upd.dentist_id, upd.treatment_id,
                      upd.date, upd.start_time, upd.duration_minutes,
                      upd.status AS "status: _", upd.notes,
                      upd.unverified_name, upd.unverified_phone,
                      upd.patient_resolution_status AS "patient_resolution_status: _",
                      upd.created_at, upd.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name,
                      d.first_name AS dentist_first_name, d.last_name AS dentist_last_name,
                      t.name AS treatment_name,
                      b.name AS branch_name
               FROM upd
               LEFT JOIN patients   p ON p.id = upd.patient_id
               LEFT JOIN users      d ON d.id = upd.dentist_id
               LEFT JOIN treatments t ON t.id = upd.treatment_id
               LEFT JOIN branches   b ON b.id = upd.branch_id"#,
            input.branch_id,
            input.patient_id,
            input.dentist_id,
            input.treatment_id,
            input.date,
            input.start_time,
            input.duration_minutes,
            input.status as Option<AppointmentStatus>,
            input.notes,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Appointment {} not found", id)).extend())?;

        let appointment: Appointment = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = appointment.patient_name.clone().unwrap_or_else(|| "Patient".into());
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "appointment",
            Some(&appointment.id.to_string()),
            Some(&patient_name),
            Some(&format!("{} at {}", appointment.date, appointment.start_time)), app_ctx).await;

        Ok(appointment)
    }

    async fn cancel_appointment(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let result = sqlx::query!(
            "UPDATE appointments SET status = 'cancelled', updated_at = NOW() WHERE id = $1",
            id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(format!("Appointment {} not found", id)).extend());
        }

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT p.first_name || ' ' || p.last_name FROM appointments a JOIN patients p ON p.id = a.patient_id WHERE a.id = $1",
            id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "deleted", "appointment",
            Some(&id.to_string()),
            patient_name.as_deref(),
            Some("Cancelled"), app_ctx).await;

        Ok(true)
    }

    async fn resolve_unverified_appointment(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: ResolveUnverifiedInput,
    ) -> AppResult<Appointment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Begin transaction for row-level locking
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Lock the appointment row and fetch resolution state
        let row = sqlx::query!(
            r#"SELECT id, patient_id, patient_resolution_status AS "patient_resolution_status: PatientResolutionStatus"
               FROM appointments WHERE id = $1 FOR UPDATE"#,
            id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Appointment {} not found", id)).extend())?;

        // Not an unverified patient if patient_resolution_status is NULL
        let current_status = match row.patient_resolution_status {
            Some(s) => s,
            None => {
                return Err(AppError::BadRequest("Not an unverified patient appointment".into()).extend());
            }
        };

        // Already resolved — check idempotency
        if current_status != PatientResolutionStatus::Unresolved {
            if row.patient_id == Some(input.patient_id) {
                // Idempotent: same patient_id — re-fetch full appointment and return
                let refetched = sqlx::query_as_unchecked!(
                    AppointmentRow,
                    r#"SELECT a.id, a.branch_id, a.patient_id, a.dentist_id, a.treatment_id,
                              a.date, a.start_time, a.duration_minutes,
                              a.status AS "status: _", a.notes,
                              a.unverified_name, a.unverified_phone,
                              a.patient_resolution_status AS "patient_resolution_status: _",
                              a.created_at, a.updated_at,
                              p.first_name AS patient_first_name, p.last_name AS patient_last_name,
                              d.first_name AS dentist_first_name, d.last_name AS dentist_last_name,
                              t.name AS treatment_name,
                              b.name AS branch_name
                       FROM appointments a
                       LEFT JOIN patients   p ON p.id = a.patient_id
                       LEFT JOIN users      d ON d.id = a.dentist_id
                       LEFT JOIN treatments t ON t.id = a.treatment_id
                       LEFT JOIN branches   b ON b.id = a.branch_id
                       WHERE a.id = $1"#,
                    id
                )
                .fetch_one(&mut *tx)
                .await
                .map_err(AppError::Database)
                .gql()?;

                // Commit to release the lock
                tx.commit().await.map_err(AppError::Database).gql()?;

                return Ok(refetched.into());
            } else {
                return Err(AppError::BadRequest("Already resolved to a different patient".into()).extend());
            }
        }

        // Validate that the target patient exists
        let patient_exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1)",
            input.patient_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(false);

        if !patient_exists {
            return Err(AppError::NotFound("Patient not found".into()).extend());
        }

        // Determine resolution status
        let new_status = if input.is_new_patient.unwrap_or(false) {
            PatientResolutionStatus::NewPatient
        } else {
            PatientResolutionStatus::Linked
        };

        // Update the appointment
        sqlx::query!(
            r#"UPDATE appointments
               SET patient_id = $1,
                   patient_resolution_status = $2,
                   updated_at = NOW()
               WHERE id = $3"#,
            input.patient_id,
            new_status as PatientResolutionStatus,
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Commit the transaction
        tx.commit().await.map_err(AppError::Database).gql()?;

        // Re-fetch with JOINs (same pattern as appointment(id) query)
        let refetched = sqlx::query_as_unchecked!(
            AppointmentRow,
            r#"SELECT a.id, a.branch_id, a.patient_id, a.dentist_id, a.treatment_id,
                      a.date, a.start_time, a.duration_minutes,
                      a.status AS "status: _", a.notes,
                      a.unverified_name, a.unverified_phone,
                      a.patient_resolution_status AS "patient_resolution_status: _",
                      a.created_at, a.updated_at,
                      p.first_name AS patient_first_name, p.last_name AS patient_last_name,
                      d.first_name AS dentist_first_name, d.last_name AS dentist_last_name,
                      t.name AS treatment_name,
                      b.name AS branch_name
               FROM appointments a
               LEFT JOIN patients   p ON p.id = a.patient_id
               LEFT JOIN users      d ON d.id = a.dentist_id
               LEFT JOIN treatments t ON t.id = a.treatment_id
               LEFT JOIN branches   b ON b.id = a.branch_id
               WHERE a.id = $1"#,
            id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let appointment: Appointment = refetched.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = appointment.patient_name.clone().unwrap_or_else(|| "Patient".into());
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "appointment",
            Some(&appointment.id.to_string()),
            Some(&patient_name),
            Some(&format!("Resolved unverified patient to {}", patient_name)), app_ctx).await;

        Ok(appointment)
    }
}
