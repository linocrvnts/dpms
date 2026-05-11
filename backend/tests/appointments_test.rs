#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, seed_patient, SEED_BRANCH_ID,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Create an appointment via GraphQL and return the response.
async fn create_appointment(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    patient_id: Uuid,
    date: &str,
    time: &str,
    duration: i32,
) -> async_graphql::Response {
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "patientId": patient_id.to_string(),
            "date": date,
            "startTime": time,
            "durationMinutes": duration
        }
    }));
    execute_with_vars(
        schema, ctx,
        r#"mutation CreateAppointment($input: CreateAppointmentInput!) {
            createAppointment(input: $input) {
                id date startTime durationMinutes status patientName branchName
            }
        }"#,
        vars,
    ).await
}

/// Create an appointment and return its ID.
async fn create_and_get_id(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    patient_id: Uuid,
) -> String {
    let resp = create_appointment(schema, ctx, patient_id, "2025-01-07", "10:00:00", 30).await;
    assert!(resp.errors.is_empty(), "create_and_get_id: {:?}", resp.errors);
    resp.data.into_json().unwrap()["createAppointment"]["id"]
        .as_str().unwrap().to_string()
}

// ── createAppointment tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_create_appointment_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — Tuesday, clinic open 09:00–18:00 per seed
    let resp = create_appointment(&schema, &ctx, patient_id, "2025-01-07", "10:00:00", 30).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["createAppointment"];
    assert_eq!(appt["date"], "2025-01-07");
    assert_eq!(appt["status"], "PENDING");
    assert_eq!(appt["patientName"], "Jane Doe");
    assert_eq!(appt["branchName"], "Main Branch");

    // Assert — DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM appointments WHERE patient_id = $1 AND date = '2025-01-07'",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);

    // Assert — audit
    assert_audit_logged(&pool, "appointment", "created").await;
}

#[sqlx::test]
async fn test_create_appointment_rejects_closed_day(pool: PgPool) {
    // Sunday is closed per seed
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let resp = create_appointment(&schema, &ctx, patient_id, "2025-01-05", "10:00:00", 30).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("closed"));
}

#[sqlx::test]
async fn test_create_appointment_rejects_before_opening(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let resp = create_appointment(&schema, &ctx, patient_id, "2025-01-07", "07:00:00", 30).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_create_appointment_rejects_past_closing(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // 17:45 + 30min = 18:15, past 18:00 close
    let resp = create_appointment(&schema, &ctx, patient_id, "2025-01-07", "17:45:00", 30).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_create_appointment_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = create_appointment(&schema, &ctx, patient_id, "2025-01-07", "10:00:00", 30).await;
    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_create_appointment_fires_dentist_notification(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — assign a dentist
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "patientId": patient_id.to_string(),
            "dentistId": dentist_id.to_string(),
            "date": "2025-01-07",
            "startTime": "14:00:00",
            "durationMinutes": 60
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateAppointment($input: CreateAppointmentInput!) {
            createAppointment(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Assert — cross-domain: notification created
    let notif_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1", dentist_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(notif_count, 1);
}

// ── updateAppointment tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_appointment_coalesce_semantics(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let appt_id = create_and_get_id(&schema, &ctx, patient_id).await;

    // Act — update only notes
    let vars = Variables::from_json(json!({
        "id": appt_id,
        "input": { "notes": "Patient requested morning slot" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { date startTime status notes }
        }"#,
        vars,
    ).await;

    // Assert — notes updated, everything else unchanged
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let appt = &data["updateAppointment"];
    assert_eq!(appt["date"], "2025-01-07");
    assert_eq!(appt["status"], "PENDING");
    assert_eq!(appt["notes"], "Patient requested morning slot");

    // Assert — DB
    let db_notes: Option<String> = sqlx::query_scalar!(
        "SELECT notes FROM appointments WHERE id = $1",
        Uuid::parse_str(&appt_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_notes.as_deref(), Some("Patient requested morning slot"));
}

#[sqlx::test]
async fn test_update_appointment_revalidates_hours_on_time_change(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");
    let appt_id = create_and_get_id(&schema, &ctx, patient_id).await;

    // Act — move past closing
    let vars = Variables::from_json(json!({
        "id": appt_id, "input": { "startTime": "17:45:00" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_update_nonexistent_appointment_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(), "input": { "notes": "Fail" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

// ── Status transition tests (MI-5) ───────────────────────────────────────────

#[sqlx::test]
async fn test_update_appointment_pending_to_confirmed(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let appt_id = create_and_get_id(&schema, &ctx, patient_id).await;

    // Act — confirm
    let vars = Variables::from_json(json!({
        "id": appt_id, "input": { "status": "CONFIRMED" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { status }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    assert_eq!(resp.data.into_json().unwrap()["updateAppointment"]["status"], "CONFIRMED");

    // Assert — DB
    let db_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM appointments WHERE id = $1"#,
        Uuid::parse_str(&appt_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_status, "confirmed");
}

#[sqlx::test]
async fn test_update_appointment_confirmed_to_completed(pool: PgPool) {
    // Arrange — create and confirm
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let appt_id = create_and_get_id(&schema, &ctx, patient_id).await;

    // Confirm first
    let vars = Variables::from_json(json!({
        "id": appt_id, "input": { "status": "CONFIRMED" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { status }
        }"#,
        vars,
    ).await;

    // Act — complete
    let vars = Variables::from_json(json!({
        "id": appt_id, "input": { "status": "COMPLETED" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { status }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    assert_eq!(resp.data.into_json().unwrap()["updateAppointment"]["status"], "COMPLETED");

    // Assert — DB
    let db_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM appointments WHERE id = $1"#,
        Uuid::parse_str(&appt_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_status, "completed");
}

#[sqlx::test]
async fn test_update_appointment_confirmed_to_no_show(pool: PgPool) {
    // Arrange — create and confirm
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let appt_id = create_and_get_id(&schema, &ctx, patient_id).await;

    let vars = Variables::from_json(json!({
        "id": appt_id, "input": { "status": "CONFIRMED" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { status }
        }"#,
        vars,
    ).await;

    // Act — mark as no show
    let vars = Variables::from_json(json!({
        "id": appt_id, "input": { "status": "NO_SHOW" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
            updateAppointment(id: $id, input: $input) { status }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    assert_eq!(resp.data.into_json().unwrap()["updateAppointment"]["status"], "NO_SHOW");
}

// ── cancelAppointment tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_cancel_appointment_sets_status(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let appt_id = create_and_get_id(&schema, &ctx, patient_id).await;

    // Act
    let vars = Variables::from_json(json!({ "id": appt_id }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CancelAppointment($id: UUID!) { cancelAppointment(id: $id) }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    assert_eq!(resp.data.into_json().unwrap()["cancelAppointment"], true);

    // Assert — DB
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM appointments WHERE id = $1"#,
        Uuid::parse_str(&appt_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "cancelled");

    // Assert — audit
    assert_audit_logged(&pool, "appointment", "deleted").await;
}

#[sqlx::test]
async fn test_cancel_nonexistent_appointment_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CancelAppointment($id: UUID!) { cancelAppointment(id: $id) }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

// ── Conflict detection tests ──────────────────────────────────────────────────

#[sqlx::test]
async fn test_conflict_detection_finds_overlapping(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Book 10:00–10:30
    create_appointment(&schema, &ctx, patient_id, "2025-01-07", "10:00:00", 30).await;

    // Act — check 10:15–10:45 (overlaps)
    let vars = Variables::from_json(json!({
        "branchId": SEED_BRANCH_ID,
        "date": "2025-01-07",
        "startTime": "10:15:00",
        "durationMinutes": 30
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AppointmentConflicts(
            $branchId: UUID!, $date: NaiveDate!, $startTime: NaiveTime!, $durationMinutes: Int!
        ) {
            appointmentConflicts(branchId: $branchId, date: $date, startTime: $startTime, durationMinutes: $durationMinutes)
            { id startTime }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    let conflicts = resp.data.into_json().unwrap()["appointmentConflicts"].as_array().unwrap().len();
    assert_eq!(conflicts, 1);
}

#[sqlx::test]
async fn test_conflict_detection_excludes_cancelled(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let resp = create_appointment(&schema, &ctx, patient_id, "2025-01-07", "10:00:00", 30).await;
    let appt_id = resp.data.into_json().unwrap()["createAppointment"]["id"]
        .as_str().unwrap().to_string();

    // Cancel
    execute_with_vars(
        &schema, &ctx,
        r#"mutation CancelAppointment($id: UUID!) { cancelAppointment(id: $id) }"#,
        Variables::from_json(json!({ "id": appt_id })),
    ).await;

    // Act — check same slot
    let vars = Variables::from_json(json!({
        "branchId": SEED_BRANCH_ID, "date": "2025-01-07",
        "startTime": "10:00:00", "durationMinutes": 30
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AppointmentConflicts(
            $branchId: UUID!, $date: NaiveDate!, $startTime: NaiveTime!, $durationMinutes: Int!
        ) {
            appointmentConflicts(branchId: $branchId, date: $date, startTime: $startTime, durationMinutes: $durationMinutes)
            { id }
        }"#,
        vars,
    ).await;

    assert_eq!(resp.data.into_json().unwrap()["appointmentConflicts"].as_array().unwrap().len(), 0);
}

// ── Query auth tests ──────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_appointments_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { appointments { items { id } } }"#).await;
    assert_unauthorized(&resp);
}
