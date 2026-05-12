use async_graphql::{Context, Object};
use chrono::{Datelike, NaiveDate, NaiveTime};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Appointment, AppointmentFilter, AppointmentPage, AppointmentRow, AvailableSlotsInput, PatientResolutionStatus, SlotOverlap, TimeSlot};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct AppointmentQuery;

#[Object]
impl AppointmentQuery {
    /// Fetch a single appointment by ID.
    /// HIPAA §164.312(b): PHI access is logged.
    async fn appointment(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<Appointment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as_unchecked!(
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
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Appointment {} not found", id)).extend())?;

        let appt: Appointment = row.into();

        // Audit PHI access — non-fatal
        let patient_name = appt.patient_name.clone().unwrap_or_else(|| "Patient".into());
        let _ = audit(pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed", "appointment",
            Some(&appt.id.to_string()),
            Some(&patient_name),
            Some(&format!("Viewed appointment on {}", appt.date)), app_ctx).await;

        Ok(appt)
    }

    /// Paginated, filterable appointment list.
    /// HIPAA §164.312(b): bulk PHI access is logged.
    async fn appointments(
        &self,
        ctx: &Context<'_>,
        filter: Option<AppointmentFilter>,
    ) -> AppResult<AppointmentPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(AppointmentFilter {
            branch_id: None,
            date: None,
            date_from: None,
            date_to: None,
            patient_id: None,
            dentist_id: None,
            status: None,
            resolution_status: None,
            unresolved_only: None,
            page: None,
            page_size: None,
        });

        let page      = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset    = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as_unchecked!(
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
               WHERE
                 ($1::uuid IS NULL OR a.branch_id = $1)
                 AND ($2::date IS NULL OR a.date = $2)
                 AND ($3::date IS NULL OR a.date >= $3)
                 AND ($4::date IS NULL OR a.date <= $4)
                 AND ($5::uuid IS NULL OR a.patient_id = $5)
                 AND ($6::uuid IS NULL OR a.dentist_id = $6)
                 AND ($7::appointment_status IS NULL OR a.status = $7)
                 AND ($8::patient_resolution_status IS NULL OR a.patient_resolution_status = $8)
                 AND ($9::bool IS NULL OR $9 = FALSE OR a.patient_resolution_status = 'unresolved')
               ORDER BY a.date DESC, a.start_time ASC
               LIMIT $10 OFFSET $11"#,
            f.branch_id,
            f.date,
            f.date_from,
            f.date_to,
            f.patient_id,
            f.dentist_id,
            f.status as Option<crate::domains::appointments::model::AppointmentStatus>,
            f.resolution_status as Option<PatientResolutionStatus>,
            f.unresolved_only,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM appointments a
               WHERE
                 ($1::uuid IS NULL OR a.branch_id = $1)
                 AND ($2::date IS NULL OR a.date = $2)
                 AND ($3::date IS NULL OR a.date >= $3)
                 AND ($4::date IS NULL OR a.date <= $4)
                 AND ($5::uuid IS NULL OR a.patient_id = $5)
                 AND ($6::uuid IS NULL OR a.dentist_id = $6)
                 AND ($7::appointment_status IS NULL OR a.status = $7)
                 AND ($8::patient_resolution_status IS NULL OR a.patient_resolution_status = $8)
                 AND ($9::bool IS NULL OR $9 = FALSE OR a.patient_resolution_status = 'unresolved')"#,
            f.branch_id,
            f.date,
            f.date_from,
            f.date_to,
            f.patient_id,
            f.dentist_id,
            f.status as Option<crate::domains::appointments::model::AppointmentStatus>,
            f.resolution_status as Option<PatientResolutionStatus>,
            f.unresolved_only,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        // Audit bulk PHI access — non-fatal
        let detail = format!("Listed appointments (page {}, {} results)", page, rows.len());
        let _ = audit(pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed", "appointment",
            None, None,
            Some(&detail), app_ctx).await;

        Ok(AppointmentPage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page,
            page_size,
        })
    }

    /// Check for scheduling conflicts for a given branch/date/time.
    /// Returns appointments already booked in that branch during the proposed time window.
    /// Non-blocking — caller decides whether to warn or proceed.
    /// Pass `exclude_id` when editing an existing appointment to exclude it.
    async fn appointment_conflicts(
        &self,
        ctx: &Context<'_>,
        branch_id: Uuid,
        date: NaiveDate,
        start_time: NaiveTime,
        duration_minutes: i32,
        exclude_id: Option<Uuid>,
    ) -> AppResult<Vec<Appointment>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as_unchecked!(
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
               WHERE
                 a.branch_id = $1
                 AND a.date = $2
                 AND a.status NOT IN ('cancelled', 'no_show')
                 AND ($5::uuid IS NULL OR a.id != $5)
                 AND a.start_time < ($3::time + ($4::bigint || ' minutes')::interval)
                 AND (a.start_time + (a.duration_minutes || ' minutes')::interval) > $3::time
               ORDER BY a.start_time"#,
            branch_id,
            date,
            start_time,
            duration_minutes as i64,
            exclude_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Return available time slots for a given branch, date, and duration.
    ///
    /// Generates candidate slots from clinic working hours, stepping by the
    /// configured `appointment_interval_minutes`. Overlap metadata is
    /// informational only — all slots remain bookable.
    ///
    /// Slot states:
    ///   - "available": no overlap with existing appointments
    ///   - "near_conflict": small gap (≤5 min) to an adjacent appointment
    ///   - "conflicting": actual time overlap with an existing appointment
    async fn available_slots(
        &self,
        ctx: &Context<'_>,
        input: AvailableSlotsInput,
    ) -> AppResult<Vec<TimeSlot>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 1. Fetch clinic hours for the requested day
        let dow = input.date.weekday().num_days_from_sunday() as i16;

        let hours = sqlx::query!(
            "SELECT is_open, open_time, close_time FROM clinic_hours WHERE day_of_week = $1",
            dow
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let hours = match hours {
            Some(h) if h.is_open => h,
            _ => return Ok(vec![]),
        };

        let open_time = match hours.open_time {
            Some(t) => t,
            None => return Ok(vec![]),
        };
        let close_time = match hours.close_time {
            Some(t) => t,
            None => return Ok(vec![]),
        };

        let duration = input.duration_minutes;
        if duration <= 0 {
            return Err(AppError::BadRequest("Duration must be greater than 0".into()).extend());
        }

        // Determine slot interval: input override > clinic setting > fallback 30
        let interval = if let Some(i) = input.slot_interval_minutes {
            i.max(5)
        } else {
            let configured: i32 = sqlx::query_scalar!(
                "SELECT appointment_interval_minutes FROM clinic_settings WHERE id = 1"
            )
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;
            configured.max(5)
        };

        // 2. Fetch all existing appointments for the branch/date (no dentist filter)
        let existing = sqlx::query!(
            r#"SELECT a.id, a.start_time, a.duration_minutes,
                      p.first_name AS "patient_first_name?", p.last_name AS "patient_last_name?",
                      d.first_name AS "dentist_first_name?", d.last_name AS "dentist_last_name?"
               FROM appointments a
               LEFT JOIN patients p ON p.id = a.patient_id
               LEFT JOIN users   d ON d.id = a.dentist_id
               WHERE a.branch_id = $1
                 AND a.date = $2
                 AND a.status NOT IN ('cancelled', 'no_show')
                 AND ($3::uuid IS NULL OR a.id != $3)"#,
            input.branch_id,
            input.date,
            input.exclude_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        struct OccupiedSlot {
            id: Uuid,
            start: NaiveTime,
            end: NaiveTime,
            patient_name: Option<String>,
            dentist_name: Option<String>,
        }

        let occupied: Vec<OccupiedSlot> = existing
            .iter()
            .map(|r| {
                let s = r.start_time;
                let e = s + chrono::Duration::minutes(r.duration_minutes as i64);
                let patient_name = match (&r.patient_first_name, &r.patient_last_name) {
                    (Some(f), Some(l)) => Some(format!("{} {}", f, l)),
                    _ => None,
                };
                let dentist_name = match (&r.dentist_first_name, &r.dentist_last_name) {
                    (Some(f), Some(l)) => Some(format!("{} {}", f, l)),
                    _ => None,
                };
                OccupiedSlot { id: r.id, start: s, end: e, patient_name, dentist_name }
            })
            .collect();

        // 3. Generate candidate slots with informational overlap state
        const NEAR_CONFLICT_GAP_MIN: i64 = 5;

        let mut slots = Vec::new();
        let mut candidate = open_time;
        let end_limit = close_time;

        loop {
            let candidate_end = candidate + chrono::Duration::minutes(duration as i64);
            if candidate_end > end_limit {
                break;
            }

            let mut overlaps = Vec::new();

            for occ in &occupied {
                if candidate < occ.end && candidate_end > occ.start {
                    overlaps.push(SlotOverlap {
                        appointment_id: occ.id,
                        patient_name: occ.patient_name.clone(),
                        dentist_name: occ.dentist_name.clone(),
                        start_time: occ.start.format("%H:%M").to_string(),
                        end_time: occ.end.format("%H:%M").to_string(),
                    });
                }
            }

            let state = if !overlaps.is_empty() {
                "conflicting"
            } else {
                let mut near = false;
                for occ in &occupied {
                    if occ.end <= candidate && (candidate - occ.end).num_minutes() <= NEAR_CONFLICT_GAP_MIN {
                        near = true;
                        break;
                    }
                    if candidate_end <= occ.start && (occ.start - candidate_end).num_minutes() <= NEAR_CONFLICT_GAP_MIN {
                        near = true;
                        break;
                    }
                }
                if near { "near_conflict" } else { "available" }
            };

            slots.push(TimeSlot {
                start_time: candidate.format("%H:%M").to_string(),
                end_time: candidate_end.format("%H:%M").to_string(),
                state: state.to_string(),
                overlaps,
            });

            candidate = candidate + chrono::Duration::minutes(interval as i64);
            if interval <= 0 {
                break;
            }
        }

        Ok(slots)
    }
}
