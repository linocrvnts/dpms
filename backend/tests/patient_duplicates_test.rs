#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, error_code, test_schema,
    execute_with_vars, assert_audit_logged,
    seed_user,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── Helper: create a patient via GraphQL ──────────────────────────────────────

async fn create_patient_gql(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    first: &str,
    last: &str,
    dob: &str,
    phone: Option<&str>,
    email: Option<&str>,
) -> serde_json::Value {
    let mut input = json!({
        "firstName": first,
        "lastName": last,
        "dateOfBirth": dob,
        "gender": "FEMALE"
    });
    if let Some(p) = phone {
        input["phone"] = json!(p);
    }
    if let Some(e) = email {
        input["email"] = json!(e);
    }
    let vars = Variables::from_json(json!({ "input": input }));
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

// ═══════════════════════════════════════════════════════════════════════════════
// 1. Patient creation with no duplicate
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_create_patient_no_duplicate(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let p = create_patient_gql(&schema, &ctx, "Unique", "Person", "1990-01-01", None, None).await;

    assert_eq!(p["firstName"], "Unique");
    assert_eq!(p["status"], "ACTIVE");

    // No duplicate candidates should exist
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_duplicate_candidates WHERE source_patient_id = $1 OR matched_patient_id = $1",
        Uuid::parse_str(p["id"].as_str().unwrap()).unwrap(),
    )
    .fetch_one(&pool)
    .await
    .unwrap()
    .unwrap_or(0);
    assert_eq!(count, 0, "Expected no duplicate candidates for a unique patient");

    // Patient should not be flagged as suspected_duplicate
    let suspected: bool = sqlx::query_scalar!(
        "SELECT suspected_duplicate FROM patients WHERE id = $1",
        Uuid::parse_str(p["id"].as_str().unwrap()).unwrap(),
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!suspected, "Unique patient should not be suspected_duplicate");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 2. Patient creation with duplicate candidate
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_create_patient_with_duplicate_candidate(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Create first patient
    let p1 = create_patient_gql(&schema, &ctx, "Maria", "Cruz", "1990-05-15", None, None).await;
    let p1_id = Uuid::parse_str(p1["id"].as_str().unwrap()).unwrap();

    // Create second patient with same name and DOB — should create a duplicate candidate
    let p2 = create_patient_gql(&schema, &ctx, "Maria", "Cruz", "1990-05-15", None, None).await;
    let p2_id = Uuid::parse_str(p2["id"].as_str().unwrap()).unwrap();

    // Both patients should be created successfully (no blocking)
    assert_eq!(p1["status"], "ACTIVE");
    assert_eq!(p2["status"], "ACTIVE");

    // A duplicate candidate should exist
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_duplicate_candidates WHERE source_patient_id = $1 AND matched_patient_id = $2",
        p2_id, p1_id,
    )
    .fetch_one(&pool)
    .await
    .unwrap()
    .unwrap_or(0);
    assert_eq!(count, 1, "Expected one duplicate candidate linking p2 to p1");

    // Both patients should be flagged as suspected_duplicate
    let p1_suspected: bool = sqlx::query_scalar!(
        "SELECT suspected_duplicate FROM patients WHERE id = $1",
        p1_id,
    ).fetch_one(&pool).await.unwrap();
    assert!(p1_suspected, "First patient should be flagged as suspected_duplicate");

    let p2_suspected: bool = sqlx::query_scalar!(
        "SELECT suspected_duplicate FROM patients WHERE id = $1",
        p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert!(p2_suspected, "Second patient should be flagged as suspected_duplicate");

    // Candidate should have status 'pending'
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patient_duplicate_candidates
           WHERE source_patient_id = $1 AND matched_patient_id = $2"#,
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "pending");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 3. Confirmed not duplicate creates exclusion pair
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_mark_not_duplicate_creates_exclusion(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Create two patients with same name
    let p1 = create_patient_gql(&schema, &ctx, "Juan", "Santos", "1985-03-10", None, None).await;
    let p1_id = Uuid::parse_str(p1["id"].as_str().unwrap()).unwrap();
    let p2 = create_patient_gql(&schema, &ctx, "Juan", "Santos", "1985-03-10", None, None).await;
    let p2_id = Uuid::parse_str(p2["id"].as_str().unwrap()).unwrap();

    // Get the candidate ID
    let candidate_id: Uuid = sqlx::query_scalar!(
        "SELECT id FROM patient_duplicate_candidates WHERE source_patient_id = $1 AND matched_patient_id = $2",
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap();

    // Mark as not duplicate
    let vars = Variables::from_json(json!({
        "candidateId": candidate_id.to_string(),
        "reason": "Different people with same name"
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation MarkNotDuplicate($candidateId: UUID!, $reason: String) {
            markNotDuplicate(candidateId: $candidateId, reason: $reason)
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "markNotDuplicate errors: {:?}", resp.errors);

    // Candidate status should be 'not_duplicate'
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patient_duplicate_candidates WHERE id = $1"#,
        candidate_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "not_duplicate");

    // Exclusion pair should exist
    let (low, high) = if p1_id < p2_id { (p1_id, p2_id) } else { (p2_id, p1_id) };
    let exclusion_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_duplicate_exclusions WHERE patient_id_low = $1 AND patient_id_high = $2",
        low, high,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(exclusion_count, 1, "Exclusion pair should be created");

    // Both patients should remain active
    let p1_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patients WHERE id = $1"#, p1_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(p1_status, "active");

    let p2_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patients WHERE id = $1"#, p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(p2_status, "active");

    // suspected_duplicate should be cleared (no more pending candidates)
    let p1_suspected: bool = sqlx::query_scalar!(
        "SELECT suspected_duplicate FROM patients WHERE id = $1", p1_id,
    ).fetch_one(&pool).await.unwrap();
    assert!(!p1_suspected, "suspected_duplicate should be cleared after resolution");

    // Audit should be logged
    assert_audit_logged(&pool, "patient_duplicate_candidate", "updated").await;
}

// ═══════════════════════════════════════════════════════════════════════════════
// 4. Exclusion pair prevents future duplicate re-flagging
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_exclusion_prevents_reflagging(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Create first patient
    let p1 = create_patient_gql(&schema, &ctx, "Ana", "Reyes", "1992-07-20", None, None).await;
    let p1_id = Uuid::parse_str(p1["id"].as_str().unwrap()).unwrap();

    // Create second patient (duplicate)
    let p2 = create_patient_gql(&schema, &ctx, "Ana", "Reyes", "1992-07-20", None, None).await;
    let p2_id = Uuid::parse_str(p2["id"].as_str().unwrap()).unwrap();

    // Mark as not duplicate
    let candidate_id: Uuid = sqlx::query_scalar!(
        "SELECT id FROM patient_duplicate_candidates WHERE source_patient_id = $1 AND matched_patient_id = $2",
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap();

    let vars = Variables::from_json(json!({ "candidateId": candidate_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation MarkNotDuplicate($candidateId: UUID!) {
            markNotDuplicate(candidateId: $candidateId)
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Now create a THIRD patient with the same name — should create candidate with p1 and p2
    // but the exclusion between p1 and p2 should not be affected
    let p3 = create_patient_gql(&schema, &ctx, "Ana", "Reyes", "1992-07-20", None, None).await;
    let p3_id = Uuid::parse_str(p3["id"].as_str().unwrap()).unwrap();

    // p3 should have candidates with both p1 and p2 (since exclusions are pair-specific)
    let p3_candidates: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*) FROM patient_duplicate_candidates
           WHERE source_patient_id = $1 AND status = 'pending'::duplicate_candidate_status"#,
        p3_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(p3_candidates >= 1, "p3 should have at least one pending candidate");

    // But no NEW candidate should be created between p1 and p2 (they're excluded)
    let p1_p2_pending: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*) FROM patient_duplicate_candidates
           WHERE status = 'pending'::duplicate_candidate_status
             AND (
               (source_patient_id = $1 AND matched_patient_id = $2)
               OR (source_patient_id = $2 AND matched_patient_id = $1)
             )"#,
        p1_id, p2_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(p1_p2_pending, 0, "No new pending candidate should exist between excluded pair");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 5. Merge reassigns related records
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_merge_reassigns_related_records(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Create two patients
    let p1 = create_patient_gql(&schema, &ctx, "Target", "Patient", "1988-01-01", None, None).await;
    let p1_id = Uuid::parse_str(p1["id"].as_str().unwrap()).unwrap();
    let p2 = create_patient_gql(&schema, &ctx, "Target", "Patient", "1988-01-01", None, None).await;
    let p2_id = Uuid::parse_str(p2["id"].as_str().unwrap()).unwrap();

    // Create related records for the source patient (p2)
    // -- Appointment
    let branch_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
    sqlx::query!(
        "INSERT INTO appointments (id, branch_id, patient_id, date, start_time, status) VALUES ($1, $2, $3, '2025-06-01', '09:00', 'pending'::appointment_status)",
        Uuid::new_v4(), branch_id, p2_id,
    ).execute(&pool).await.unwrap();

    // -- Treatment record
    let tr_id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO treatment_records (id, patient_id, date) VALUES ($1, $2, '2025-06-01')",
        tr_id, p2_id,
    ).execute(&pool).await.unwrap();

    // -- Patient note
    sqlx::query!(
        "INSERT INTO patient_notes (id, patient_id, content, created_by) VALUES ($1, $2, 'Test note', $3)",
        Uuid::new_v4(), p2_id, admin_id,
    ).execute(&pool).await.unwrap();

    // Get the candidate ID
    let candidate_id: Uuid = sqlx::query_scalar!(
        "SELECT id FROM patient_duplicate_candidates WHERE source_patient_id = $1 AND matched_patient_id = $2",
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap();

    // Merge p2 into p1
    let vars = Variables::from_json(json!({
        "input": {
            "candidateId": candidate_id.to_string(),
            "targetPatientId": p1_id.to_string(),
            "sourcePatientId": p2_id.to_string(),
            "mergeReason": "Confirmed duplicate"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation MergePatients($input: MergePatientInput!) {
            mergePatients(input: $input)
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "mergePatients errors: {:?}", resp.errors);

    // Appointments should now belong to p1
    let appt_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM appointments WHERE patient_id = $1",
        p1_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(appt_count, 1, "Appointment should be reassigned to target patient");

    // Treatment records should now belong to p1
    let tr_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_records WHERE patient_id = $1",
        p1_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(tr_count, 1, "Treatment record should be reassigned to target patient");

    // Patient notes should now belong to p1
    let note_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_notes WHERE patient_id = $1",
        p1_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(note_count, 1, "Patient note should be reassigned to target patient");

    // Merge history should exist
    let merge_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_merge_history WHERE source_patient_id = $1 AND target_patient_id = $2",
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(merge_count, 1, "Merge history should be recorded");

    // Audit should be logged
    assert_audit_logged(&pool, "patient_merge", "updated").await;
}

// ═══════════════════════════════════════════════════════════════════════════════
// 6. Merged patient remains in patients table with record_status = merged
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_merged_patient_remains_with_merged_status(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let p1 = create_patient_gql(&schema, &ctx, "Keep", "Me", "1995-12-25", None, None).await;
    let p1_id = Uuid::parse_str(p1["id"].as_str().unwrap()).unwrap();
    let p2 = create_patient_gql(&schema, &ctx, "Keep", "Me", "1995-12-25", None, None).await;
    let p2_id = Uuid::parse_str(p2["id"].as_str().unwrap()).unwrap();

    let candidate_id: Uuid = sqlx::query_scalar!(
        "SELECT id FROM patient_duplicate_candidates WHERE source_patient_id = $1 AND matched_patient_id = $2",
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap();

    // Merge p2 into p1
    let vars = Variables::from_json(json!({
        "input": {
            "candidateId": candidate_id.to_string(),
            "targetPatientId": p1_id.to_string(),
            "sourcePatientId": p2_id.to_string(),
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation MergePatients($input: MergePatientInput!) {
            mergePatients(input: $input)
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "mergePatients errors: {:?}", resp.errors);

    // Source patient (p2) should still exist in the table
    let source_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1)",
        p2_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(source_exists, "Merged patient should still exist in the patients table");

    // Source patient should have status = 'merged' and record_status = 'merged'
    let source_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patients WHERE id = $1"#,
        p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(source_status, "merged");

    let record_status: String = sqlx::query_scalar!(
        r#"SELECT record_status AS "record_status!" FROM patients WHERE id = $1"#,
        p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(record_status, "merged");

    // Source patient should have merged_into_patient_id pointing to target
    let merged_into: Option<Uuid> = sqlx::query_scalar!(
        "SELECT merged_into_patient_id FROM patients WHERE id = $1",
        p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(merged_into, Some(p1_id));

    // merged_at and merged_by should be set
    let merged_at_set: bool = sqlx::query_scalar!(
        "SELECT merged_at IS NOT NULL FROM patients WHERE id = $1",
        p2_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(merged_at_set, "merged_at should be set");

    let merged_by: Option<Uuid> = sqlx::query_scalar!(
        "SELECT merged_by FROM patients WHERE id = $1",
        p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(merged_by, Some(admin_id));

    // Target patient (p1) should remain active
    let target_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patients WHERE id = $1"#,
        p1_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(target_status, "active");

    // Candidate should be marked as 'merged'
    let candidate_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM patient_duplicate_candidates WHERE id = $1"#,
        candidate_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(candidate_status, "merged");

    // Snapshot should be stored in merge history
    let snapshot: serde_json::Value = sqlx::query_scalar!(
        "SELECT snapshot_before_merge FROM patient_merge_history WHERE source_patient_id = $1",
        p2_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(snapshot["first_name"], "Keep");
    assert_eq!(snapshot["last_name"], "Me");
}

// ═══════════════════════════════════════════════════════════════════════════════
// 7. Duplicate detection does not block ingestion from the seeder
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_duplicate_detection_does_not_block_ingestion(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Simulate seeder: create multiple patients with the same name rapidly
    let mut patient_ids = Vec::new();
    for i in 0..5 {
        let p = create_patient_gql(
            &schema, &ctx,
            "Seeded", "Patient",
            &format!("1990-01-0{}", i + 1), // Different DOBs
            None, None,
        ).await;
        assert_eq!(p["status"], "ACTIVE", "Patient {} should be created successfully", i);
        patient_ids.push(Uuid::parse_str(p["id"].as_str().unwrap()).unwrap());
    }

    // All 5 patients should exist
    let total: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patients WHERE first_name = 'Seeded' AND last_name = 'Patient'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(total, 5, "All 5 seeded patients should exist");

    // Now create one with the SAME DOB as the first — should still succeed
    let dup = create_patient_gql(
        &schema, &ctx,
        "Seeded", "Patient", "1990-01-01",
        None, None,
    ).await;
    assert_eq!(dup["status"], "ACTIVE", "Duplicate should still be created (not blocked)");

    // Total should now be 6
    let total_after: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patients WHERE first_name = 'Seeded' AND last_name = 'Patient'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(total_after, 6, "All patients including duplicate should exist");

    // At least one duplicate candidate should exist
    let dup_id = Uuid::parse_str(dup["id"].as_str().unwrap()).unwrap();
    let candidate_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_duplicate_candidates WHERE source_patient_id = $1",
        dup_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(candidate_count >= 1, "Duplicate candidate should be created for the matching patient");
}

// ═══════════════════════════════════════════════════════════════════════════════
// Additional: Query tests
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_query_duplicate_candidates_paginated(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Create duplicates
    create_patient_gql(&schema, &ctx, "Test", "Dup", "1990-01-01", None, None).await;
    create_patient_gql(&schema, &ctx, "Test", "Dup", "1990-01-01", None, None).await;

    // Query candidates
    let vars = Variables::from_json(json!({
        "filter": { "status": "PENDING", "pageSize": 10 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DupCandidates($filter: DuplicateCandidateFilter) {
            patientDuplicateCandidates(filter: $filter) {
                total page pageSize
                items {
                    id
                    confidenceScore
                    matchReason
                    status
                    sourcePatient { id firstName lastName }
                    matchedPatient { id firstName lastName }
                }
            }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Query errors: {:?}", resp.errors);

    let data = resp.data.into_json().unwrap();
    let items = data["patientDuplicateCandidates"]["items"].as_array().unwrap();
    assert!(!items.is_empty(), "Should have at least one candidate");
    assert_eq!(items[0]["status"], "PENDING");
    assert!(items[0]["confidenceScore"].as_f64().unwrap() > 0.0);
}

#[sqlx::test]
async fn test_merge_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());

    let admin_ctx = auth_context(admin_id, "Admin", "admin");
    let p1 = create_patient_gql(&schema, &admin_ctx, "Role", "Test", "1990-01-01", None, None).await;
    let p2 = create_patient_gql(&schema, &admin_ctx, "Role", "Test", "1990-01-01", None, None).await;

    let p1_id = Uuid::parse_str(p1["id"].as_str().unwrap()).unwrap();
    let p2_id = Uuid::parse_str(p2["id"].as_str().unwrap()).unwrap();

    let candidate_id: Uuid = sqlx::query_scalar!(
        "SELECT id FROM patient_duplicate_candidates WHERE source_patient_id = $1 AND matched_patient_id = $2",
        p2_id, p1_id,
    ).fetch_one(&pool).await.unwrap();

    // Try to merge as staff — should fail
    let staff_ctx = auth_context(staff_id, "Staff", "staff");
    let vars = Variables::from_json(json!({
        "input": {
            "candidateId": candidate_id.to_string(),
            "targetPatientId": p1_id.to_string(),
            "sourcePatientId": p2_id.to_string(),
        }
    }));
    let resp = execute_with_vars(
        &schema, &staff_ctx,
        r#"mutation MergePatients($input: MergePatientInput!) {
            mergePatients(input: $input)
        }"#,
        vars,
    ).await;
    // require_role_checked wraps the error — check for FORBIDDEN code or message
    assert!(!resp.errors.is_empty(), "Expected FORBIDDEN error, got success");
    let has_code = error_code(&resp).as_deref() == Some("FORBIDDEN");
    let has_msg = resp.errors[0].message.contains("Insufficient permissions")
               || resp.errors[0].message.contains("Forbidden");
    assert!(
        has_code || has_msg,
        "Expected FORBIDDEN, got: {:?}",
        resp.errors[0]
    );
}
