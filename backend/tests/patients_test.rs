#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Create a patient via GraphQL and return the response JSON.
async fn create_patient_gql(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    first: &str,
    last: &str,
) -> serde_json::Value {
    let vars = Variables::from_json(json!({
        "input": { "firstName": first, "lastName": last, "dateOfBirth": "1990-01-01", "gender": "FEMALE" }
    }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation CreatePatient($input: CreatePatientInput!) {
            createPatient(input: $input) { id firstName lastName status }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "create_patient errors: {:?}", resp.errors);
    resp.data.into_json().unwrap()["createPatient"].clone()
}

// ── createPatient tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_create_patient_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "firstName": "Maria", "middleName": "Santos", "lastName": "Cruz",
            "suffix": "Jr.", "nickname": "Mia",
            "dateOfBirth": "1990-05-15", "gender": "FEMALE", "civilStatus": "MARRIED",
            "religion": "Catholic", "nationality": "Filipino",
            "address": "123 Rizal St, Manila", "phone": "+639001234567", "email": "maria@example.com",
            "emergencyContactName": "Juan Cruz", "emergencyContactRelationship": "Spouse",
            "emergencyContactPhone": "+639009876543",
            "occupation": "Teacher", "referredByName": "Dr. Reyes"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreatePatient($input: CreatePatientInput!) {
            createPatient(input: $input) {
                id firstName middleName lastName suffix dateOfBirth gender civilStatus
                phone emergencyContactName status
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let p = &data["createPatient"];
    assert_eq!(p["firstName"], "Maria");
    assert_eq!(p["lastName"], "Cruz");
    assert_eq!(p["gender"], "FEMALE");
    assert_eq!(p["civilStatus"], "MARRIED");
    assert_eq!(p["status"], "ACTIVE");

    // Assert — DB
    let patient_id = Uuid::parse_str(p["id"].as_str().unwrap()).unwrap();
    let db = sqlx::query!(
        "SELECT first_name, last_name, phone, status::text AS \"status!\" FROM patients WHERE id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.first_name, "Maria");
    assert_eq!(db.phone.as_deref(), Some("+639001234567"));
    assert_eq!(db.status, "active");

    // Assert — audit
    assert_audit_logged(&pool, "patient", "created").await;
}

#[sqlx::test]
async fn test_create_patient_minimal_fields(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(staff_id, "Staff", "staff");

    let p = create_patient_gql(&schema, &ctx, "John", "Doe").await;

    assert_eq!(p["firstName"], "John");
    assert_eq!(p["status"], "ACTIVE");

    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patients WHERE first_name = 'John' AND last_name = 'Doe'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_create_patient_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": { "firstName": "Anon", "lastName": "Patient" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreatePatient($input: CreatePatientInput!) {
            createPatient(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── updatePatient tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_patient_coalesce_semantics(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let p = create_patient_gql(&schema, &ctx, "Maria", "Cruz").await;
    let patient_id = p["id"].as_str().unwrap();

    // Act — update only phone
    let vars = Variables::from_json(json!({
        "id": patient_id, "input": { "phone": "+639999999999" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdatePatient($id: UUID!, $input: UpdatePatientInput!) {
            updatePatient(id: $id, input: $input) { firstName lastName phone status }
        }"#,
        vars,
    ).await;

    // Assert — name preserved, phone updated
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updatePatient"]["firstName"], "Maria");
    assert_eq!(data["updatePatient"]["phone"], "+639999999999");

    // Assert — DB
    let db_phone: Option<String> = sqlx::query_scalar!(
        "SELECT phone FROM patients WHERE id = $1", Uuid::parse_str(patient_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_phone.as_deref(), Some("+639999999999"));
}

#[sqlx::test]
async fn test_update_patient_change_status(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let p = create_patient_gql(&schema, &ctx, "Jane", "Doe").await;
    let patient_id = p["id"].as_str().unwrap();

    let vars = Variables::from_json(json!({
        "id": patient_id, "input": { "status": "INACTIVE" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdatePatient($id: UUID!, $input: UpdatePatientInput!) {
            updatePatient(id: $id, input: $input) { status }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    assert_eq!(resp.data.into_json().unwrap()["updatePatient"]["status"], "INACTIVE");

    let db_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patients WHERE id = $1"#,
        Uuid::parse_str(patient_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_status, "inactive");
}

#[sqlx::test]
async fn test_update_nonexistent_patient_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(), "input": { "phone": "+639000000000" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdatePatient($id: UUID!, $input: UpdatePatientInput!) {
            updatePatient(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

// ── archivePatient tests ──────────────────────────────────────────────────────

#[sqlx::test]
async fn test_archive_patient_sets_status(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let p = create_patient_gql(&schema, &ctx, "Archive", "Me").await;
    let patient_id = p["id"].as_str().unwrap();

    let vars = Variables::from_json(json!({ "id": patient_id }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation ArchivePatient($id: UUID!) { archivePatient(id: $id) }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    assert_eq!(resp.data.into_json().unwrap()["archivePatient"], true);

    let db_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patients WHERE id = $1"#,
        Uuid::parse_str(patient_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_status, "archived");

    assert_audit_logged(&pool, "patient", "deleted").await;
}

#[sqlx::test]
async fn test_archive_patient_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);

    let admin_ctx = auth_context(admin_id, "Admin", "admin");
    let p = create_patient_gql(&schema, &admin_ctx, "Protected", "Patient").await;

    let staff_ctx = auth_context(staff_id, "Staff", "staff");
    let vars = Variables::from_json(json!({ "id": p["id"].as_str().unwrap() }));
    let resp = execute_with_vars(
        &schema, &staff_ctx,
        r#"mutation ArchivePatient($id: UUID!) { archivePatient(id: $id) }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_archive_nonexistent_patient_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation ArchivePatient($id: UUID!) { archivePatient(id: $id) }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_patients_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { patients { items { id } } }"#).await;
    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_patient_query_logs_phi_access(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let p = create_patient_gql(&schema, &ctx, "PHI", "Test").await;

    let vars = Variables::from_json(json!({ "id": p["id"].as_str().unwrap() }));
    execute_with_vars(
        &schema, &ctx,
        r#"query Patient($id: UUID!) { patient(id: $id) { firstName } }"#,
        vars,
    ).await;

    assert_audit_logged(&pool, "patient", "accessed").await;
}

// ═══════════════════════════════════════════════════════════════════════════════
// Search filter tests
// ═══════════════════════════════════════════════════════════════════════════════

const PATIENTS_SEARCH_QUERY: &str = r#"
    query Patients($filter: PatientFilter) {
        patients(filter: $filter) {
            total page pageSize
            items { id firstName lastName }
        }
    }
"#;

#[sqlx::test]
async fn test_patients_search_by_partial_name(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    create_patient_gql(&schema, &ctx, "Juan", "Dela Cruz").await;
    create_patient_gql(&schema, &ctx, "Maria", "Santos").await;

    // Act — search for "juan"
    let vars = Variables::from_json(json!({ "filter": { "search": "juan" } }));
    let resp = execute_with_vars(&schema, &ctx, PATIENTS_SEARCH_QUERY, vars).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["patients"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["firstName"], "Juan");
}

#[sqlx::test]
async fn test_patients_search_is_case_insensitive(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    create_patient_gql(&schema, &ctx, "Juan", "Dela Cruz").await;

    // Act — search with mixed case
    let vars = Variables::from_json(json!({ "filter": { "search": "DELA CRUZ" } }));
    let resp = execute_with_vars(&schema, &ctx, PATIENTS_SEARCH_QUERY, vars).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["patients"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["lastName"], "Dela Cruz");
}

#[sqlx::test]
async fn test_patients_search_with_pagination(pool: PgPool) {
    // Arrange — create 3 patients with "Ana" in the name
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    create_patient_gql(&schema, &ctx, "Ana", "Garcia").await;
    create_patient_gql(&schema, &ctx, "Ana", "Lopez").await;
    create_patient_gql(&schema, &ctx, "Ana", "Reyes").await;

    // Act — search with pageSize 2
    let vars = Variables::from_json(json!({ "filter": { "search": "ana", "pageSize": 2 } }));
    let resp = execute_with_vars(&schema, &ctx, PATIENTS_SEARCH_QUERY, vars).await;

    // Assert — 2 items returned, total is 3
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["patients"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(data["patients"]["total"], 3);
}

#[sqlx::test]
async fn test_patients_search_empty_returns_all(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    create_patient_gql(&schema, &ctx, "Juan", "Dela Cruz").await;
    create_patient_gql(&schema, &ctx, "Maria", "Santos").await;

    // Act — no search filter
    let vars = Variables::from_json(json!({ "filter": {} }));
    let resp = execute_with_vars(&schema, &ctx, PATIENTS_SEARCH_QUERY, vars).await;

    // Assert — both returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["patients"]["total"], 2);
}

#[sqlx::test]
async fn test_patients_search_no_matches(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    create_patient_gql(&schema, &ctx, "Juan", "Dela Cruz").await;

    // Act — search for something that doesn't exist
    let vars = Variables::from_json(json!({ "filter": { "search": "zzzznotfound" } }));
    let resp = execute_with_vars(&schema, &ctx, PATIENTS_SEARCH_QUERY, vars).await;

    // Assert — empty
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["patients"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 0);
    assert_eq!(data["patients"]["total"], 0);
}
