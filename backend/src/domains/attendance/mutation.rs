use std::collections::HashSet;

use async_graphql::{Context, Object};
use chrono::{NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    AttendanceLog, AttendanceLogRow, AttendanceStatus,
    BatchAttendanceEntry, SetAttendanceInput, SetStaffDailyRateInput,
    StaffDailyRate, StaffDailyRateRow,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct AttendanceMutation;

#[Object]
impl AttendanceMutation {
    /// Set attendance for a single staff member on a given date.
    /// Upserts: if an entry already exists for (user_id, date), it is updated.
    /// No-op if the existing status already matches the incoming status.
    async fn set_attendance(
        &self,
        ctx: &Context<'_>,
        input: SetAttendanceInput,
    ) -> AppResult<AttendanceLog> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_role_checked(pool, "admin").await.gql()?;

        // ── Validation: no future dates ───────────────────────────────
        let today = Utc::now().date_naive();
        if input.date > today {
            return Err(AppError::BadRequest("Attendance date cannot be in the future.".into()).extend());
        }

        // ── No-op check: skip write if status unchanged ──────────────
        let existing = sqlx::query_as_unchecked!(
            AttendanceLogRow,
            r#"SELECT
                 a.id, a.user_id, a.date,
                 a.status AS "status: AttendanceStatus",
                 a.notes, a.created_by, a.created_at,
                 u.first_name || ' ' || u.last_name AS staff_name
               FROM attendance_logs a
               JOIN users u ON u.id = a.user_id
               WHERE a.user_id = $1 AND a.date = $2"#,
            input.user_id,
            input.date,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if let Some(ref row) = existing {
            if row.status == input.status && row.notes == input.notes {
                // Status and notes unchanged — return existing without write or audit
                return Ok(row.clone().into());
            }
        }

        let created_by = Uuid::parse_str(&claims.sub).ok();
        let entry_id = Uuid::new_v4();

        let row = sqlx::query_as_unchecked!(
            AttendanceLogRow,
            r#"INSERT INTO attendance_logs (id, user_id, date, status, notes, created_by)
               VALUES ($1, $2, $3, $4, $5, $6)
               ON CONFLICT (user_id, date)
               DO UPDATE SET status = $4, notes = $5, updated_at = NOW()
               RETURNING
                 id, user_id, date,
                 status AS "status: AttendanceStatus",
                 notes, created_by, created_at,
                 (SELECT first_name || ' ' || last_name FROM users WHERE id = $2) AS staff_name"#,
            entry_id,
            input.user_id,
            input.date,
            input.status as AttendanceStatus,
            input.notes,
            created_by,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let entry: AttendanceLog = row.into();

        let _ = audit(
            pool, created_by, Some(claims.name.as_str()),
            "updated", "attendance",
            Some(&entry.user_id.to_string()),
            entry.staff_name.as_deref(),
            Some(&format!("{} — {:?}", entry.date, entry.status)),
        ).await;

        Ok(entry)
    }

    /// Batch set attendance for multiple staff on a single date.
    /// Convenient for the weekly timesheet grid UI.
    /// Skips no-op entries where the status is already identical.
    async fn batch_set_attendance(
        &self,
        ctx: &Context<'_>,
        date:    NaiveDate,
        entries: Vec<BatchAttendanceEntry>,
    ) -> AppResult<Vec<AttendanceLog>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_role_checked(pool, "admin").await.gql()?;

        // ── Validation: no future dates ───────────────────────────────
        let today = Utc::now().date_naive();
        if date > today {
            return Err(AppError::BadRequest("Attendance date cannot be in the future.".into()).extend());
        }

        // ── Validation: reject duplicate user_ids ─────────────────────
        {
            let mut seen = HashSet::with_capacity(entries.len());
            for e in &entries {
                if !seen.insert(e.user_id) {
                    return Err(AppError::BadRequest(
                        "Duplicate user entries detected in batch request.".into()
                    ).extend());
                }
            }
        }

        // ── Load existing statuses for this date to detect no-ops ─────
        let user_ids: Vec<Uuid> = entries.iter().map(|e| e.user_id).collect();
        let existing_rows = sqlx::query_as_unchecked!(
            AttendanceLogRow,
            r#"SELECT
                 a.id, a.user_id, a.date,
                 a.status AS "status: AttendanceStatus",
                 a.notes, a.created_by, a.created_at,
                 u.first_name || ' ' || u.last_name AS staff_name
               FROM attendance_logs a
               JOIN users u ON u.id = a.user_id
               WHERE a.date = $1 AND a.user_id = ANY($2)"#,
            date,
            &user_ids,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let existing_map: std::collections::HashMap<Uuid, &AttendanceLogRow> =
            existing_rows.iter().map(|r| (r.user_id, r)).collect();

        let created_by = Uuid::parse_str(&claims.sub).ok();
        let mut results = Vec::with_capacity(entries.len());
        let mut wrote_count = 0usize;

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        for e in &entries {
            // Skip no-op: existing status + notes match incoming
            if let Some(existing) = existing_map.get(&e.user_id) {
                if existing.status == e.status && existing.notes == e.notes {
                    results.push((*existing).clone().into());
                    continue;
                }
            }

            let row = sqlx::query_as_unchecked!(
                AttendanceLogRow,
                r#"INSERT INTO attendance_logs (id, user_id, date, status, notes, created_by)
                   VALUES (gen_random_uuid(), $1, $2, $3, $4, $5)
                   ON CONFLICT (user_id, date)
                   DO UPDATE SET status = $3, notes = $4, updated_at = NOW()
                   RETURNING
                     id, user_id, date,
                     status AS "status: AttendanceStatus",
                     notes, created_by, created_at,
                     (SELECT first_name || ' ' || last_name FROM users WHERE id = $1) AS staff_name"#,
                e.user_id,
                date,
                e.status as AttendanceStatus,
                e.notes,
                created_by,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            results.push(row.into());
            wrote_count += 1;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Only audit if we actually wrote something
        if wrote_count > 0 {
            let _ = audit(
                pool, created_by, Some(claims.name.as_str()),
                "updated", "attendance",
                None, None,
                Some(&format!("Batch {} entries for {} ({} written, {} unchanged)",
                    entries.len(), date, wrote_count, entries.len() - wrote_count)),
            ).await;
        }

        Ok(results)
    }

    /// Delete attendance entries for the given user+date pairs.
    /// Used when a status is cleared (reverted to unselected) in the timesheet grid.
    /// Captures the previous status before deletion for audit safety.
    async fn delete_attendance(
        &self,
        ctx: &Context<'_>,
        user_id: Uuid,
        date: NaiveDate,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_role_checked(pool, "admin").await.gql()?;

        let created_by = Uuid::parse_str(&claims.sub).ok();

        // ── Capture previous state before deletion for audit safety ───
        let previous = sqlx::query_as_unchecked!(
            AttendanceLogRow,
            r#"SELECT
                 a.id, a.user_id, a.date,
                 a.status AS "status: AttendanceStatus",
                 a.notes, a.created_by, a.created_at,
                 u.first_name || ' ' || u.last_name AS staff_name
               FROM attendance_logs a
               JOIN users u ON u.id = a.user_id
               WHERE a.user_id = $1 AND a.date = $2"#,
            user_id,
            date,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        sqlx::query!(
            "DELETE FROM attendance_logs WHERE user_id = $1 AND date = $2",
            user_id,
            date,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let staff_name = previous.as_ref().and_then(|p| p.staff_name.clone());
        let previous_status = previous.as_ref()
            .map(|p| format!("{:?}", p.status))
            .unwrap_or_else(|| "unknown".to_string());

        let _ = audit(
            pool, created_by, Some(claims.name.as_str()),
            "deleted", "attendance",
            Some(&user_id.to_string()),
            staff_name.as_deref(),
            Some(&format!("Attendance cleared: user_id={}, date={}, previous_status={}",
                user_id, date, previous_status)),
        ).await;

        Ok(true)
    }

    /// Set a new daily rate for a staff member.
    ///
    /// Flow (inside a transaction):
    /// 1. If a rate with the same (user_id, effective_from) exists → update in place.
    /// 2. Otherwise:
    ///    a. Reject if the new rate would create an overlapping historical range.
    ///    b. Close the current open-ended rate (effective_to = new_from − 1 day).
    ///    c. Insert the new rate with effective_to = NULL.
    ///
    /// The unique partial index `idx_staff_daily_rates_active` enforces at most
    /// one open-ended rate per user. This mutation respects that by always closing
    /// the previous open-ended rate before inserting a new one.
    async fn set_staff_daily_rate(
        &self,
        ctx: &Context<'_>,
        input: SetStaffDailyRateInput,
    ) -> AppResult<StaffDailyRate> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims  = app_ctx.require_role("admin").gql()?;
        let pool    = ctx.data_unchecked::<PgPool>();

        // ── Validation ────────────────────────────────────────────────
        if input.daily_rate_cents <= 0 {
            return Err(AppError::BadRequest("Daily rate must be greater than zero.".into()).extend());
        }

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // 1. Check if a rate already exists for this user with the same effective_from
        let existing = sqlx::query_scalar!(
            "SELECT id FROM staff_daily_rates WHERE user_id = $1 AND effective_from = $2",
            input.user_id,
            input.effective_from,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let row = if let Some(existing_id) = existing {
            // ── Case 1: same effective_from → update in place ─────────
            sqlx::query_as_unchecked!(
                StaffDailyRateRow,
                r#"UPDATE staff_daily_rates
                   SET daily_rate_cents = $1, notes = $2
                   WHERE id = $3
                   RETURNING id, user_id, daily_rate_cents, effective_from, effective_to, notes, created_at,
                             (SELECT first_name || ' ' || last_name FROM users WHERE id = user_id) AS staff_name"#,
                input.daily_rate_cents,
                input.notes,
                existing_id,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?
        } else {
            // ── Case 2: new effective_from → close previous + insert ──

            // 2a. Overlap protection: reject if the new rate's effective_from
            //     falls inside an existing *closed* range for this user.
            let overlap = sqlx::query_scalar!(
                r#"SELECT COUNT(*) FROM staff_daily_rates
                   WHERE user_id = $1
                     AND effective_to IS NOT NULL
                     AND effective_from <= $2
                     AND effective_to >= $2"#,
                input.user_id,
                input.effective_from,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?
            .unwrap_or(0);

            if overlap > 0 {
                return Err(AppError::BadRequest(
                    "The effective date overlaps an existing closed rate range. Choose a different date.".into()
                ).extend());
            }

            // 2b. Close the current open-ended rate for this user
            //     (only if its effective_from is before the new rate's start).
            sqlx::query!(
                "UPDATE staff_daily_rates
                 SET effective_to = $1::date - INTERVAL '1 day'
                 WHERE user_id = $2 AND effective_to IS NULL AND effective_from < $1",
                input.effective_from,
                input.user_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            // 2c. Insert the new rate (effective_to = NULL → becomes the active rate)
            sqlx::query_as_unchecked!(
                StaffDailyRateRow,
                r#"INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from, notes)
                   VALUES ($1, $2, $3, $4, $5)
                   RETURNING id, user_id, daily_rate_cents, effective_from, effective_to, notes, created_at,
                             (SELECT first_name || ' ' || last_name FROM users WHERE id = $2) AS staff_name"#,
                Uuid::new_v4(),
                input.user_id,
                input.daily_rate_cents,
                input.effective_from,
                input.notes,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?
        };

        tx.commit().await.map_err(AppError::Database).gql()?;

        let rate: StaffDailyRate = row.into();

        let _ = audit(
            pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "updated", "staff_daily_rate",
            Some(&rate.user_id.to_string()),
            rate.staff_name.as_deref(),
            Some(&format!("₱{:.2}/day from {}", rate.daily_rate_cents as f64 / 100.0, rate.effective_from)),
        ).await;

        Ok(rate)
    }
}
