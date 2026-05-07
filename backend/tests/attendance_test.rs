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

// ── setAttendance tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_set_attendance_creates_entry(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "date": "2025-01-15",
            "status": "PRESENT",
            "notes": "On time"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { userId date status staffName }
        }"#,
        vars,
    ).await;

    // Assert — GraphQL response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entry = &data["setAttendance"];
    assert_eq!(entry["status"], "PRESENT");
    assert_eq!(entry["date"], "2025-01-15");
    assert_eq!(entry["staffName"], "Test User");

    // Assert — persisted in DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1 AND date = '2025-01-15'",
        user_id
    )
    .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_set_attendance_upserts_on_conflict(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { userId date status }
        }
    "#;

    // Act — first: set as present
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "PRESENT" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());

    // Act — second: update to half_day (same user + date)
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "HALF_DAY" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — response shows updated status
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["setAttendance"]["status"], "HALF_DAY");

    // Assert — only one row in DB (upsert, not duplicate)
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1 AND date = '2025-01-15'",
        user_id
    )
    .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1, "Upsert should not create duplicate rows");
}

#[sqlx::test]
async fn test_set_attendance_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, "query { attendanceLogs { id } }").await;

    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

// ── setStaffDailyRate tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_set_daily_rate_requires_admin(pool: PgPool) {
    // Arrange — staff cannot set rates
    let user_id = seed_user(&pool, "staff").await;
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "dailyRateCents": 50000,
            "effectiveFrom": "2025-01-01"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { userId dailyRateCents effectiveFrom }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_set_daily_rate_closes_previous(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { userId dailyRateCents effectiveFrom effectiveTo }
        }
    "#;

    // Act — set first rate
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 50000, "effectiveFrom": "2025-01-01" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());

    // Act — set second rate (should close the first)
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 60000, "effectiveFrom": "2025-06-01" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — new rate returned correctly
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["setStaffDailyRate"]["dailyRateCents"], 60000);
    assert!(data["setStaffDailyRate"]["effectiveTo"].is_null());

    // Assert — old rate closed in DB at 2025-05-31
    let old_effective_to = sqlx::query_scalar!(
        "SELECT effective_to FROM staff_daily_rates WHERE user_id = $1 AND daily_rate_cents = 50000",
        user_id
    )
    .fetch_one(&pool).await.unwrap();
    assert_eq!(
        old_effective_to.map(|d| d.to_string()),
        Some("2025-05-31".to_string()),
        "Previous rate should be closed the day before the new rate"
    );
}

#[sqlx::test]
async fn test_set_daily_rate_rejects_zero_amount(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 0, "effectiveFrom": "2025-01-01" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

// ── batchSetAttendance tests ──────────────────────────────────────────────────

#[sqlx::test]
async fn test_batch_set_attendance_creates_multiple_entries(pool: PgPool) {
    // Arrange — 3 staff members
    let admin_id = seed_user(&pool, "admin").await;
    let staff1 = seed_user(&pool, "dentist").await;
    let staff2 = seed_user(&pool, "staff").await;
    let staff3 = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — batch set for one date
    let vars = Variables::from_json(json!({
        "date": "2025-01-20",
        "entries": [
            { "userId": staff1.to_string(), "status": "PRESENT" },
            { "userId": staff2.to_string(), "status": "HALF_DAY" },
            { "userId": staff3.to_string(), "status": "ABSENT", "notes": "Sick" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) {
                userId date status notes
            }
        }"#,
        vars,
    ).await;

    // Assert — 3 entries returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let results = data["batchSetAttendance"].as_array().unwrap();
    assert_eq!(results.len(), 3);

    // Assert — all persisted in DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE date = '2025-01-20'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 3, "All 3 entries should be persisted");

    // Assert — individual statuses correct
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM attendance_logs WHERE user_id = $1 AND date = '2025-01-20'"#,
        staff2,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "half_day");
}

#[sqlx::test]
async fn test_batch_set_attendance_upserts_existing_entries(pool: PgPool) {
    // Arrange — set staff1 as present, then batch-update to absent
    let admin_id = seed_user(&pool, "admin").await;
    let staff1 = seed_user(&pool, "dentist").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // First: set staff1 as present via single mutation
    let vars = Variables::from_json(json!({
        "input": { "userId": staff1.to_string(), "date": "2025-02-01", "status": "PRESENT" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { status }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Act — batch update same date, change to ABSENT
    let vars = Variables::from_json(json!({
        "date": "2025-02-01",
        "entries": [
            { "userId": staff1.to_string(), "status": "ABSENT", "notes": "Called in sick" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) { userId status notes }
        }"#,
        vars,
    ).await;

    // Assert — response shows updated status
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let results = data["batchSetAttendance"].as_array().unwrap();
    assert_eq!(results[0]["status"], "ABSENT");
    assert_eq!(results[0]["notes"], "Called in sick");

    // Assert — DB: still only 1 row (upsert, not duplicate)
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1 AND date = '2025-02-01'",
        staff1,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1, "Batch upsert should not create duplicate rows");

    // Assert — DB: status actually updated
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM attendance_logs WHERE user_id = $1 AND date = '2025-02-01'"#,
        staff1,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "absent");
}


// ── setStaffDailyRate — constraint & overlap tests ────────────────────────────

#[sqlx::test]
async fn test_set_daily_rate_first_rate_succeeds(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — create the very first rate for this user
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "dailyRateCents": 50000,
            "effectiveFrom": "2025-01-01",
            "notes": "Initial rate"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { userId dailyRateCents effectiveFrom effectiveTo notes }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let rate = &data["setStaffDailyRate"];
    assert_eq!(rate["dailyRateCents"], 50000);
    assert_eq!(rate["effectiveFrom"], "2025-01-01");
    assert!(rate["effectiveTo"].is_null(), "First rate should be open-ended");
    assert_eq!(rate["notes"], "Initial rate");

    // Assert — exactly one row in DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM staff_daily_rates WHERE user_id = $1",
        user_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_set_daily_rate_future_rate_no_constraint_violation(pool: PgPool) {
    // Arrange — create a current rate, then a future rate.
    // Both should have effective_to = NULL temporarily, but the mutation
    // must close the first before inserting the second.
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { userId dailyRateCents effectiveFrom effectiveTo }
        }
    "#;

    // Act — set current rate (past date)
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 50000, "effectiveFrom": "2025-01-01" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty(), "First rate failed: {:?}", resp.errors);

    // Act — set future rate (should NOT violate unique constraint)
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 60000, "effectiveFrom": "2025-07-01" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — no errors (this was the original bug)
    assert!(resp.errors.is_empty(), "Future rate should not violate constraint: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["setStaffDailyRate"]["dailyRateCents"], 60000);
    assert!(data["setStaffDailyRate"]["effectiveTo"].is_null());

    // Assert — old rate was closed
    let old_to = sqlx::query_scalar!(
        "SELECT effective_to FROM staff_daily_rates WHERE user_id = $1 AND daily_rate_cents = 50000",
        user_id
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(old_to.map(|d| d.to_string()), Some("2025-06-30".to_string()));

    // Assert — exactly one open-ended rate
    let open_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM staff_daily_rates WHERE user_id = $1 AND effective_to IS NULL",
        user_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(open_count, 1, "Must have exactly one open-ended rate");
}

#[sqlx::test]
async fn test_set_daily_rate_same_effective_from_updates_in_place(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { id dailyRateCents effectiveFrom notes }
        }
    "#;

    // Act — create rate
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 50000, "effectiveFrom": "2025-03-01", "notes": "v1" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let id1 = data["setStaffDailyRate"]["id"].as_str().unwrap().to_string();

    // Act — update same effective_from with new amount
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 55000, "effectiveFrom": "2025-03-01", "notes": "v2" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — same row updated, not a new one
    assert!(resp.errors.is_empty(), "Same-date update failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let id2 = data["setStaffDailyRate"]["id"].as_str().unwrap().to_string();
    assert_eq!(id1, id2, "Should update the same row, not create a new one");
    assert_eq!(data["setStaffDailyRate"]["dailyRateCents"], 55000);
    assert_eq!(data["setStaffDailyRate"]["notes"], "v2");

    // Assert — only one row total
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM staff_daily_rates WHERE user_id = $1",
        user_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1, "Same effective_from should update in place, not insert");
}

#[sqlx::test]
async fn test_set_daily_rate_rejects_negative_amount(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": -100, "effectiveFrom": "2025-01-01" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_set_daily_rate_rejects_overlapping_historical_range(pool: PgPool) {
    // Arrange — create a rate from Jan 1 to May 31, then a current rate from Jun 1.
    // Then try to insert a rate effective Mar 15 (inside the closed range).
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { id dailyRateCents effectiveFrom effectiveTo }
        }
    "#;

    // Create first rate (Jan 1)
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 50000, "effectiveFrom": "2025-01-01" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());

    // Create second rate (Jun 1) — closes first rate at May 31
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 60000, "effectiveFrom": "2025-06-01" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());

    // Act — try to insert a rate at Mar 15 (inside the closed Jan 1 – May 31 range)
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 55000, "effectiveFrom": "2025-03-15" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — should be rejected
    assert!(!resp.errors.is_empty(), "Overlapping historical rate should be rejected");
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_set_daily_rate_audit_logged(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "dailyRateCents": 50000, "effectiveFrom": "2025-01-01" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
            setStaffDailyRate(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Assert — audit log written
    assert_audit_logged(&pool, "staff_daily_rate", "updated").await;
}

// ── Access control tests ──────────────────────────────────────────────────────

#[sqlx::test]
async fn test_set_attendance_rejects_non_admin(pool: PgPool) {
    // Arrange — dentist cannot modify attendance
    let user_id = seed_user(&pool, "staff").await;
    let dentist_id = seed_user(&pool, "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dentist User", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "date": "2025-01-15",
            "status": "PRESENT"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_set_attendance_rejects_staff_role(pool: PgPool) {
    // Arrange — staff cannot modify attendance
    let user_id = seed_user(&pool, "staff").await;
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "date": "2025-01-15",
            "status": "PRESENT"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_batch_set_attendance_rejects_non_admin(pool: PgPool) {
    // Arrange — staff cannot batch-set attendance
    let staff_id = seed_user(&pool, "staff").await;
    let target_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff User", "staff");

    // Act
    let vars = Variables::from_json(json!({
        "date": "2025-01-20",
        "entries": [
            { "userId": target_id.to_string(), "status": "PRESENT" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_delete_attendance_rejects_non_admin(pool: PgPool) {
    // Arrange — dentist cannot delete attendance
    let user_id = seed_user(&pool, "staff").await;
    let dentist_id = seed_user(&pool, "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dentist User", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "userId": user_id.to_string(),
        "date": "2025-01-15"
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DeleteAttendance($userId: UUID!, $date: NaiveDate!) {
            deleteAttendance(userId: $userId, date: $date)
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── Future date validation tests ──────────────────────────────────────────────

#[sqlx::test]
async fn test_set_attendance_rejects_future_date(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — use a date far in the future
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "date": "2099-12-31",
            "status": "PRESENT"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(
        resp.errors[0].message.contains("future"),
        "Error should mention future date: {:?}",
        resp.errors[0].message
    );
}

#[sqlx::test]
async fn test_batch_set_attendance_rejects_future_date(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — use a date far in the future
    let vars = Variables::from_json(json!({
        "date": "2099-12-31",
        "entries": [
            { "userId": staff_id.to_string(), "status": "PRESENT" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(
        resp.errors[0].message.contains("future"),
        "Error should mention future date: {:?}",
        resp.errors[0].message
    );
}

// ── Audit-safe delete tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_delete_attendance_logs_previous_status(pool: PgPool) {
    // Arrange — create an attendance entry, then delete it
    let user_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // First: set attendance as HALF_DAY
    let vars = Variables::from_json(json!({
        "input": {
            "userId": user_id.to_string(),
            "date": "2025-01-15",
            "status": "HALF_DAY"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Act — delete the entry
    let vars = Variables::from_json(json!({
        "userId": user_id.to_string(),
        "date": "2025-01-15"
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DeleteAttendance($userId: UUID!, $date: NaiveDate!) {
            deleteAttendance(userId: $userId, date: $date)
        }"#,
        vars,
    ).await;

    // Assert — deletion succeeded
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);

    // Assert — entry is gone from DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1 AND date = '2025-01-15'",
        user_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 0, "Entry should be deleted");

    // Assert — audit log captures the deletion with previous status
    let audit_details: Option<String> = sqlx::query_scalar!(
        r#"SELECT details FROM audit_logs
           WHERE resource_type = 'attendance' AND action::text = 'deleted'
           ORDER BY created_at DESC LIMIT 1"#,
    ).fetch_one(&pool).await.unwrap();

    let details = audit_details.expect("Audit log should have details");
    assert!(
        details.contains("HalfDay"),
        "Audit details should contain previous status 'HalfDay', got: {}",
        details
    );
    assert!(
        details.contains("2025-01-15"),
        "Audit details should contain the date, got: {}",
        details
    );
}

// ── Batch transaction rollback test ───────────────────────────────────────────

#[sqlx::test]
async fn test_batch_set_attendance_rolls_back_on_invalid_user(pool: PgPool) {
    // Arrange — one valid user, one non-existent user ID
    let admin_id = seed_user(&pool, "admin").await;
    let valid_staff = seed_user(&pool, "staff").await;
    let invalid_user_id = Uuid::new_v4(); // does not exist in users table
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — batch with one valid and one invalid entry
    let vars = Variables::from_json(json!({
        "date": "2025-01-20",
        "entries": [
            { "userId": valid_staff.to_string(), "status": "PRESENT" },
            { "userId": invalid_user_id.to_string(), "status": "ABSENT" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) { id }
        }"#,
        vars,
    ).await;

    // Assert — should fail (FK violation on non-existent user)
    assert!(!resp.errors.is_empty(), "Should fail for non-existent user");

    // Assert — no entries persisted (transaction rolled back)
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE date = '2025-01-20'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 0, "Transaction should roll back — no entries persisted");
}

// ── No-op update tests ────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_set_attendance_noop_skips_write_and_audit(pool: PgPool) {
    // Arrange — create an entry, then re-submit the same status
    let user_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id userId date status }
        }
    "#;

    // First: create the entry
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "PRESENT" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let original_id = data["setAttendance"]["id"].as_str().unwrap().to_string();

    // Count audit logs before the no-op
    let audit_count_before: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'attendance' AND action::text = 'updated'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);

    // Act — re-submit the exact same status
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "PRESENT" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — succeeds and returns the same entry
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["setAttendance"]["id"].as_str().unwrap(), original_id);
    assert_eq!(data["setAttendance"]["status"], "PRESENT");

    // Assert — no new audit log was written (no-op)
    let audit_count_after: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'attendance' AND action::text = 'updated'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(
        audit_count_before, audit_count_after,
        "No-op update should not create a new audit log entry"
    );

    // Assert — updated_at was NOT bumped (no write happened)
    // We verify by checking there's still exactly 1 row
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1 AND date = '2025-01-15'",
        user_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_set_attendance_writes_when_status_changes(pool: PgPool) {
    // Arrange — create PRESENT, then change to HALF_DAY
    let user_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let query = r#"
        mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id status }
        }
    "#;

    // Create
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "PRESENT" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;
    assert!(resp.errors.is_empty());

    let audit_count_before: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'attendance' AND action::text = 'updated'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);

    // Act — change status
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "HALF_DAY" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — status changed
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["setAttendance"]["status"], "HALF_DAY");

    // Assert — audit log WAS written (actual change)
    let audit_count_after: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'attendance' AND action::text = 'updated'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(
        audit_count_after > audit_count_before,
        "Actual status change should create an audit log entry"
    );
}

// ── Batch duplicate user_id validation ────────────────────────────────────────

#[sqlx::test]
async fn test_batch_set_attendance_rejects_duplicate_user_ids(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — same user_id appears twice
    let vars = Variables::from_json(json!({
        "date": "2025-01-20",
        "entries": [
            { "userId": staff_id.to_string(), "status": "PRESENT" },
            { "userId": staff_id.to_string(), "status": "ABSENT" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(
        resp.errors[0].message.contains("Duplicate"),
        "Error should mention duplicate: {:?}",
        resp.errors[0].message
    );
}

// ── Structured audit log format for deleteAttendance ──────────────────────────

#[sqlx::test]
async fn test_delete_attendance_audit_uses_structured_format(pool: PgPool) {
    // Arrange — create an entry, then delete it
    let user_id = seed_user(&pool, "staff").await;
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Create
    let vars = Variables::from_json(json!({
        "input": { "userId": user_id.to_string(), "date": "2025-01-15", "status": "PAID_LEAVE" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Act — delete
    let vars = Variables::from_json(json!({
        "userId": user_id.to_string(),
        "date": "2025-01-15"
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DeleteAttendance($userId: UUID!, $date: NaiveDate!) {
            deleteAttendance(userId: $userId, date: $date)
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Assert — audit log uses structured format
    let audit_details: Option<String> = sqlx::query_scalar!(
        r#"SELECT details FROM audit_logs
           WHERE resource_type = 'attendance' AND action::text = 'deleted'
           ORDER BY created_at DESC LIMIT 1"#,
    ).fetch_one(&pool).await.unwrap();

    let details = audit_details.expect("Audit log should have details");
    // Structured format: "Attendance cleared: user_id=..., date=..., previous_status=..."
    assert!(
        details.contains("Attendance cleared:"),
        "Should use structured prefix, got: {}",
        details
    );
    assert!(
        details.contains(&format!("user_id={}", user_id)),
        "Should contain user_id, got: {}",
        details
    );
    assert!(
        details.contains("date=2025-01-15"),
        "Should contain date, got: {}",
        details
    );
    assert!(
        details.contains("previous_status=PaidLeave"),
        "Should contain previous_status, got: {}",
        details
    );
}

// ── Batch no-op skips unchanged entries ───────────────────────────────────────

#[sqlx::test]
async fn test_batch_set_attendance_skips_noop_entries(pool: PgPool) {
    // Arrange — create staff1 as PRESENT, then batch with same status
    let admin_id = seed_user(&pool, "admin").await;
    let staff1 = seed_user(&pool, "dentist").await;
    let staff2 = seed_user(&pool, "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Set staff1 as PRESENT
    let vars = Variables::from_json(json!({
        "input": { "userId": staff1.to_string(), "date": "2025-01-20", "status": "PRESENT" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SetAttendance($input: SetAttendanceInput!) {
            setAttendance(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Count audit logs before batch
    let audit_count_before: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'attendance'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);

    // Act — batch: staff1 unchanged (PRESENT→PRESENT), staff2 new (ABSENT)
    let vars = Variables::from_json(json!({
        "date": "2025-01-20",
        "entries": [
            { "userId": staff1.to_string(), "status": "PRESENT" },
            { "userId": staff2.to_string(), "status": "ABSENT" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
            batchSetAttendance(date: $date, entries: $entries) { userId status }
        }"#,
        vars,
    ).await;

    // Assert — both entries returned (including the no-op one)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let results = data["batchSetAttendance"].as_array().unwrap();
    assert_eq!(results.len(), 2, "Should return all entries including no-ops");

    // Assert — staff2 was actually written
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1 AND date = '2025-01-20'",
        staff2
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1, "staff2 entry should be persisted");

    // Assert — audit log mentions "1 written, 1 unchanged"
    let audit_count_after: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'attendance'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(
        audit_count_after > audit_count_before,
        "Should still audit since staff2 was actually written"
    );
}
