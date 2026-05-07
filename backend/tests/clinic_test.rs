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

// ── clinicSettings query tests ────────────────────────────────────────────────

#[sqlx::test]
async fn test_clinic_settings_query_returns_seed_data(pool: PgPool) {
    // Arrange — no auth needed for this query (public)
    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { clinicSettings { name email website } }"#,
    ).await;

    // Assert — seed data from migration
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["clinicSettings"]["name"], "My Dental Clinic");
}

// ── updateClinicSettings tests ────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_clinic_settings_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "name": "Gleam Dental",
            "email": "info@gleam.ph",
            "phone": "+639001234567",
            "website": "https://gleam.ph",
            "about": "Premier dental care"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { name email phone website about }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let s = &data["updateClinicSettings"];
    assert_eq!(s["name"], "Gleam Dental");
    assert_eq!(s["email"], "info@gleam.ph");
    assert_eq!(s["phone"], "+639001234567");
    assert_eq!(s["website"], "https://gleam.ph");
    assert_eq!(s["about"], "Premier dental care");

    // Assert — DB: persisted
    let db_name: String = sqlx::query_scalar!("SELECT name FROM clinic_settings WHERE id = 1")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(db_name, "Gleam Dental");

    let db_email: Option<String> = sqlx::query_scalar!("SELECT email FROM clinic_settings WHERE id = 1")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(db_email.as_deref(), Some("info@gleam.ph"));
}

#[sqlx::test]
async fn test_update_clinic_settings_coalesce_name(pool: PgPool) {
    // Arrange — update only email, name should stay unchanged
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — only set email, leave name as null (COALESCE keeps existing)
    let vars = Variables::from_json(json!({
        "input": { "email": "new@clinic.ph" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { name email }
        }"#,
        vars,
    ).await;

    // Assert — name unchanged from seed, email updated
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateClinicSettings"]["name"], "My Dental Clinic"); // seed value
    assert_eq!(data["updateClinicSettings"]["email"], "new@clinic.ph");
}

#[sqlx::test]
async fn test_update_clinic_settings_clears_nullable_fields(pool: PgPool) {
    // Arrange — first set a phone, then clear it by sending null
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Set phone
    let vars = Variables::from_json(json!({
        "input": { "phone": "+639001234567" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { phone }
        }"#,
        vars,
    ).await;

    // Act — clear phone by sending null explicitly
    let vars = Variables::from_json(json!({
        "input": { "phone": null }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { phone }
        }"#,
        vars,
    ).await;

    // Assert — phone is null
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert!(data["updateClinicSettings"]["phone"].is_null());

    // Assert — DB: phone is NULL
    let db_phone: Option<String> = sqlx::query_scalar!("SELECT phone FROM clinic_settings WHERE id = 1")
        .fetch_one(&pool).await.unwrap();
    assert!(db_phone.is_none());
}

#[sqlx::test]
async fn test_update_clinic_settings_requires_admin(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dentist", "dentist");

    let vars = Variables::from_json(json!({
        "input": { "name": "Hacked Clinic" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { name }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_update_clinic_settings_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": { "name": "Anon Clinic" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { name }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_update_clinic_settings_writes_audit_log(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "name": "Audited Clinic" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
            updateClinicSettings(input: $input) { name }
        }"#,
        vars,
    ).await;

    // Assert — audit log entry exists
    assert_audit_logged(&pool, "clinic", "updated").await;
}

// ── clinicHours query tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_clinic_hours_query_returns_all_seven_days(pool: PgPool) {
    // Arrange — no auth needed
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { clinicHours { dayOfWeek isOpen openTime closeTime } }"#,
    ).await;

    // Assert — 7 days, Sunday closed, Monday open 09:00–18:00
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let hours = data["clinicHours"].as_array().unwrap();
    assert_eq!(hours.len(), 7);

    // Sunday (0) — closed
    let sunday = hours.iter().find(|h| h["dayOfWeek"] == 0).unwrap();
    assert_eq!(sunday["isOpen"], false);

    // Monday (1) — open 09:00–18:00
    let monday = hours.iter().find(|h| h["dayOfWeek"] == 1).unwrap();
    assert_eq!(monday["isOpen"], true);
    assert_eq!(monday["openTime"], "09:00");
    assert_eq!(monday["closeTime"], "18:00");

    // Saturday (6) — open 09:00–13:00
    let saturday = hours.iter().find(|h| h["dayOfWeek"] == 6).unwrap();
    assert_eq!(saturday["isOpen"], true);
    assert_eq!(saturday["closeTime"], "13:00");
}

// ── updateClinicHours tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_clinic_hours_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — open Sunday, change Monday hours
    let vars = Variables::from_json(json!({
        "hours": [
            { "dayOfWeek": 0, "isOpen": true,  "openTime": "10:00", "closeTime": "14:00" },
            { "dayOfWeek": 1, "isOpen": true,  "openTime": "08:00", "closeTime": "20:00" },
            { "dayOfWeek": 2, "isOpen": true,  "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 3, "isOpen": true,  "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 4, "isOpen": true,  "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 5, "isOpen": true,  "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 6, "isOpen": false, "openTime": null,    "closeTime": null    }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicHours($hours: [ClinicHoursInput!]!) {
            updateClinicHours(hours: $hours) { dayOfWeek isOpen openTime closeTime }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let hours = data["updateClinicHours"].as_array().unwrap();
    assert_eq!(hours.len(), 7);

    let sunday = hours.iter().find(|h| h["dayOfWeek"] == 0).unwrap();
    assert_eq!(sunday["isOpen"], true);
    assert_eq!(sunday["openTime"], "10:00");

    let monday = hours.iter().find(|h| h["dayOfWeek"] == 1).unwrap();
    assert_eq!(monday["openTime"], "08:00");
    assert_eq!(monday["closeTime"], "20:00");

    let saturday = hours.iter().find(|h| h["dayOfWeek"] == 6).unwrap();
    assert_eq!(saturday["isOpen"], false);

    // Assert — DB: Sunday now open
    let db_sunday = sqlx::query!(
        "SELECT is_open, open_time, close_time FROM clinic_hours WHERE day_of_week = 0"
    ).fetch_one(&pool).await.unwrap();
    assert!(db_sunday.is_open);
    assert_eq!(db_sunday.open_time.unwrap().to_string(), "10:00:00");
}

#[sqlx::test]
async fn test_update_clinic_hours_rejects_incomplete_days(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — only 3 days instead of 7
    let vars = Variables::from_json(json!({
        "hours": [
            { "dayOfWeek": 0, "isOpen": false },
            { "dayOfWeek": 1, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 2, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicHours($hours: [ClinicHoursInput!]!) {
            updateClinicHours(hours: $hours) { dayOfWeek }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_update_clinic_hours_rejects_invalid_time_format(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — "9am" instead of "09:00"
    let vars = Variables::from_json(json!({
        "hours": [
            { "dayOfWeek": 0, "isOpen": false },
            { "dayOfWeek": 1, "isOpen": true, "openTime": "9am", "closeTime": "6pm" },
            { "dayOfWeek": 2, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 3, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 4, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 5, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 6, "isOpen": false }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicHours($hours: [ClinicHoursInput!]!) {
            updateClinicHours(hours: $hours) { dayOfWeek }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_update_clinic_hours_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "hours": [
            { "dayOfWeek": 0, "isOpen": false },
            { "dayOfWeek": 1, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 2, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 3, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 4, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 5, "isOpen": true, "openTime": "09:00", "closeTime": "18:00" },
            { "dayOfWeek": 6, "isOpen": false }
        ]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateClinicHours($hours: [ClinicHoursInput!]!) {
            updateClinicHours(hours: $hours) { dayOfWeek }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}
