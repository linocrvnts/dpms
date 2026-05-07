use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Enums ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "duplicate_candidate_status", rename_all = "snake_case")]
pub enum DuplicateCandidateStatus {
    Pending,
    ConfirmedDuplicate,
    NotDuplicate,
    Merged,
    Ignored,
}

// ── Database rows ─────────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
pub struct DuplicateCandidateRow {
    pub id: Uuid,
    pub source_patient_id: Uuid,
    pub matched_patient_id: Uuid,
    pub confidence_score: f64,
    pub match_reason: Option<String>,
    pub status: DuplicateCandidateStatus,
    pub reviewed_by: Option<Uuid>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[allow(dead_code)]
    pub updated_at: DateTime<Utc>,
    // Joined fields from source patient
    pub source_first_name: Option<String>,
    pub source_last_name: Option<String>,
    pub source_date_of_birth: Option<NaiveDate>,
    pub source_phone: Option<String>,
    // Joined fields from matched patient
    pub matched_first_name: Option<String>,
    pub matched_last_name: Option<String>,
    pub matched_date_of_birth: Option<NaiveDate>,
    pub matched_phone: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct MergeHistoryRow {
    pub id: Uuid,
    pub source_patient_id: Uuid,
    pub target_patient_id: Uuid,
    pub merged_by: Uuid,
    pub merged_at: DateTime<Utc>,
    pub merge_reason: Option<String>,
    #[allow(dead_code)]
    pub snapshot_before_merge: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

// ── GraphQL output types ──────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct DuplicateCandidatePatientSummary {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub date_of_birth: Option<NaiveDate>,
    pub phone: Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct DuplicateCandidateEntry {
    pub id: Uuid,
    pub source_patient: DuplicateCandidatePatientSummary,
    pub matched_patient: DuplicateCandidatePatientSummary,
    pub confidence_score: f64,
    pub match_reason: Option<String>,
    pub status: DuplicateCandidateStatus,
    pub reviewed_by: Option<Uuid>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl From<DuplicateCandidateRow> for DuplicateCandidateEntry {
    fn from(r: DuplicateCandidateRow) -> Self {
        DuplicateCandidateEntry {
            id: r.id,
            source_patient: DuplicateCandidatePatientSummary {
                id: r.source_patient_id,
                first_name: r.source_first_name.unwrap_or_default(),
                last_name: r.source_last_name.unwrap_or_default(),
                date_of_birth: r.source_date_of_birth,
                phone: r.source_phone,
            },
            matched_patient: DuplicateCandidatePatientSummary {
                id: r.matched_patient_id,
                first_name: r.matched_first_name.unwrap_or_default(),
                last_name: r.matched_last_name.unwrap_or_default(),
                date_of_birth: r.matched_date_of_birth,
                phone: r.matched_phone,
            },
            confidence_score: r.confidence_score,
            match_reason: r.match_reason,
            status: r.status,
            reviewed_by: r.reviewed_by,
            reviewed_at: r.reviewed_at,
            created_at: r.created_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct DuplicateCandidatePage {
    pub items: Vec<DuplicateCandidateEntry>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(SimpleObject, Debug)]
pub struct MergeHistoryEntry {
    pub id: Uuid,
    pub source_patient_id: Uuid,
    pub target_patient_id: Uuid,
    pub merged_by: Uuid,
    pub merged_at: DateTime<Utc>,
    pub merge_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<MergeHistoryRow> for MergeHistoryEntry {
    fn from(r: MergeHistoryRow) -> Self {
        MergeHistoryEntry {
            id: r.id,
            source_patient_id: r.source_patient_id,
            target_patient_id: r.target_patient_id,
            merged_by: r.merged_by,
            merged_at: r.merged_at,
            merge_reason: r.merge_reason,
            created_at: r.created_at,
        }
    }
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum DuplicateCandidateSort {
    /// Highest confidence score first (default)
    ConfidenceDesc,
    /// Most recently created first
    CreatedDesc,
}

#[derive(InputObject)]
pub struct DuplicateCandidateFilter {
    pub status: Option<DuplicateCandidateStatus>,
    pub patient_id: Option<Uuid>,
    /// Minimum confidence score (0–100). Candidates below this are excluded.
    pub min_confidence: Option<f64>,
    /// Sort order. Defaults to `CONFIDENCE_DESC`.
    pub sort_by: Option<DuplicateCandidateSort>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

#[derive(InputObject)]
pub struct MergePatientInput {
    /// The candidate entry ID being resolved
    pub candidate_id: Uuid,
    /// The patient to keep (canonical)
    pub target_patient_id: Uuid,
    /// The patient to merge away (will be marked as merged)
    pub source_patient_id: Uuid,
    pub merge_reason: Option<String>,
}
