#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, seed_user_named, seed_patient, seed_treatment,
    seed_complete_medical_history,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── createTreatmentRecord tests ───────────────────────────────────────────────

#[sqlx::test]
async fn test_create_treatment_record_with_lines_and_dentists(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Seed complete medical history so the guard passes
    seed_complete_medical_history(&pool, patient_id).await;

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "procedureNotes": "Routine cleaning, no issues found.",
            "nextAppointmentDate": "2025-07-15",
            "dentists": [
                { "userId": dentist_id.to_string(), "dentistName": "Doc Smith", "role": "primary" }
            ],
            "lines": [
                {
                    "toothNumbers": "[\"11\",\"12\"]",
                    "treatmentId": treatment_id.to_string(),
                    "procedureName": "Cleaning",
                    "amountChargedCents": 12000
                }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) {
                id patientId date procedureNotes nextAppointmentDate
                patientName totalChargedCents
                dentists { dentistName role }
                lines { toothNumbers procedureName amountChargedCents }
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let r = &data["createTreatmentRecord"];
    assert_eq!(r["date"], "2025-01-15");
    assert_eq!(r["procedureNotes"], "Routine cleaning, no issues found.");
    assert_eq!(r["patientName"], "Jane Doe");
    assert_eq!(r["totalChargedCents"], 12000);
    assert_eq!(r["dentists"].as_array().unwrap().len(), 1);
    assert_eq!(r["dentists"][0]["dentistName"], "Doc Smith");
    assert_eq!(r["lines"].as_array().unwrap().len(), 1);

    // Assert — DB
    let record_id = Uuid::parse_str(r["id"].as_str().unwrap()).unwrap();
    let line_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_record_lines WHERE record_id = $1", record_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(line_count, 1);

    let dentist_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_record_dentists WHERE record_id = $1", record_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(dentist_count, 1);

    // Assert — audit
    assert_audit_logged(&pool, "treatment_record", "created").await;
}

#[sqlx::test]
async fn test_create_treatment_record_multiple_lines_sums_total(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let t1 = seed_treatment(&pool, "Cleaning", 12000).await;
    let t2 = seed_treatment(&pool, "Filling", 8000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;

    // Act — 2 procedure lines
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Cruz", "role": "primary" }],
            "lines": [
                { "treatmentId": t1.to_string(), "procedureName": "Cleaning", "amountChargedCents": 12000 },
                { "treatmentId": t2.to_string(), "procedureName": "Filling", "amountChargedCents": 8000 }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { totalChargedCents lines { amountChargedCents } }
        }"#,
        vars,
    ).await;

    // Assert — total = 12000 + 8000 = 20000
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["createTreatmentRecord"]["totalChargedCents"], 20000);
    assert_eq!(data["createTreatmentRecord"]["lines"].as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn test_create_treatment_record_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. X" }],
            "lines": [{ "procedureName": "Test", "amountChargedCents": 1000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── updateTreatmentRecord tests ───────────────────────────────────────────────

#[sqlx::test]
async fn test_update_treatment_record_coalesce_notes(pool: PgPool) {
    // Arrange — create record, then update only notes
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "procedureNotes": "Initial notes",
            "dentists": [{ "dentistName": "Dr. Cruz" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 12000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;
    let record_id = resp.data.into_json().unwrap()["createTreatmentRecord"]["id"]
        .as_str().unwrap().to_string();

    // Act — update only notes
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": { "procedureNotes": "Updated: patient reported sensitivity" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) {
                date procedureNotes totalChargedCents
                dentists { dentistName }
                lines { procedureName amountChargedCents }
            }
        }"#,
        vars,
    ).await;

    // Assert — notes updated, everything else preserved
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let r = &data["updateTreatmentRecord"];
    assert_eq!(r["date"], "2025-01-15");
    assert_eq!(r["procedureNotes"], "Updated: patient reported sensitivity");
    assert_eq!(r["totalChargedCents"], 12000);
    assert_eq!(r["dentists"].as_array().unwrap().len(), 1);

    // Assert — DB
    let db_notes: Option<String> = sqlx::query_scalar!(
        "SELECT procedure_notes FROM treatment_records WHERE id = $1",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_notes.as_deref(), Some("Updated: patient reported sensitivity"));
}

#[sqlx::test]
async fn test_update_treatment_record_replaces_lines(pool: PgPool) {
    // Arrange — create with 1 line, update with 2 (replace, not append)
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Cruz" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 12000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;
    let record_id = resp.data.into_json().unwrap()["createTreatmentRecord"]["id"]
        .as_str().unwrap().to_string();

    // Act — replace lines
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": {
            "lines": [
                { "procedureName": "Filling", "amountChargedCents": 8000 },
                { "procedureName": "Sealant", "amountChargedCents": 3000 }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) {
                totalChargedCents lines { procedureName }
            }
        }"#,
        vars,
    ).await;

    // Assert — old line gone, 2 new lines, total = 11000
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatmentRecord"]["totalChargedCents"], 11000);
    assert_eq!(data["updateTreatmentRecord"]["lines"].as_array().unwrap().len(), 2);

    // Assert — DB: exactly 2 lines
    let db_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_record_lines WHERE record_id = $1",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_count, 2, "Lines should be replaced, not appended");
}

#[sqlx::test]
async fn test_update_nonexistent_record_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "procedureNotes": "Ghost" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

#[sqlx::test]
async fn test_update_lines_with_amounts_requires_admin(pool: PgPool) {
    // Arrange — staff creates a record, then tries to update line amounts
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let admin_ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;

    // Create as admin
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Cruz" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 12000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &admin_ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;
    let record_id = resp.data.into_json().unwrap()["createTreatmentRecord"]["id"]
        .as_str().unwrap().to_string();

    // Act — staff tries to update lines with non-zero amounts
    let staff_ctx = auth_context(staff_id, "Staff", "staff");
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": {
            "lines": [{ "procedureName": "Hacked", "amountChargedCents": 99999 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &staff_ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert — staff cannot change line amounts
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── deleteTreatmentRecord tests ───────────────────────────────────────────────

#[sqlx::test]
async fn test_delete_treatment_record_cascades(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Cruz" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 5000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;
    let record_id = resp.data.into_json().unwrap()["createTreatmentRecord"]["id"]
        .as_str().unwrap().to_string();

    // Act
    let vars = Variables::from_json(json!({ "id": record_id }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DeleteTreatmentRecord($id: UUID!) { deleteTreatmentRecord(id: $id) }"#,
        vars,
    ).await;

    // Assert — returns true
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    assert_eq!(resp.data.into_json().unwrap()["deleteTreatmentRecord"], true);

    // Assert — DB: record + lines + dentists all gone (CASCADE)
    let exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM treatment_records WHERE id = $1)",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(true);
    assert!(!exists);

    let line_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_record_lines WHERE record_id = $1",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(1);
    assert_eq!(line_count, 0);

    // Assert — audit
    assert_audit_logged(&pool, "treatment_record", "deleted").await;
}

#[sqlx::test]
async fn test_delete_treatment_record_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DeleteTreatmentRecord($id: UUID!) { deleteTreatmentRecord(id: $id) }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_delete_nonexistent_record_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DeleteTreatmentRecord($id: UUID!) { deleteTreatmentRecord(id: $id) }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_treatment_records_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(
        &schema, &ctx,
        r#"query { treatmentRecords { items { id } } }"#,
    ).await;

    assert_unauthorized(&resp);
}
