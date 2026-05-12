#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, seed_patient, SEED_BRANCH_ID,
    seed_complete_medical_history,
};
use async_graphql::Variables;
use cervantiq_backend::context::AppContext;
use cervantiq_backend::schema::AppSchema;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── Shared fragments ──────────────────────────────────────────────────────────

const CREATE_MUTATION: &str = r#"
    mutation CreateAppointment($input: CreateAppointmentInput!) {
        createAppointment(input: $input) {
            id branchId patientId dentistId
            date startTime durationMinutes status notes
            patientName unverifiedName unverifiedPhone patientResolutionStatus
        }
    }
"#;

const UPDATE_MUTATION: &str = r#"
    mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
        updateAppointment(id: $id, input: $input) {
            id patientId patientName unverifiedName unverifiedPhone patientResolutionStatus
            status notes
        }
    }
"#;

const RESOLVE_MUTATION: &str = r#"
    mutation ResolveUnverifiedAppointment($id: UUID!, $input: ResolveUnverifiedInput!) {
        resolveUnverifiedAppointment(id: $id, input: $input) {
            id patientId patientName unverifiedName unverifiedPhone patientResolutionStatus
        }
    }
"#;

const APPOINTMENT_QUERY: &str = r#"
    query Appointment($id: UUID!) {
        appointment(id: $id) {
            id patientId patientName unverifiedName unverifiedPhone patientResolutionStatus
            status branchId
        }
    }
"#;

const APPOINTMENTS_LIST_QUERY: &str = r#"
    query Appointments($filter: AppointmentFilter) {
        appointments(filter: $filter) {
            total items {
                id patientId unverifiedName patientResolutionStatus patientName
            }
        }
    }
"#;

// ── Seed helper: create an unverified patient appointment ─────────────────────

async fn create_unverified(
    schema: &AppSchema,
    ctx: &AppContext,
    name: &str,
    phone: Option<&str>,
) -> Uuid {
    let mut input = json!({
        "branchId": SEED_BRANCH_ID,
        "unverifiedName": name,
        "date": "2025-06-02",
        "startTime": "10:00:00",
        "durationMinutes": 30
    });
    if let Some(p) = phone {
        input["unverifiedPhone"] = json!(p);
    }
    let vars = Variables::from_json(json!({ "input": input }));
    let resp = execute_with_vars(schema, ctx, CREATE_MUTATION, vars).await;
    assert!(resp.errors.is_empty(), "create_unverified failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    Uuid::parse_str(data["createAppointment"]["id"].as_str().unwrap()).unwrap()
}

/// Seed helper: create a standard (registered patient) appointment.
async fn create_standard(
    schema: &AppSchema,
    ctx: &AppContext,
    patient_id: Uuid,
) -> Uuid {
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "patientId": patient_id.to_string(),
            "date": "2025-06-02",
            "startTime": "11:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(schema, ctx, CREATE_MUTATION, vars).await;
    assert!(resp.errors.is_empty(), "create_standard failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    Uuid::parse_str(data["createAppointment"]["id"].as_str().unwrap()).unwrap()
}

// ═══════════════════════════════════════════════════════════════════════════════
// Task 22: createAppointment — unverified patient validation
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_create_unverified_appointment_success(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "unverifiedName": "Juan Dela Cruz",
            "unverifiedPhone": "+639171234567",
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["createAppointment"];
    assert!(appt["patientId"].is_null());
    assert_eq!(appt["unverifiedName"], "Juan Dela Cruz");
    assert_eq!(appt["unverifiedPhone"], "+639171234567");
    assert_eq!(appt["patientResolutionStatus"], "UNRESOLVED");
    assert_eq!(appt["patientName"], "Juan Dela Cruz"); // fallback
    assert_eq!(appt["status"], "PENDING");

    // Assert — DB
    let appt_id = Uuid::parse_str(appt["id"].as_str().unwrap()).unwrap();
    let db = sqlx::query!(
        "SELECT patient_id, unverified_name, unverified_phone, patient_resolution_status::text FROM appointments WHERE id = $1",
        appt_id
    ).fetch_one(&pool).await.unwrap();
    assert!(db.patient_id.is_none());
    assert_eq!(db.unverified_name.as_deref(), Some("Juan Dela Cruz"));
    assert_eq!(db.unverified_phone.as_deref(), Some("+639171234567"));
    assert_eq!(db.patient_resolution_status.as_deref(), Some("unresolved"));
}

#[sqlx::test]
async fn test_create_unverified_without_phone_succeeds(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "unverifiedName": "Maria Santos",
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["createAppointment"];
    assert!(appt["unverifiedPhone"].is_null());
    assert_eq!(appt["unverifiedName"], "Maria Santos");
    assert_eq!(appt["patientResolutionStatus"], "UNRESOLVED");
}

#[sqlx::test]
async fn test_create_rejects_both_patient_and_unverified(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act — provide both patientId and unverifiedName
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "patientId": patient_id.to_string(),
            "unverifiedName": "Duplicate",
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("not both"));
}

#[sqlx::test]
async fn test_create_rejects_neither_patient_nor_unverified(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act — provide neither patientId nor unverifiedName
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("either patientId or unverifiedName"));
}

#[sqlx::test]
async fn test_create_rejects_blank_unverified_name(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act — unverifiedName is whitespace only
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "unverifiedName": "   ",
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("blank"));
}

#[sqlx::test]
async fn test_create_standard_appointment_has_null_unverified_fields(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "patientId": patient_id.to_string(),
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert — unverified fields are null for standard appointments
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["createAppointment"];
    assert!(!appt["patientId"].is_null());
    assert!(appt["unverifiedName"].is_null());
    assert!(appt["unverifiedPhone"].is_null());
    assert!(appt["patientResolutionStatus"].is_null());
}

#[sqlx::test]
async fn test_create_unverified_rejects_anonymous(pool: PgPool) {
    // Arrange
    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "unverifiedName": "Anon",
            "date": "2025-06-02",
            "startTime": "10:00:00",
            "durationMinutes": 30
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_MUTATION, vars).await;

    // Assert
    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_create_unverified_writes_audit_log(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act
    let _ = create_unverified(&schema, &ctx, "Audit Unverified", None).await;

    // Assert
    assert_audit_logged(&pool, "appointment", "created").await;
}


// ═══════════════════════════════════════════════════════════════════════════════
// Task 23: updateAppointment — unverified patient guard
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_update_unverified_ignores_patient_id_change(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Unverified Guard", None).await;

    // Act — try to set patientId on an unverified patient appointment
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, UPDATE_MUTATION, vars).await;

    // Assert — succeeds but patient_id remains NULL
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["updateAppointment"];
    assert!(appt["patientId"].is_null(), "patient_id should remain NULL for unverified");
    assert_eq!(appt["unverifiedName"], "Unverified Guard");
    assert_eq!(appt["patientResolutionStatus"], "UNRESOLVED");

    // Assert — DB confirms patient_id is still NULL
    let db_pid: Option<Uuid> = sqlx::query_scalar!(
        "SELECT patient_id FROM appointments WHERE id = $1", appt_id
    ).fetch_one(&pool).await.unwrap();
    assert!(db_pid.is_none());
}

#[sqlx::test]
async fn test_update_unverified_allows_other_field_changes(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Notes Test", None).await;

    // Act — update notes on an unverified patient appointment
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "notes": "Updated notes" }
    }));
    let resp = execute_with_vars(&schema, &ctx, UPDATE_MUTATION, vars).await;

    // Assert — notes updated, unverified fields unchanged
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["updateAppointment"];
    assert_eq!(appt["notes"], "Updated notes");
    assert_eq!(appt["unverifiedName"], "Notes Test");
    assert_eq!(appt["patientResolutionStatus"], "UNRESOLVED");
}

#[sqlx::test]
async fn test_update_standard_allows_patient_id_change(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_a = seed_patient(&pool).await;
    let patient_b = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_standard(&schema, &ctx, patient_a).await;

    // Act — change patient on a standard appointment
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_b.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, UPDATE_MUTATION, vars).await;

    // Assert — patient_id changed
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["updateAppointment"];
    assert_eq!(appt["patientId"], patient_b.to_string());
}

// ═══════════════════════════════════════════════════════════════════════════════
// Task 24: resolveUnverifiedAppointment — resolution workflow
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_resolve_unverified_to_existing_patient(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Resolve Me", Some("+639170000000")).await;

    // Act
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["resolveUnverifiedAppointment"];
    assert_eq!(appt["patientId"], patient_id.to_string());
    assert_eq!(appt["patientResolutionStatus"], "LINKED");
    assert_eq!(appt["unverifiedName"], "Resolve Me"); // preserved
    assert_eq!(appt["unverifiedPhone"], "+639170000000"); // preserved
    assert_eq!(appt["patientName"], "Jane Doe"); // from patient join

    // Assert — DB
    let db = sqlx::query!(
        "SELECT patient_id, unverified_name, patient_resolution_status::text FROM appointments WHERE id = $1",
        appt_id
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.patient_id, Some(patient_id));
    assert_eq!(db.unverified_name.as_deref(), Some("Resolve Me"));
    assert_eq!(db.patient_resolution_status.as_deref(), Some("linked"));
}

#[sqlx::test]
async fn test_resolve_unverified_as_new_patient(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "New Patient", None).await;

    // Act — isNewPatient = true
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string(), "isNewPatient": true }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["resolveUnverifiedAppointment"];
    assert_eq!(appt["patientResolutionStatus"], "NEW_PATIENT");
    assert_eq!(appt["patientId"], patient_id.to_string());
}

#[sqlx::test]
async fn test_resolve_idempotent_same_patient(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Idempotent", None).await;

    // Resolve once
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars.clone()).await;
    assert!(resp.errors.is_empty());

    // Act — resolve again with same patient
    let resp2 = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert — idempotent success
    assert!(resp2.errors.is_empty(), "Second resolve should succeed: {:?}", resp2.errors);
    let data = resp2.data.into_json().unwrap();
    assert_eq!(data["resolveUnverifiedAppointment"]["patientId"], patient_id.to_string());
    assert_eq!(data["resolveUnverifiedAppointment"]["patientResolutionStatus"], "LINKED");
}

#[sqlx::test]
async fn test_resolve_rejects_different_patient(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_a = seed_patient(&pool).await;
    let patient_b = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Wrong Link", None).await;

    // Resolve to patient A
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_a.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;
    assert!(resp.errors.is_empty());

    // Act — try to resolve to patient B
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_b.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Already resolved to a different patient"));
}

#[sqlx::test]
async fn test_resolve_rejects_standard_appointment(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_standard(&schema, &ctx, patient_id).await;

    // Act — try to resolve a standard appointment
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Not an unverified patient appointment"));
}

#[sqlx::test]
async fn test_resolve_rejects_nonexistent_patient(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Ghost Patient", None).await;

    // Act — resolve to a patient that doesn't exist
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": Uuid::new_v4().to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
    assert!(resp.errors[0].message.contains("Patient not found"));
}

#[sqlx::test]
async fn test_resolve_rejects_nonexistent_appointment(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

#[sqlx::test]
async fn test_resolve_rejects_anonymous(pool: PgPool) {
    // Arrange
    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act
    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "patientId": Uuid::new_v4().to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert
    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_resolve_writes_audit_log(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Audit Resolve", None).await;

    // Act
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert — audit log has "updated" for the resolution
    assert_audit_logged(&pool, "appointment", "updated").await;
}

#[sqlx::test]
async fn test_resolve_preserves_unverified_fields_after_linking(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Preserved Name", Some("+639180001111")).await;

    // Act — resolve
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;

    // Assert — DB: unverified_name and unverified_phone are preserved
    let db = sqlx::query!(
        "SELECT unverified_name, unverified_phone FROM appointments WHERE id = $1",
        appt_id
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.unverified_name.as_deref(), Some("Preserved Name"));
    assert_eq!(db.unverified_phone.as_deref(), Some("+639180001111"));
}


// ═══════════════════════════════════════════════════════════════════════════════
// Task 25: Treatment record guard — unresolved unverified rejection
// ═══════════════════════════════════════════════════════════════════════════════

const CREATE_TR_MUTATION: &str = r#"
    mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
        createTreatmentRecord(input: $input) { id patientId }
    }
"#;

#[sqlx::test]
async fn test_treatment_record_rejects_unresolved_unverified(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Unresolved TR", None).await;

    seed_complete_medical_history(&pool, patient_id).await;

    // Act — try to create treatment record for unresolved unverified appointment
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "appointmentId": appt_id.to_string(),
            "date": "2025-06-02",
            "dentists": [{ "dentistName": "Dr. Test", "role": "primary" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 50000 }]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_TR_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("unresolved unverified"));
}

#[sqlx::test]
async fn test_treatment_record_allows_resolved_unverified(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Resolved TR", None).await;

    seed_complete_medical_history(&pool, patient_id).await;

    // Resolve the unverified patient first
    let vars = Variables::from_json(json!({
        "id": appt_id.to_string(),
        "input": { "patientId": patient_id.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, RESOLVE_MUTATION, vars).await;
    assert!(resp.errors.is_empty());

    // Act — create treatment record for resolved unverified appointment
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "appointmentId": appt_id.to_string(),
            "date": "2025-06-02",
            "dentists": [{ "dentistName": "Dr. Test", "role": "primary" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 50000 }]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_TR_MUTATION, vars).await;

    // Assert — success
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
}

#[sqlx::test]
async fn test_treatment_record_allows_standard_appointment(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_standard(&schema, &ctx, patient_id).await;

    seed_complete_medical_history(&pool, patient_id).await;

    // Act — create treatment record for standard appointment
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "appointmentId": appt_id.to_string(),
            "date": "2025-06-02",
            "dentists": [{ "dentistName": "Dr. Test", "role": "primary" }],
            "lines": [{ "procedureName": "Filling", "amountChargedCents": 80000 }]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_TR_MUTATION, vars).await;

    // Assert — success (unchanged behavior)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
}

#[sqlx::test]
async fn test_treatment_record_allows_no_appointment(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");

    seed_complete_medical_history(&pool, patient_id).await;

    // Act — create treatment record without appointmentId
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-06-02",
            "dentists": [{ "dentistName": "Dr. Test", "role": "primary" }],
            "lines": [{ "procedureName": "Checkup", "amountChargedCents": 30000 }]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, CREATE_TR_MUTATION, vars).await;

    // Assert — success (unchanged behavior)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
}

// ═══════════════════════════════════════════════════════════════════════════════
// Task 21: Query — unverified patient fields and filters
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_appointment_query_returns_unverified_fields(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let appt_id = create_unverified(&schema, &ctx, "Query Test", Some("+639990001111")).await;

    // Act
    let vars = Variables::from_json(json!({ "id": appt_id.to_string() }));
    let resp = execute_with_vars(&schema, &ctx, APPOINTMENT_QUERY, vars).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["appointment"];
    assert_eq!(appt["unverifiedName"], "Query Test");
    assert_eq!(appt["unverifiedPhone"], "+639990001111");
    assert_eq!(appt["patientResolutionStatus"], "UNRESOLVED");
    assert_eq!(appt["patientName"], "Query Test"); // fallback
}

#[sqlx::test]
async fn test_appointments_filter_by_resolution_status(pool: PgPool) {
    // Arrange — 1 unverified + 1 standard
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let _unverified_id = create_unverified(&schema, &ctx, "Filter Unverified", None).await;
    let _standard_id = create_standard(&schema, &ctx, patient_id).await;

    // Act — filter by UNRESOLVED
    let vars = Variables::from_json(json!({
        "filter": { "resolutionStatus": "UNRESOLVED" }
    }));
    let resp = execute_with_vars(&schema, &ctx, APPOINTMENTS_LIST_QUERY, vars).await;

    // Assert — only unverified returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["appointments"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["unverifiedName"], "Filter Unverified");
    assert_eq!(items[0]["patientResolutionStatus"], "UNRESOLVED");
}

#[sqlx::test]
async fn test_appointments_filter_unresolved_only(pool: PgPool) {
    // Arrange — 1 unverified + 1 standard
    let user_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Staff User", "staff");
    let _unverified_id = create_unverified(&schema, &ctx, "Unresolved Only", None).await;
    let _standard_id = create_standard(&schema, &ctx, patient_id).await;

    // Act — unresolvedOnly = true
    let vars = Variables::from_json(json!({
        "filter": { "unresolvedOnly": true }
    }));
    let resp = execute_with_vars(&schema, &ctx, APPOINTMENTS_LIST_QUERY, vars).await;

    // Assert — only unverified returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["appointments"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["patientResolutionStatus"], "UNRESOLVED");
}

#[sqlx::test]
async fn test_appointments_query_rejects_anonymous(pool: PgPool) {
    // Arrange
    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act
    let resp = execute(&schema, &ctx, r#"query { appointments { total } }"#).await;

    // Assert
    assert_unauthorized(&resp);
}
