use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ══════════════════════════════════════════════════════════════════════════════
// ENUMS
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dpa_lawful_basis", rename_all = "snake_case")]
pub enum LawfulBasis {
    Consent,
    Contract,
    LegalObligation,
    VitalInterest,
    PublicAuthority,
    LegitimateInterest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dpa_consent_status", rename_all = "snake_case")]
pub enum ConsentStatus {
    Granted,
    Withdrawn,
    Expired,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dpa_request_type", rename_all = "snake_case")]
pub enum DsrRequestType {
    Access,
    Correction,
    Erasure,
    Blocking,
    Objection,
    Portability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dpa_request_status", rename_all = "snake_case")]
pub enum DsrRequestStatus {
    Submitted,
    IdentityVerificationRequired,
    InReview,
    Approved,
    Rejected,
    Fulfilled,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dpa_breach_risk_level", rename_all = "snake_case")]
pub enum BreachRiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dpa_breach_status", rename_all = "snake_case")]
pub enum BreachStatus {
    Detected,
    Investigating,
    Contained,
    NpcNotified,
    SubjectsNotified,
    Resolved,
    Closed,
}

// ══════════════════════════════════════════════════════════════════════════════
// PRIVACY NOTICE (Priority 1)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct PrivacyNoticeRow {
    pub id: Uuid,
    pub version: String,
    pub title: String,
    pub body: String,
    pub change_summary: Option<String>,
    pub is_active: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct PrivacyNotice {
    pub id: Uuid,
    pub version: String,
    pub title: String,
    pub body: String,
    pub change_summary: Option<String>,
    pub is_active: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl From<PrivacyNoticeRow> for PrivacyNotice {
    fn from(r: PrivacyNoticeRow) -> Self {
        PrivacyNotice {
            id: r.id,
            version: r.version,
            title: r.title,
            body: r.body,
            change_summary: r.change_summary,
            is_active: r.is_active,
            published_at: r.published_at,
            created_at: r.created_at,
        }
    }
}

#[derive(SimpleObject, Debug)]
pub struct PrivacyNoticePage {
    pub items: Vec<PrivacyNotice>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(InputObject)]
pub struct CreatePrivacyNoticeInput {
    pub version: String,
    pub title: Option<String>,
    pub body: String,
    pub change_summary: Option<String>,
    /// Target audience: 'patient' (default) or 'staff'
    pub audience: Option<String>,
}

// ── Acknowledgement ──────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct PrivacyNoticeAcknowledgementRow {
    pub id: Uuid,
    pub privacy_notice_id: Uuid,
    pub patient_id: Uuid,
    pub acknowledged_by_user_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub acknowledged_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct PrivacyNoticeAcknowledgement {
    pub id: Uuid,
    pub privacy_notice_id: Uuid,
    pub privacy_notice_version: Option<String>,
    pub patient_id: Uuid,
    pub acknowledged_by_user_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub acknowledged_at: DateTime<Utc>,
}

#[derive(InputObject)]
pub struct AcknowledgePrivacyNoticeInput {
    pub patient_id: Uuid,
    pub privacy_notice_id: Uuid,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

// ── Re-acknowledgement status ────────────────────────────────────────────────

/// Summary of a patient's privacy notice acknowledgement status.
#[derive(SimpleObject, Debug)]
pub struct PatientPrivacyStatus {
    pub patient_id: Uuid,
    pub patient_name: String,
    /// Whether the patient has acknowledged the current active privacy notice.
    pub is_current: bool,
    /// The version they last acknowledged (null if never acknowledged).
    pub last_acknowledged_version: Option<String>,
    /// When they last acknowledged (null if never).
    pub last_acknowledged_at: Option<DateTime<Utc>>,
    /// The current active notice version they need to acknowledge.
    pub required_version: Option<String>,
}

/// Paginated list of patients pending re-acknowledgement.
#[derive(SimpleObject)]
pub struct PendingReacknowledgementPage {
    pub items: Vec<PatientPrivacyStatus>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

// ══════════════════════════════════════════════════════════════════════════════
// PROCESSING PURPOSES (Priority 1)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct ProcessingPurposeRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub description: String,
    pub data_categories: Vec<String>,
    pub lawful_basis: LawfulBasis,
    pub consent_required: bool,
    pub withdrawal_allowed: bool,
    pub retention_days: Option<i32>,
    pub sharing_recipients: Vec<String>,
    pub is_active: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct ProcessingPurpose {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub description: String,
    pub data_categories: Vec<String>,
    pub lawful_basis: LawfulBasis,
    pub consent_required: bool,
    pub withdrawal_allowed: bool,
    pub retention_days: Option<i32>,
    pub sharing_recipients: Vec<String>,
    pub is_active: bool,
    pub sort_order: i32,
}

impl From<ProcessingPurposeRow> for ProcessingPurpose {
    fn from(r: ProcessingPurposeRow) -> Self {
        ProcessingPurpose {
            id: r.id,
            code: r.code,
            name: r.name,
            description: r.description,
            data_categories: r.data_categories,
            lawful_basis: r.lawful_basis,
            consent_required: r.consent_required,
            withdrawal_allowed: r.withdrawal_allowed,
            retention_days: r.retention_days,
            sharing_recipients: r.sharing_recipients,
            is_active: r.is_active,
            sort_order: r.sort_order,
        }
    }
}

#[derive(InputObject)]
pub struct CreateProcessingPurposeInput {
    pub code: String,
    pub name: String,
    pub description: String,
    pub data_categories: Vec<String>,
    pub lawful_basis: LawfulBasis,
    pub consent_required: Option<bool>,
    pub withdrawal_allowed: Option<bool>,
    pub retention_days: Option<i32>,
    pub sharing_recipients: Option<Vec<String>>,
    pub sort_order: Option<i32>,
}

#[derive(InputObject)]
pub struct UpdateProcessingPurposeInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub data_categories: Option<Vec<String>>,
    pub lawful_basis: Option<LawfulBasis>,
    pub consent_required: Option<bool>,
    pub withdrawal_allowed: Option<bool>,
    pub retention_days: Option<i32>,
    pub sharing_recipients: Option<Vec<String>>,
    pub is_active: Option<bool>,
    pub sort_order: Option<i32>,
}

// ══════════════════════════════════════════════════════════════════════════════
// DATA PROCESSING CONSENT (Priority 2 & 3)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct DataProcessingConsentRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub purpose_id: Uuid,
    pub status: ConsentStatus,
    pub consent_version: Option<String>,
    pub consent_text: Option<String>,
    pub given_by: String,
    pub guardian_name: Option<String>,
    pub guardian_relationship: Option<String>,
    pub recorded_by_user_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub withdrawal_reason: Option<String>,
    pub consented_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct DataProcessingConsent {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub purpose_id: Uuid,
    pub purpose_code: Option<String>,
    pub purpose_name: Option<String>,
    pub status: ConsentStatus,
    pub consent_version: Option<String>,
    pub consent_text: Option<String>,
    pub given_by: String,
    pub guardian_name: Option<String>,
    pub guardian_relationship: Option<String>,
    pub withdrawal_reason: Option<String>,
    pub consented_at: DateTime<Utc>,
}

impl From<DataProcessingConsentRow> for DataProcessingConsent {
    fn from(r: DataProcessingConsentRow) -> Self {
        DataProcessingConsent {
            id: r.id,
            patient_id: r.patient_id,
            purpose_id: r.purpose_id,
            purpose_code: None,
            purpose_name: None,
            status: r.status,
            consent_version: r.consent_version,
            consent_text: r.consent_text,
            given_by: r.given_by,
            guardian_name: r.guardian_name,
            guardian_relationship: r.guardian_relationship,
            withdrawal_reason: r.withdrawal_reason,
            consented_at: r.consented_at,
        }
    }
}

/// Current consent status per purpose for a patient (derived view).
#[derive(SimpleObject, Debug)]
pub struct PatientConsentSummary {
    pub purpose_id: Uuid,
    pub purpose_code: String,
    pub purpose_name: String,
    pub consent_required: bool,
    pub withdrawal_allowed: bool,
    pub current_status: ConsentStatus,
    pub last_updated: Option<DateTime<Utc>>,
}

#[derive(InputObject)]
pub struct GrantConsentInput {
    pub patient_id: Uuid,
    pub purpose_ids: Vec<Uuid>,
    /// Version identifier of the consent text shown
    pub consent_version: Option<String>,
    /// The actual consent text shown to the patient
    pub consent_text: Option<String>,
    /// Who gave consent: 'patient', 'guardian', 'staff_on_behalf'
    pub given_by: Option<String>,
    /// For minors: guardian/parent name
    pub guardian_name: Option<String>,
    /// For minors: relationship to patient
    pub guardian_relationship: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

#[derive(InputObject)]
pub struct WithdrawConsentInput {
    pub patient_id: Uuid,
    pub purpose_id: Uuid,
    pub reason: Option<String>,
}

// ══════════════════════════════════════════════════════════════════════════════
// DATA SUBJECT RIGHTS REQUESTS (Priority 4)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct DataSubjectRequestRow {
    pub id: Uuid,
    pub request_type: DsrRequestType,
    pub patient_id: Uuid,
    pub requester_name: String,
    pub requester_email: Option<String>,
    pub requester_phone: Option<String>,
    pub requester_relationship: Option<String>,
    pub status: DsrRequestStatus,
    pub assigned_to: Option<Uuid>,
    pub due_date: Option<NaiveDate>,
    pub decision_reason: Option<String>,
    pub decision_by: Option<Uuid>,
    pub decision_at: Option<DateTime<Utc>>,
    pub fulfilled_at: Option<DateTime<Utc>>,
    pub fulfilled_by: Option<Uuid>,
    pub description: Option<String>,
    pub export_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct DataSubjectRequest {
    pub id: Uuid,
    pub request_type: DsrRequestType,
    pub patient_id: Uuid,
    pub patient_name: Option<String>,
    pub requester_name: String,
    pub requester_email: Option<String>,
    pub requester_phone: Option<String>,
    pub requester_relationship: Option<String>,
    pub status: DsrRequestStatus,
    pub assigned_to: Option<Uuid>,
    pub assigned_to_name: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub decision_reason: Option<String>,
    pub decision_at: Option<DateTime<Utc>>,
    pub fulfilled_at: Option<DateTime<Utc>>,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct DataSubjectRequestPage {
    pub items: Vec<DataSubjectRequest>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(InputObject)]
pub struct CreateDataSubjectRequestInput {
    pub request_type: DsrRequestType,
    pub patient_id: Uuid,
    pub requester_name: String,
    pub requester_email: Option<String>,
    pub requester_phone: Option<String>,
    pub requester_relationship: Option<String>,
    pub description: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateDataSubjectRequestInput {
    pub status: Option<DsrRequestStatus>,
    pub assigned_to: Option<Uuid>,
    pub due_date: Option<NaiveDate>,
    pub decision_reason: Option<String>,
}

#[derive(InputObject)]
pub struct DataSubjectRequestFilter {
    pub status: Option<DsrRequestStatus>,
    pub request_type: Option<DsrRequestType>,
    pub patient_id: Option<Uuid>,
    pub assigned_to: Option<Uuid>,
    pub search: Option<String>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

// ── Request notes ────────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct DsrNoteRow {
    pub id: Uuid,
    pub request_id: Uuid,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub note: String,
    pub old_status: Option<DsrRequestStatus>,
    pub new_status: Option<DsrRequestStatus>,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct DsrNote {
    pub id: Uuid,
    pub request_id: Uuid,
    pub user_name: Option<String>,
    pub note: String,
    pub old_status: Option<DsrRequestStatus>,
    pub new_status: Option<DsrRequestStatus>,
    pub created_at: DateTime<Utc>,
}

impl From<DsrNoteRow> for DsrNote {
    fn from(r: DsrNoteRow) -> Self {
        DsrNote {
            id: r.id,
            request_id: r.request_id,
            user_name: r.user_name,
            note: r.note,
            old_status: r.old_status,
            new_status: r.new_status,
            created_at: r.created_at,
        }
    }
}

#[derive(InputObject)]
pub struct AddDsrNoteInput {
    pub request_id: Uuid,
    pub note: String,
}

// ══════════════════════════════════════════════════════════════════════════════
// DATA EXPORT (Priority 5)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct DataExportRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub requested_by: Uuid,
    pub request_id: Option<Uuid>,
    pub format: String,
    pub s3_key: Option<String>,
    pub status: String,
    pub included_sections: Vec<String>,
    pub file_size_bytes: Option<i64>,
    pub checksum_sha256: Option<String>,
    pub generated_by: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct DataExport {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: Option<String>,
    pub request_id: Option<Uuid>,
    pub format: String,
    pub status: String,
    pub included_sections: Vec<String>,
    pub file_size_bytes: Option<i64>,
    pub checksum_sha256: Option<String>,
    pub generated_by: Option<String>,
    pub download_url: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(InputObject)]
pub struct RequestDataExportInput {
    pub patient_id: Uuid,
    pub format: Option<String>,
    /// Sections to include: profile, appointments, dental_chart, treatment_records,
    /// prescriptions, billing, consent_records, request_history
    pub sections: Option<Vec<String>>,
    /// Optional link to a data subject request
    pub request_id: Option<Uuid>,
}

/// Input for generating (executing) a data export that is in 'pending' status.
#[derive(InputObject)]
pub struct GenerateDataExportInput {
    /// The data export ID to generate.
    pub export_id: Uuid,
}

// ══════════════════════════════════════════════════════════════════════════════
// BREACH INCIDENTS (Priority 7)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct BreachIncidentRow {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub discovered_at: DateTime<Utc>,
    pub reported_by: Option<Uuid>,
    pub reported_by_name: Option<String>,
    pub affected_data_categories: Vec<String>,
    pub affected_patients_count: Option<i32>,
    pub risk_level: BreachRiskLevel,
    pub containment_steps: Option<String>,
    pub status: BreachStatus,
    pub npc_notification_required: bool,
    pub npc_notification_deadline: Option<DateTime<Utc>>,
    pub npc_notified_at: Option<DateTime<Utc>>,
    pub npc_reference_number: Option<String>,
    pub subject_notification_required: bool,
    pub subject_notified_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolution_summary: Option<String>,
    pub assigned_to: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct BreachIncident {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub discovered_at: DateTime<Utc>,
    pub reported_by_name: Option<String>,
    pub affected_data_categories: Vec<String>,
    pub affected_patients_count: Option<i32>,
    pub risk_level: BreachRiskLevel,
    pub containment_steps: Option<String>,
    pub status: BreachStatus,
    pub npc_notification_required: bool,
    pub npc_notification_deadline: Option<DateTime<Utc>>,
    pub npc_notified_at: Option<DateTime<Utc>>,
    pub npc_reference_number: Option<String>,
    pub subject_notification_required: bool,
    pub subject_notified_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolution_summary: Option<String>,
    pub assigned_to: Option<Uuid>,
    pub assigned_to_name: Option<String>,
    /// Hours remaining until NPC notification deadline (null if not required or already notified)
    pub npc_hours_remaining: Option<f64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct BreachIncidentPage {
    pub items: Vec<BreachIncident>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(InputObject)]
pub struct CreateBreachIncidentInput {
    pub title: String,
    pub description: String,
    pub discovered_at: DateTime<Utc>,
    pub affected_data_categories: Vec<String>,
    pub affected_patients_count: Option<i32>,
    pub risk_level: BreachRiskLevel,
    pub containment_steps: Option<String>,
    pub npc_notification_required: Option<bool>,
    pub subject_notification_required: Option<bool>,
}

#[derive(InputObject)]
pub struct UpdateBreachIncidentInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub affected_data_categories: Option<Vec<String>>,
    pub affected_patients_count: Option<i32>,
    pub risk_level: Option<BreachRiskLevel>,
    pub containment_steps: Option<String>,
    pub status: Option<BreachStatus>,
    pub npc_notification_required: Option<bool>,
    pub npc_notified_at: Option<DateTime<Utc>>,
    pub npc_reference_number: Option<String>,
    pub subject_notification_required: Option<bool>,
    pub subject_notified_at: Option<DateTime<Utc>>,
    pub resolution_summary: Option<String>,
    pub assigned_to: Option<Uuid>,
}

#[derive(InputObject)]
pub struct BreachIncidentFilter {
    pub status: Option<BreachStatus>,
    pub risk_level: Option<BreachRiskLevel>,
    pub search: Option<String>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

// ── Breach timeline ──────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct BreachTimelineRow {
    pub id: Uuid,
    pub incident_id: Uuid,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub action: String,
    pub details: Option<String>,
    pub old_status: Option<BreachStatus>,
    pub new_status: Option<BreachStatus>,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct BreachTimelineEntry {
    pub id: Uuid,
    pub user_name: Option<String>,
    pub action: String,
    pub details: Option<String>,
    pub old_status: Option<BreachStatus>,
    pub new_status: Option<BreachStatus>,
    pub created_at: DateTime<Utc>,
}

impl From<BreachTimelineRow> for BreachTimelineEntry {
    fn from(r: BreachTimelineRow) -> Self {
        BreachTimelineEntry {
            id: r.id,
            user_name: r.user_name,
            action: r.action,
            details: r.details,
            old_status: r.old_status,
            new_status: r.new_status,
            created_at: r.created_at,
        }
    }
}

#[derive(InputObject)]
pub struct AddBreachTimelineInput {
    pub incident_id: Uuid,
    pub action: String,
    pub details: Option<String>,
}

/// Input for sending breach notification emails to affected data subjects.
/// Only allowed when subject_notification_required = true and the incident
/// has been reviewed by a DPO/admin.
#[derive(InputObject)]
pub struct SendBreachNotificationInput {
    /// The breach incident ID.
    pub incident_id: Uuid,
    /// Brief summary of the incident for the notification email.
    pub incident_summary: String,
    /// Likely consequences or risks to the data subjects.
    pub likely_consequences: String,
    /// Containment and remediation steps taken.
    pub containment_steps: String,
    /// Recommended actions for the affected individuals.
    pub recommended_actions: String,
    /// DPO or clinic contact information to include in the notification.
    pub dpo_contact: String,
    /// List of patient emails to notify. If empty, notifies all patients
    /// with email addresses on file.
    pub recipient_emails: Option<Vec<String>>,
}

// ══════════════════════════════════════════════════════════════════════════════
// COMPLIANCE DASHBOARD (Priority 6)
// ══════════════════════════════════════════════════════════════════════════════

#[derive(SimpleObject, Debug)]
pub struct RetentionJobResult {
    pub job_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub dry_run: bool,
    pub records_scanned: i32,
    pub records_anonymized: i32,
    pub records_archived: i32,
    pub records_restricted: i32,
    pub records_skipped: i32,
    pub errors: i32,
    pub error_details: Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct ComplianceDashboard {
    pub pending_requests: i64,
    pub requests_nearing_sla: i64,
    pub withdrawn_consents: i64,
    pub privacy_acknowledgements_total: i64,
    /// Patients who have not acknowledged the current active privacy notice version.
    pub patients_pending_reacknowledgement: i64,
    pub active_breach_incidents: i64,
    pub breaches_nearing_npc_deadline: i64,
    pub exports_last_30_days: i64,
    pub high_risk_audit_events: i64,
}

// ══════════════════════════════════════════════════════════════════════════════
// DATA SHARING AGREEMENTS (§20(d))
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dsa_status", rename_all = "snake_case")]
pub enum DsaStatus {
    Draft,
    Active,
    Expired,
    Terminated,
}

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct DataSharingAgreementRow {
    pub id: Uuid,
    pub party_name: String,
    pub party_type: String,
    pub purpose_ids: Vec<Uuid>,
    pub data_categories: Vec<String>,
    pub lawful_basis: LawfulBasis,
    pub status: DsaStatus,
    pub signed_date: Option<NaiveDate>,
    pub effective_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub document_reference: Option<String>,
    pub notes: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct DataSharingAgreement {
    pub id: Uuid,
    pub party_name: String,
    pub party_type: String,
    pub purpose_ids: Vec<Uuid>,
    pub purpose_names: Option<Vec<String>>,
    pub data_categories: Vec<String>,
    pub lawful_basis: LawfulBasis,
    pub status: DsaStatus,
    pub signed_date: Option<NaiveDate>,
    pub effective_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub document_reference: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<DataSharingAgreementRow> for DataSharingAgreement {
    fn from(r: DataSharingAgreementRow) -> Self {
        DataSharingAgreement {
            id: r.id,
            party_name: r.party_name,
            party_type: r.party_type,
            purpose_ids: r.purpose_ids,
            purpose_names: None,
            data_categories: r.data_categories,
            lawful_basis: r.lawful_basis,
            status: r.status,
            signed_date: r.signed_date,
            effective_date: r.effective_date,
            expiry_date: r.expiry_date,
            document_reference: r.document_reference,
            notes: r.notes,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct DataSharingAgreementPage {
    pub items: Vec<DataSharingAgreement>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(InputObject)]
pub struct CreateDataSharingAgreementInput {
    pub party_name: String,
    pub party_type: Option<String>,
    pub purpose_ids: Option<Vec<Uuid>>,
    pub data_categories: Vec<String>,
    pub lawful_basis: LawfulBasis,
    pub status: Option<DsaStatus>,
    pub signed_date: Option<NaiveDate>,
    pub effective_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub document_reference: Option<String>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateDataSharingAgreementInput {
    pub party_name: Option<String>,
    pub party_type: Option<String>,
    pub purpose_ids: Option<Vec<Uuid>>,
    pub data_categories: Option<Vec<String>>,
    pub lawful_basis: Option<LawfulBasis>,
    pub status: Option<DsaStatus>,
    pub signed_date: Option<NaiveDate>,
    pub effective_date: Option<NaiveDate>,
    pub expiry_date: Option<NaiveDate>,
    pub document_reference: Option<String>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct DataSharingAgreementFilter {
    pub status: Option<DsaStatus>,
    pub search: Option<String>,
    pub page: Option<i32>,
    pub page_size: Option<i32>,
}

// ══════════════════════════════════════════════════════════════════════════════
// RECORDS OF PROCESSING ACTIVITIES (ROPA) — NPC Circular 17-01
// ══════════════════════════════════════════════════════════════════════════════

/// A single entry in the Records of Processing Activities report.
#[derive(SimpleObject, Debug)]
pub struct RopaEntry {
    /// Processing purpose code
    pub purpose_code: String,
    /// Processing purpose name
    pub purpose_name: String,
    /// Description of processing
    pub description: String,
    /// Categories of personal data processed
    pub data_categories: Vec<String>,
    /// Lawful basis for processing
    pub lawful_basis: LawfulBasis,
    /// Whether consent is required
    pub consent_required: bool,
    /// Retention period in days (null = indefinite)
    pub retention_days: Option<i32>,
    /// Third parties data is shared with
    pub sharing_recipients: Vec<String>,
    /// Number of active data sharing agreements for this purpose
    pub active_agreements_count: i32,
    /// Total data subjects (patients) with active consent for this purpose
    pub data_subjects_count: i64,
}

/// The full ROPA report.
#[derive(SimpleObject, Debug)]
pub struct RopaReport {
    /// Clinic name (data controller)
    pub controller_name: String,
    /// DPO name
    pub dpo_name: Option<String>,
    /// DPO email
    pub dpo_email: Option<String>,
    /// NPC registration number
    pub npc_registration_number: Option<String>,
    /// Report generation timestamp
    pub generated_at: DateTime<Utc>,
    /// Processing activities
    pub entries: Vec<RopaEntry>,
    /// Total active processing purposes
    pub total_purposes: i32,
    /// Total active data sharing agreements
    pub total_agreements: i32,
    /// Total active patients (data subjects)
    pub total_data_subjects: i64,
}

// ══════════════════════════════════════════════════════════════════════════════
// STAFF PRIVACY NOTICE
// ══════════════════════════════════════════════════════════════════════════════

#[derive(Debug, FromRow)]
#[allow(dead_code)]
pub struct StaffPrivacyAcknowledgementRow {
    pub id: Uuid,
    pub privacy_notice_id: Uuid,
    pub user_id: Uuid,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub acknowledged_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct StaffPrivacyAcknowledgement {
    pub id: Uuid,
    pub privacy_notice_id: Uuid,
    pub privacy_notice_version: Option<String>,
    pub user_id: Uuid,
    pub ip_address: Option<String>,
    pub acknowledged_at: DateTime<Utc>,
}

#[derive(InputObject)]
pub struct AcknowledgeStaffPrivacyNoticeInput {
    pub privacy_notice_id: Uuid,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}
