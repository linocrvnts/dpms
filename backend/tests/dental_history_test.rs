#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, seed_patient,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;

// ── upsertDentalHistory tests ─────────────────────────────────────────────────

#[sqlx::test]
async fn test_upsert_dental_history_creates_new(pool: PgPool) {
    // Arrange
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "previousDentist": "Dr. Cruz",
            "lastVisit": "2024-06-15",
            "consultationReason": "Toothache",
            "toothpasteBrand": "Colgate",
            "brushingFrequency": "Twice daily",
            "receivedFluorides": true,
            "firstDentalVisit": false,
            "hadBadExperience": false,
            "dentalVisitFrequency": "REGULAR",
            "snackingFrequency": "MEAL_TIME",
            "habits": ["nail_biting", "teeth_grinding"],
            "remarks": "Patient is anxious"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
            upsertDentalHistory(patientId: $patientId, input: $input) {
                patientId previousDentist lastVisit consultationReason
                toothpasteBrand brushingFrequency receivedFluorides
                firstDentalVisit hadBadExperience
                dentalVisitFrequency snackingFrequency
                habits remarks
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertDentalHistory"];
    assert_eq!(h["previousDentist"], "Dr. Cruz");
    assert_eq!(h["lastVisit"], "2024-06-15");
    assert_eq!(h["consultationReason"], "Toothache");
    assert_eq!(h["toothpasteBrand"], "Colgate");
    assert_eq!(h["receivedFluorides"], true);
    assert_eq!(h["firstDentalVisit"], false);
    assert_eq!(h["dentalVisitFrequency"], "REGULAR");
    assert_eq!(h["snackingFrequency"], "MEAL_TIME");
    let habits = h["habits"].as_array().unwrap();
    assert_eq!(habits.len(), 2);
    assert!(habits.iter().any(|v| v == "nail_biting"));
    assert!(habits.iter().any(|v| v == "teeth_grinding"));
    assert_eq!(h["remarks"], "Patient is anxious");

    // Assert — DB: row persisted
    let db_row = sqlx::query!(
        "SELECT previous_dentist, consultation_reason, habits FROM patient_dental_history WHERE patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_row.previous_dentist.as_deref(), Some("Dr. Cruz"));
    assert_eq!(db_row.consultation_reason.as_deref(), Some("Toothache"));
    // habits stored as JSONB array
    let db_habits = db_row.habits.as_array().unwrap();
    assert_eq!(db_habits.len(), 2);
}

#[sqlx::test]
async fn test_upsert_dental_history_preserves_existing_fields(pool: PgPool) {
    // Arrange — create with full data, then update only one field
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let upsert_q = r#"mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
        upsertDentalHistory(patientId: $patientId, input: $input) {
            previousDentist consultationReason brushingFrequency remarks
        }
    }"#;

    // First: create with multiple fields
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "previousDentist": "Dr. Cruz",
            "consultationReason": "Checkup",
            "brushingFrequency": "Once daily"
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, upsert_q, vars).await;
    assert!(resp.errors.is_empty());

    // Act — update only remarks (other fields null = COALESCE keeps existing)
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "remarks": "Needs follow-up" }
    }));
    let resp = execute_with_vars(&schema, &ctx, upsert_q, vars).await;

    // Assert — previous fields preserved, remarks updated
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertDentalHistory"];
    assert_eq!(h["previousDentist"], "Dr. Cruz");       // preserved
    assert_eq!(h["consultationReason"], "Checkup");      // preserved
    assert_eq!(h["brushingFrequency"], "Once daily");    // preserved
    assert_eq!(h["remarks"], "Needs follow-up");         // updated

    // Assert — DB: only 1 row
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_dental_history WHERE patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1, "Upsert should not create duplicate rows");
}

#[sqlx::test]
async fn test_upsert_dental_history_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "previousDentist": "Dr. X" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
            upsertDentalHistory(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

#[sqlx::test]
async fn test_upsert_dental_history_writes_audit_log(pool: PgPool) {
    // Arrange
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "previousDentist": "Dr. Cruz" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
            upsertDentalHistory(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    // Assert — audit
    assert_audit_logged(&pool, "dental_history", "updated").await;
}

// ── patientDentalHistory query tests ──────────────────────────────────────────

#[sqlx::test]
async fn test_query_dental_history_returns_data(pool: PgPool) {
    // Arrange — create history, then query it
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Seed via mutation
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "previousDentist": "Dr. Cruz",
            "dentalVisitFrequency": "IRREGULAR",
            "habits": ["thumb_sucking"]
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
            upsertDentalHistory(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    // Act
    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalHistory($patientId: UUID!) {
            patientDentalHistory(patientId: $patientId) {
                previousDentist dentalVisitFrequency habits
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["patientDentalHistory"];
    assert!(!h.is_null());
    assert_eq!(h["previousDentist"], "Dr. Cruz");
    assert_eq!(h["dentalVisitFrequency"], "IRREGULAR");
    assert_eq!(h["habits"].as_array().unwrap()[0], "thumb_sucking");
}

#[sqlx::test]
async fn test_query_dental_history_returns_null_when_none(pool: PgPool) {
    // Arrange — patient with no dental history
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Act
    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalHistory($patientId: UUID!) {
            patientDentalHistory(patientId: $patientId) { previousDentist }
        }"#,
        vars,
    ).await;

    // Assert — null, not an error
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert!(data["patientDentalHistory"].is_null());
}

#[sqlx::test]
async fn test_query_dental_history_logs_phi_access(pool: PgPool) {
    // Arrange
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Act
    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalHistory($patientId: UUID!) {
            patientDentalHistory(patientId: $patientId) { previousDentist }
        }"#,
        vars,
    ).await;

    // Assert — HIPAA: PHI read access logged
    assert_audit_logged(&pool, "dental_history", "accessed").await;
}

#[sqlx::test]
async fn test_query_dental_history_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalHistory($patientId: UUID!) {
            patientDentalHistory(patientId: $patientId) { previousDentist }
        }"#,
        vars,
    ).await;

    // Uses require_auth_checked — error message check
    assert_unauthorized(&resp);
}
