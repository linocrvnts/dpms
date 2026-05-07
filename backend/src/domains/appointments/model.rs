use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "appointment_status", rename_all = "snake_case")]
pub enum AppointmentStatus {
    Pending,
    Confirmed,
    Completed,
    Cancelled,
    NoShow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "patient_resolution_status", rename_all = "snake_case")]
pub enum PatientResolutionStatus {
    Unresolved,
    Linked,
    NewPatient,
}

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct AppointmentRow {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub patient_id: Option<Uuid>,
    pub dentist_id: Option<Uuid>,
    pub treatment_id: Option<Uuid>,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub duration_minutes: i32,
    pub status: AppointmentStatus,
    pub notes: Option<String>,
    pub unverified_name: Option<String>,
    pub unverified_phone: Option<String>,
    pub patient_resolution_status: Option<PatientResolutionStatus>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Joined fields
    pub patient_first_name: Option<String>,
    pub patient_last_name: Option<String>,
    pub dentist_first_name: Option<String>,
    pub dentist_last_name: Option<String>,
    pub treatment_name: Option<String>,
    pub branch_name: Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct Appointment {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub patient_id: Option<Uuid>,
    pub dentist_id: Option<Uuid>,
    pub treatment_id: Option<Uuid>,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub duration_minutes: i32,
    pub status: AppointmentStatus,
    pub notes: Option<String>,
    pub unverified_name: Option<String>,
    pub unverified_phone: Option<String>,
    pub patient_resolution_status: Option<PatientResolutionStatus>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub patient_name: Option<String>,
    pub dentist_name: Option<String>,
    pub treatment_name: Option<String>,
    pub branch_name: Option<String>,
}

impl From<AppointmentRow> for Appointment {
    fn from(r: AppointmentRow) -> Self {
        let patient_name = match (&r.patient_first_name, &r.patient_last_name) {
            (Some(f), Some(l)) => Some(format!("{} {}", f, l)),
            _ => r.unverified_name.clone(),
        };
        let dentist_name = match (&r.dentist_first_name, &r.dentist_last_name) {
            (Some(f), Some(l)) => Some(format!("Dr. {} {}", f, l)),
            _ => None,
        };
        Appointment {
            id: r.id,
            branch_id: r.branch_id,
            patient_id: r.patient_id,
            dentist_id: r.dentist_id,
            treatment_id: r.treatment_id,
            date: r.date,
            start_time: r.start_time,
            duration_minutes: r.duration_minutes,
            status: r.status,
            notes: r.notes,
            unverified_name: r.unverified_name,
            unverified_phone: r.unverified_phone,
            patient_resolution_status: r.patient_resolution_status,
            created_at: r.created_at,
            updated_at: r.updated_at,
            patient_name,
            dentist_name,
            treatment_name: r.treatment_name,
            branch_name: r.branch_name,
        }
    }
}

#[derive(SimpleObject)]
pub struct AppointmentPage {
    pub items: Vec<Appointment>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

// ── Input types ──────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateAppointmentInput {
    pub branch_id: Uuid,
    pub patient_id: Option<Uuid>,
    pub dentist_id: Option<Uuid>,
    pub treatment_id: Option<Uuid>,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub duration_minutes: i32,
    pub notes: Option<String>,
    pub unverified_name: Option<String>,
    pub unverified_phone: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateAppointmentInput {
    pub branch_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub dentist_id: Option<Uuid>,
    pub treatment_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
    pub start_time: Option<NaiveTime>,
    pub duration_minutes: Option<i32>,
    pub status: Option<AppointmentStatus>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct AppointmentFilter {
    pub branch_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    pub patient_id: Option<Uuid>,
    pub dentist_id: Option<Uuid>,
    pub status: Option<AppointmentStatus>,
    pub resolution_status: Option<PatientResolutionStatus>,
    pub unresolved_only: Option<bool>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

#[derive(InputObject)]
pub struct ResolveUnverifiedInput {
    pub patient_id: Uuid,
    pub is_new_patient: Option<bool>,
}

// ── Available-slots types ────────────────────────────────────────────────────

#[derive(SimpleObject, Debug, Clone)]
pub struct SlotOverlap {
    pub appointment_id: Uuid,
    pub patient_name: Option<String>,
    pub dentist_name: Option<String>,
    /// "HH:MM" format
    pub start_time: String,
    /// "HH:MM" format
    pub end_time: String,
}

#[derive(SimpleObject, Debug, Clone)]
pub struct TimeSlot {
    /// "HH:MM" format
    pub start_time: String,
    /// "HH:MM" format
    pub end_time: String,
    /// "available" | "near_conflict" | "conflicting"
    pub state: String,
    /// Overlapping appointments (empty when state is "available" or "near_conflict").
    /// Informational only — overlapping slots remain bookable.
    pub overlaps: Vec<SlotOverlap>,
}

#[derive(InputObject)]
pub struct AvailableSlotsInput {
    pub branch_id: Uuid,
    pub date: NaiveDate,
    pub duration_minutes: i32,
    /// Exclude this appointment from conflict calculation (for edits).
    pub exclude_id: Option<Uuid>,
    /// Override the clinic-configured interval between slot start times in minutes.
    /// If omitted, uses `appointment_interval_minutes` from clinic_settings.
    pub slot_interval_minutes: Option<i32>,
}
