use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Enums ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "attendance_status", rename_all = "snake_case")]
pub enum AttendanceStatus {
    Present,
    HalfDay,
    Absent,
    PaidLeave,
    UnpaidLeave,
}

impl AttendanceStatus {
    /// Multiplier for daily rate computation.
    pub fn rate_multiplier(&self) -> f64 {
        match self {
            AttendanceStatus::Present    => 1.0,
            AttendanceStatus::HalfDay    => 0.5,
            AttendanceStatus::PaidLeave  => 1.0,
            AttendanceStatus::Absent     => 0.0,
            AttendanceStatus::UnpaidLeave => 0.0,
        }
    }
}

// ── Attendance log ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, FromRow)]
pub struct AttendanceLogRow {
    pub id:         Uuid,
    pub user_id:    Uuid,
    pub date:       NaiveDate,
    pub status:     AttendanceStatus,
    pub notes:      Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    // Joined
    pub staff_name: Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct AttendanceLog {
    pub id:         Uuid,
    pub user_id:    Uuid,
    pub date:       NaiveDate,
    pub status:     AttendanceStatus,
    pub notes:      Option<String>,
    pub created_by: Option<Uuid>,
    pub staff_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<AttendanceLogRow> for AttendanceLog {
    fn from(r: AttendanceLogRow) -> Self {
        AttendanceLog {
            id:         r.id,
            user_id:    r.user_id,
            date:       r.date,
            status:     r.status,
            notes:      r.notes,
            created_by: r.created_by,
            staff_name: r.staff_name,
            created_at: r.created_at,
        }
    }
}

// ── Staff daily rate ──────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
pub struct StaffDailyRateRow {
    pub id:             Uuid,
    pub user_id:        Uuid,
    pub daily_rate_cents: i64,
    pub effective_from: NaiveDate,
    pub effective_to:   Option<NaiveDate>,
    pub notes:          Option<String>,
    pub created_at:     DateTime<Utc>,
    // Joined
    pub staff_name:     Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct StaffDailyRate {
    pub id:              Uuid,
    pub user_id:         Uuid,
    pub daily_rate_cents: i64,
    pub effective_from:  NaiveDate,
    pub effective_to:    Option<NaiveDate>,
    pub notes:           Option<String>,
    pub staff_name:      Option<String>,
    pub created_at:      DateTime<Utc>,
}

impl From<StaffDailyRateRow> for StaffDailyRate {
    fn from(r: StaffDailyRateRow) -> Self {
        StaffDailyRate {
            id:               r.id,
            user_id:          r.user_id,
            daily_rate_cents: r.daily_rate_cents,
            effective_from:   r.effective_from,
            effective_to:     r.effective_to,
            notes:            r.notes,
            staff_name:       r.staff_name,
            created_at:       r.created_at,
        }
    }
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct SetAttendanceInput {
    pub user_id: Uuid,
    pub date:    NaiveDate,
    pub status:  AttendanceStatus,
    pub notes:   Option<String>,
}

/// Batch attendance: set multiple staff for one date at once.
#[derive(InputObject)]
pub struct BatchAttendanceEntry {
    pub user_id: Uuid,
    pub status:  AttendanceStatus,
    pub notes:   Option<String>,
}

#[derive(InputObject)]
pub struct SetStaffDailyRateInput {
    pub user_id:          Uuid,
    pub daily_rate_cents: i64,
    pub effective_from:   NaiveDate,
    pub notes:            Option<String>,
}

#[derive(InputObject)]
pub struct AttendanceFilter {
    pub user_id:   Option<Uuid>,
    pub date_from: Option<NaiveDate>,
    pub date_to:   Option<NaiveDate>,
    pub status:    Option<AttendanceStatus>,
}
