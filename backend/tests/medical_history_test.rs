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

// ── upsertMedicalHistory tests ────────────────────────────────────────────────

#[sqlx::test]
async fn test_upsert_medical_history_creates_new(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "physicianName": "Dr. Reyes",
            "physicianSpecialty": "General Medicine",
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "takingMedications": true,
            "medicationsList": "Metformin 500mg",
            "usesTobacco": false,
            "usesDrugsAlcohol": false,
            "allergicPenicillin": true,
            "allergicLatex": false,
            "bloodType": "O+",
            "bloodPressure": "120/80",
            "conditions": ["diabetes", "high_blood_pressure"],
            "conditionsOther": "Mild vertigo",
            "signatureData": "data:image/png;base64,test"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) {
                patientId physicianName physicianSpecialty
                inGoodHealth underMedicalTreatment
                takingMedications medicationsList usesTobacco
                allergicPenicillin allergicLatex
                bloodType bloodPressure
                conditions conditionsOther
                completionStatus missingFields
            }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertMedicalHistory"];
    assert_eq!(h["physicianName"], "Dr. Reyes");
    assert_eq!(h["inGoodHealth"], true);
    assert_eq!(h["takingMedications"], true);
    assert_eq!(h["completionStatus"], "complete");
    let missing = h["missingFields"].as_array().unwrap();
    assert!(missing.is_empty(), "Expected no missing fields for complete history");
}

#[sqlx::test]
async fn test_upsert_medical_history_preserves_existing_fields(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let upsert_q = r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
        upsertMedicalHistory(patientId: $patientId, input: $input) {
            physicianName allergicPenicillin bloodPressure bloodType completionStatus
        }
    }"#;

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "physicianName": "Dr. Reyes",
            "allergicPenicillin": true,
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "takingMedications": false,
            "usesTobacco": false,
            "usesDrugsAlcohol": false,
            "signatureData": "data:image/png;base64,test"
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, upsert_q, vars).await;
    assert!(resp.errors.is_empty());

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "bloodPressure": "130/85" }
    }));
    let resp = execute_with_vars(&schema, &ctx, upsert_q, vars).await;

    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertMedicalHistory"];
    assert_eq!(h["physicianName"], "Dr. Reyes");
    assert_eq!(h["allergicPenicillin"], true);
    assert_eq!(h["bloodPressure"], "130/85");
    assert_eq!(h["completionStatus"], "complete");
}

#[sqlx::test]
async fn test_upsert_medical_history_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "physicianName": "Dr. X" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_upsert_medical_history_writes_audit_log(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "takingMedications": false,
            "usesTobacco": false,
            "usesDrugsAlcohol": false,
            "signatureData": "data:image/png;base64,test"
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    assert_audit_logged(&pool, "medical_history", "updated").await;
}

// ── patientMedicalHistory query tests ─────────────────────────────────────────

#[sqlx::test]
async fn test_query_medical_history_returns_data(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "physicianName": "Dr. Reyes",
            "bloodType": "AB+",
            "allergicAspirin": true,
            "conditions": ["asthma", "anemia"],
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "takingMedications": false,
            "usesTobacco": false,
            "usesDrugsAlcohol": false,
            "signatureData": "data:image/png;base64,test"
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientMedicalHistory($patientId: UUID!) {
            patientMedicalHistory(patientId: $patientId) {
                physicianName bloodType allergicAspirin conditions completionStatus
            }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["patientMedicalHistory"];
    assert!(!h.is_null());
    assert_eq!(h["physicianName"], "Dr. Reyes");
    assert_eq!(h["bloodType"], "AB+");
    assert_eq!(h["allergicAspirin"], true);
    assert_eq!(h["completionStatus"], "complete");
}

#[sqlx::test]
async fn test_query_medical_history_returns_null_when_none(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientMedicalHistory($patientId: UUID!) {
            patientMedicalHistory(patientId: $patientId) { physicianName }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert!(data["patientMedicalHistory"].is_null());
}

#[sqlx::test]
async fn test_query_medical_history_logs_phi_access(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    execute_with_vars(
        &schema, &ctx,
        r#"query PatientMedicalHistory($patientId: UUID!) {
            patientMedicalHistory(patientId: $patientId) { physicianName }
        }"#,
        vars,
    ).await;

    assert_audit_logged(&pool, "medical_history", "accessed").await;
}

#[sqlx::test]
async fn test_query_medical_history_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientMedicalHistory($patientId: UUID!) {
            patientMedicalHistory(patientId: $patientId) { physicianName }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── Incomplete medical history (import/seeder) tests ──────────────────────────

#[sqlx::test]
async fn test_incomplete_import_saves_with_nulls_and_status_incomplete(pool: PgPool) {
    // Import with only 3 of 7 required questions → saved with NULLs, status = incomplete
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "takingMedications": true
            // hasSeriousIllness, hasBeenHospitalized, usesTobacco, usesDrugsAlcohol omitted
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) {
                patientId completionStatus missingFields
                inGoodHealth underMedicalTreatment hasSeriousIllness
                hasBeenHospitalized takingMedications usesTobacco usesDrugsAlcohol
            }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertMedicalHistory"];
    assert_eq!(h["completionStatus"], "incomplete");

    let missing = h["missingFields"].as_array().unwrap();
    assert_eq!(missing.len(), 4);
    assert!(missing.iter().any(|f| f == "has_serious_illness"));
    assert!(missing.iter().any(|f| f == "has_been_hospitalized"));
    assert!(missing.iter().any(|f| f == "uses_tobacco"));
    assert!(missing.iter().any(|f| f == "uses_drugs_alcohol"));

    // Verify NULLs are preserved in DB — not converted to false
    let db = sqlx::query!(
        r#"SELECT in_good_health, has_serious_illness, uses_tobacco, completion_status
           FROM patient_medical_history WHERE patient_id = $1"#,
        patient_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.in_good_health, Some(true));          // explicitly set
    assert_eq!(db.has_serious_illness, None);            // NULL preserved, NOT false
    assert_eq!(db.uses_tobacco, None);                   // NULL preserved, NOT false
    assert_eq!(db.completion_status, "incomplete");
}

#[sqlx::test]
async fn test_complete_import_gets_status_complete(pool: PgPool) {
    // All 7 required questions provided → status = complete
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "takingMedications": false,
            "usesTobacco": false,
            "usesDrugsAlcohol": false
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) {
                completionStatus missingFields
            }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertMedicalHistory"];
    assert_eq!(h["completionStatus"], "complete");
    assert!(h["missingFields"].as_array().unwrap().is_empty());
}

#[sqlx::test]
async fn test_completing_missing_fields_updates_status(pool: PgPool) {
    // Start incomplete, then fill in missing fields → status transitions to complete
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Step 1: partial import
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "takingMedications": false
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) { completionStatus }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["upsertMedicalHistory"]["completionStatus"], "incomplete");

    // Step 2: complete the missing fields
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "usesTobacco": false,
            "usesDrugsAlcohol": false
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) {
                completionStatus missingFields completedBy
            }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let h = &data["upsertMedicalHistory"];
    assert_eq!(h["completionStatus"], "complete");
    assert!(h["missingFields"].as_array().unwrap().is_empty());
    assert!(!h["completedBy"].is_null(), "completedBy should be set on transition to complete");
}

// ── Clinical action guard tests ───────────────────────────────────────────────

#[sqlx::test]
async fn test_treatment_record_blocked_when_medical_history_incomplete(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Create incomplete medical history (missing some required questions)
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "inGoodHealth": true,
            "underMedicalTreatment": false
            // 5 required questions missing
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) { completionStatus }
        }"#,
        vars,
    ).await;

    // Attempt to create treatment record → should be blocked
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Smith", "role": "primary", "userId": dentist_id.to_string() }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 100000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert!(!resp.errors.is_empty(), "Expected error for incomplete medical history");
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Medical history is incomplete"));
}

#[sqlx::test]
async fn test_treatment_record_allowed_when_medical_history_complete(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Create complete medical history
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": {
            "inGoodHealth": true,
            "underMedicalTreatment": false,
            "hasSeriousIllness": false,
            "hasBeenHospitalized": false,
            "takingMedications": false,
            "usesTobacco": false,
            "usesDrugsAlcohol": false,
            "signatureData": "data:image/png;base64,test"
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
            upsertMedicalHistory(patientId: $patientId, input: $input) { completionStatus }
        }"#,
        vars,
    ).await;

    // Create treatment record → should succeed
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Smith", "role": "primary", "userId": dentist_id.to_string() }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 100000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id patientId }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert!(!data["createTreatmentRecord"]["id"].is_null());
}

#[sqlx::test]
async fn test_treatment_record_blocked_when_no_medical_history(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // No medical history at all → should be blocked
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Smith", "role": "primary", "userId": dentist_id.to_string() }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 100000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert!(!resp.errors.is_empty(), "Expected error when no medical history exists");
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Medical history is incomplete"));
}
