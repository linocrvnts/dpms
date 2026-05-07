use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Enums ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "patient_status", rename_all = "snake_case")]
pub enum PatientStatus {
    Active,
    Inactive,
    Archived,
    Merged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "gender", rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "civil_status", rename_all = "snake_case")]
pub enum CivilStatus {
    Single,
    Married,
    Widowed,
    Separated,
    Divorced,
    Annulled,
}

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct PatientRow {
    pub id:         Uuid,

    // Personal information
    pub first_name:  String,
    pub middle_name: Option<String>,
    pub last_name:   String,
    pub suffix:      Option<String>,
    pub nickname:    Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub gender:      Option<Gender>,
    pub civil_status: Option<CivilStatus>,
    pub religion:    Option<String>,
    pub nationality: Option<String>,

    // Contact
    pub address: Option<String>,
    pub phone:   Option<String>,
    pub email:   Option<String>,

    // Emergency contact
    pub emergency_contact_name:         Option<String>,
    pub emergency_contact_relationship: Option<String>,
    pub emergency_contact_phone:        Option<String>,

    // Others
    pub school:       Option<String>,
    pub company:      Option<String>,
    pub occupation:   Option<String>,
    pub office_phone: Option<String>,

    // Referral
    pub referred_by_name:  Option<String>,
    pub referred_by_phone: Option<String>,

    // Photo
    pub photo_key: Option<String>,

    // Status
    pub status:     PatientStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ── GraphQL output type ───────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct Patient {
    pub id: Uuid,

    // Personal information
    pub first_name:   String,
    pub middle_name:  Option<String>,
    pub last_name:    String,
    pub suffix:       Option<String>,
    pub nickname:     Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub gender:       Option<Gender>,
    pub civil_status: Option<CivilStatus>,
    pub religion:     Option<String>,
    pub nationality:  Option<String>,

    // Contact
    pub address: Option<String>,
    pub phone:   Option<String>,
    pub email:   Option<String>,

    // Emergency contact
    pub emergency_contact_name:         Option<String>,
    pub emergency_contact_relationship: Option<String>,
    pub emergency_contact_phone:        Option<String>,

    // Others
    pub school:       Option<String>,
    pub company:      Option<String>,
    pub occupation:   Option<String>,
    pub office_phone: Option<String>,

    // Referral
    pub referred_by_name:  Option<String>,
    pub referred_by_phone: Option<String>,

    // Photo — stable CloudFront URL resolved at query time (not presigned, not raw S3 key).
    // Access requires CloudFront signed cookies issued via /auth/patient-assets-cookies.
    pub photo_url: Option<String>,
    /// CloudFront URL for the 128px thumbnail. Preferred for list views and small avatars.
    pub photo_thumbnail_url: Option<String>,

    // Status
    pub status:     PatientStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<PatientRow> for Patient {
    fn from(r: PatientRow) -> Self {
        Patient {
            id:           r.id,
            first_name:   r.first_name,
            middle_name:  r.middle_name,
            last_name:    r.last_name,
            suffix:       r.suffix,
            nickname:     r.nickname,
            date_of_birth: r.date_of_birth,
            gender:       r.gender,
            civil_status: r.civil_status,
            religion:     r.religion,
            nationality:  r.nationality,
            address:      r.address,
            phone:        r.phone,
            email:        r.email,
            emergency_contact_name:         r.emergency_contact_name,
            emergency_contact_relationship: r.emergency_contact_relationship,
            emergency_contact_phone:        r.emergency_contact_phone,
            school:       r.school,
            company:      r.company,
            occupation:   r.occupation,
            office_phone: r.office_phone,
            referred_by_name:  r.referred_by_name,
            referred_by_phone: r.referred_by_phone,
            photo_url:         None, // resolved by query resolver (CloudFront URL)
            photo_thumbnail_url: None, // resolved by query resolver (CloudFront URL)
            status:        r.status,
            created_at:    r.created_at,
            updated_at:    r.updated_at,
        }
    }
}

// ── Paginated list ────────────────────────────────────────────────────────────

#[derive(SimpleObject)]
pub struct PatientPage {
    pub items:     Vec<Patient>,
    pub total:     i64,
    pub page:      i32,
    pub page_size: i32,
}

// ── Duplicate detection ───────────────────────────────────────────────────────

/// Lightweight result for duplicate-candidate checks.
/// Returns just enough info for the frontend to display a warning.
#[derive(SimpleObject, Debug)]
pub struct DuplicateCandidate {
    pub id:            Uuid,
    pub first_name:    String,
    pub last_name:     String,
    pub date_of_birth: Option<NaiveDate>,
    pub phone:         Option<String>,
    pub status:        PatientStatus,
}

#[derive(InputObject)]
pub struct DuplicateCheckInput {
    pub first_name:    String,
    pub last_name:     String,
    pub date_of_birth: Option<NaiveDate>,
    pub phone:         Option<String>,
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreatePatientInput {
    // Required
    pub first_name: String,
    pub last_name:  String,

    // Personal information (optional)
    pub middle_name:  Option<String>,
    pub nickname:     Option<String>,
    pub suffix:       Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub gender:       Option<Gender>,
    pub civil_status: Option<CivilStatus>,
    pub religion:     Option<String>,
    pub nationality:  Option<String>,

    // Contact (optional)
    pub address: Option<String>,
    pub phone:   Option<String>,
    pub email:   Option<String>,

    // Emergency contact (optional)
    pub emergency_contact_name:         Option<String>,
    pub emergency_contact_relationship: Option<String>,
    pub emergency_contact_phone:        Option<String>,

    // Others (optional)
    pub school:       Option<String>,
    pub company:      Option<String>,
    pub occupation:   Option<String>,
    pub office_phone: Option<String>,

    // Referral (optional)
    pub referred_by_name:  Option<String>,
    pub referred_by_phone: Option<String>,
}

#[derive(InputObject)]
pub struct UpdatePatientInput {
    // Personal information
    pub first_name:   Option<String>,
    pub middle_name:  Option<String>,
    pub last_name:    Option<String>,
    pub suffix:       Option<String>,
    pub nickname:     Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub gender:       Option<Gender>,
    pub civil_status: Option<CivilStatus>,
    pub religion:     Option<String>,
    pub nationality:  Option<String>,

    // Contact
    pub address: Option<String>,
    pub phone:   Option<String>,
    pub email:   Option<String>,

    // Emergency contact
    pub emergency_contact_name:         Option<String>,
    pub emergency_contact_relationship: Option<String>,
    pub emergency_contact_phone:        Option<String>,

    // Others
    pub school:       Option<String>,
    pub company:      Option<String>,
    pub occupation:   Option<String>,
    pub office_phone: Option<String>,

    // Referral
    pub referred_by_name:  Option<String>,
    pub referred_by_phone: Option<String>,

    // Status
    pub status: Option<PatientStatus>,
}

#[derive(InputObject)]
pub struct PatientFilter {
    pub search:    Option<String>,
    pub status:    Option<PatientStatus>,
    /// When true, return only patients with no medical history record.
    pub missing_medical_history: Option<bool>,
    /// When true, return only patients with no informed consent signatures.
    pub missing_consent: Option<bool>,
    pub page:      Option<i32>,
    pub page_size: Option<i32>,
}
