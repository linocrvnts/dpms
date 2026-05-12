use std::sync::Arc;

use async_graphql::{EmptySubscription, MergedObject, Schema};
use sqlx::PgPool;

use crate::config::Config;
use crate::domains::mailer::EmailTransport;
use crate::domains::{
    appointments::{AppointmentMutation, AppointmentQuery},
    attendance::{AttendanceMutation, AttendanceQuery},
    audit::AuditQuery,
    auth::{AuthMutation, AuthQuery},
    billing::{BillingMutation, BillingQuery},
    branches::{BranchMutation, BranchQuery},
    cash_register::{CashRegisterMutation, CashRegisterQuery},
    commissions::{CommissionMutation, CommissionQuery},
    clinic::{ClinicHoursMutation, ClinicHoursQuery, ClinicMutation, ClinicQuery},
    inventory::{InventoryMutation, InventoryQuery, StockTransferMutation, StockTransferQuery},
    consent::{ConsentMutation, ConsentQuery},
    dashboard::DashboardQuery,
    dental_chart::{DentalChartMutation, DentalChartQuery},
    dental_history::{DentalHistoryMutation, DentalHistoryQuery},
    medical_history::{MedicalHistoryMutation, MedicalHistoryQuery},
    notifications::{NotificationMutation, NotificationQuery},
    patient_duplicates::{PatientDuplicateMutation, PatientDuplicateQuery},
    patient_notes::{PatientNoteMutation, PatientNoteQuery},
    patients::{PatientMutation, PatientQuery},
    payroll::PayrollQuery,
    privacy::{PrivacyBreachMutation, PrivacyConsentMutation, PrivacyDsaMutation, PrivacyDsrMutation, PrivacyMutation, PrivacyQuery},
    staff::{StaffMutation, StaffQuery},
    treatment_plans::{TreatmentPlanMutation, TreatmentPlanQuery},
    treatments::{TreatmentMutation, TreatmentQuery},
    treatment_records::{TreatmentRecordMutation, TreatmentRecordQuery},
    uploads::{UploadMutation, UploadQuery},
};

// ── Merged root query ────────────────────────────────────────────────────────

#[derive(MergedObject, Default)]
pub struct QueryRoot(
    AuthQuery,
    PatientQuery,
    MedicalHistoryQuery,
    DentalHistoryQuery,
    DentalChartQuery,
    ConsentQuery,
    AppointmentQuery,
    DashboardQuery,
    StaffQuery,
    TreatmentQuery,
    TreatmentRecordQuery,
    TreatmentPlanQuery,
    BillingQuery,
    InventoryQuery,
    ClinicQuery,
    ClinicHoursQuery,
    BranchQuery,
    NotificationQuery,
    StockTransferQuery,
    AuditQuery,
    CashRegisterQuery,
    CommissionQuery,
    AttendanceQuery,
    PayrollQuery,
    UploadQuery,
    PatientNoteQuery,
    PatientDuplicateQuery,
    PrivacyQuery,
);

// ── Merged root mutation ─────────────────────────────────────────────────────

#[derive(MergedObject, Default)]
pub struct MutationRoot(
    AuthMutation,
    PatientMutation,
    MedicalHistoryMutation,
    DentalHistoryMutation,
    DentalChartMutation,
    ConsentMutation,
    AppointmentMutation,
    StaffMutation,
    TreatmentMutation,
    TreatmentRecordMutation,
    TreatmentPlanMutation,
    BillingMutation,
    InventoryMutation,
    ClinicMutation,
    ClinicHoursMutation,
    BranchMutation,
    NotificationMutation,
    StockTransferMutation,
    CashRegisterMutation,
    CommissionMutation,
    AttendanceMutation,
    UploadMutation,
    PatientNoteMutation,
    PatientDuplicateMutation,
    PrivacyMutation,
    PrivacyConsentMutation,
    PrivacyDsrMutation,
    PrivacyDsaMutation,
    PrivacyBreachMutation,
);

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

// ── Public resolvers ─────────────────────────────────────────────────────────
//
// The following resolvers are PUBLIC — no authentication required:
//   - login          (AuthMutation)
//   - acceptInvite   (AuthMutation)
//   - forgotPassword (AuthMutation)
//   - resetPassword  (AuthMutation)
//
// ALL other resolvers are PROTECTED and must use `require_auth_checked(pool)`.
// The synchronous `require_auth()` variant SHALL NOT be used for any resolver.
//
// When adding a new resolver, default to protected. Only add to this list
// with explicit justification and spec approval.
// ─────────────────────────────────────────────────────────────────────────────

/// Public resolver names — no authentication required.
/// Maintained for review-time auditing. Any resolver not in this list
/// must call `require_auth_checked(pool)` or a role-checked variant.
#[allow(dead_code)]
pub const PUBLIC_RESOLVERS: &[&str] = &[
    "login",
    "acceptInvite",
    "forgotPassword",
    "resetPassword",
    "publicPrivacyNotice",
    "publicProcessingPurposes",
];

/// Build the GraphQL schema, injecting the DB pool, config, optional S3
/// client, and optional email transport as shared data. All are Arc-backed
/// or Clone-cheap so the `.data()` calls store cheap references.
pub fn build(
    config: &Arc<Config>,
    pool: PgPool,
    s3_client: Option<aws_sdk_s3::Client>,
    email_transport: Option<Arc<dyn EmailTransport>>,
) -> AppSchema {
    let mut builder = Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .data(pool)
    .data(Arc::clone(config))
    // Prevent deeply nested queries from causing exponential DB load.
    // Depth 10 is generous for a dental clinic UI; adjust if needed.
    .limit_depth(10)
    // Limit total field count per query to prevent resource exhaustion.
    // Set higher to accommodate consent signature queries with base64 data.
    .limit_complexity(500);

    // Add S3 client to context when configured.
    // Resolvers access it via ctx.data_opt::<aws_sdk_s3::Client>().
    if let Some(client) = s3_client {
        builder = builder.data(client);
    }

    // Add email transport to context when configured.
    // Resolvers access it via ctx.data_opt::<Arc<dyn EmailTransport>>().
    if let Some(transport) = email_transport {
        builder = builder.data(transport);
    }

    // Disable introspection in production to avoid leaking the full schema
    // to unauthenticated clients. Set DISABLE_INTROSPECTION=true in prod.
    if config.server.disable_introspection {
        builder = builder.disable_introspection();
    }

    builder.finish()
}
