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

fn sample_chart_json() -> serde_json::Value {
    json!({
        "11": { "O": "caries", "M": null, "D": null, "B": null, "L": null },
        "21": { "O": "crown", "M": null, "D": null, "B": null, "L": null }
    })
}

// ── upsertDentalChart tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_upsert_dental_chart_creates_new(pool: PgPool) {
    // Arrange
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "chartData": sample_chart_json().to_string(), "notes": "Initial charting" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
            upsertDentalChart(patientId: $patientId, input: $input) { patientId chartData notes }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let chart = &data["upsertDentalChart"];
    assert_eq!(chart["notes"], "Initial charting");
    let chart_data: serde_json::Value = serde_json::from_str(chart["chartData"].as_str().unwrap()).unwrap();
    assert_eq!(chart_data["11"]["O"], "caries");

    // Assert — DB
    let db = sqlx::query!("SELECT chart_data, notes FROM patient_dental_chart WHERE patient_id = $1", patient_id)
        .fetch_one(&pool).await.unwrap();
    assert_eq!(db.notes.as_deref(), Some("Initial charting"));
    assert_eq!(db.chart_data["11"]["O"], "caries");

    // Assert — audit
    assert_audit_logged(&pool, "dental_chart", "updated").await;
}

#[sqlx::test]
async fn test_upsert_dental_chart_updates_existing(pool: PgPool) {
    // Arrange
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let q = r#"mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
        upsertDentalChart(patientId: $patientId, input: $input) { chartData }
    }"#;

    // Create
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "chartData": sample_chart_json().to_string() }
    }));
    execute_with_vars(&schema, &ctx, q, vars).await;

    // Act — update: tooth 11 restored, add tooth 36
    let updated = json!({
        "11": { "O": "restored", "M": null, "D": null, "B": null, "L": null },
        "21": { "O": "crown", "M": null, "D": null, "B": null, "L": null },
        "36": { "O": "rct", "M": null, "D": null, "B": null, "L": null }
    });
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "chartData": updated.to_string() }
    }));
    let resp = execute_with_vars(&schema, &ctx, q, vars).await;

    // Assert
    assert!(resp.errors.is_empty());
    let chart_data: serde_json::Value = serde_json::from_str(
        resp.data.into_json().unwrap()["upsertDentalChart"]["chartData"].as_str().unwrap()
    ).unwrap();
    assert_eq!(chart_data["11"]["O"], "restored");
    assert_eq!(chart_data["36"]["O"], "rct");

    // Assert — DB: 1 row
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_dental_chart WHERE patient_id = $1", patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_upsert_dental_chart_rejects_invalid_json(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "chartData": "not valid json {{{" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
            upsertDentalChart(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_upsert_dental_chart_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "chartData": "{}" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
            upsertDentalChart(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── patientDentalChart query tests ────────────────────────────────────────────

#[sqlx::test]
async fn test_query_dental_chart_returns_data(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    // Seed
    let vars = Variables::from_json(json!({
        "patientId": patient_id.to_string(),
        "input": { "chartData": sample_chart_json().to_string(), "notes": "Charted" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
            upsertDentalChart(patientId: $patientId, input: $input) { patientId }
        }"#,
        vars,
    ).await;

    // Act
    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalChart($patientId: UUID!) {
            patientDentalChart(patientId: $patientId) { chartData notes }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["patientDentalChart"]["notes"], "Charted");
}

#[sqlx::test]
async fn test_query_dental_chart_returns_null_when_none(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalChart($patientId: UUID!) {
            patientDentalChart(patientId: $patientId) { chartData }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    assert!(resp.data.into_json().unwrap()["patientDentalChart"].is_null());
}

#[sqlx::test]
async fn test_query_dental_chart_logs_phi_access(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(dentist_id, "Dr. Smith", "dentist");

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalChart($patientId: UUID!) {
            patientDentalChart(patientId: $patientId) { chartData }
        }"#,
        vars,
    ).await;

    assert_audit_logged(&pool, "dental_chart", "accessed").await;
}

#[sqlx::test]
async fn test_query_dental_chart_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientDentalChart($patientId: UUID!) {
            patientDentalChart(patientId: $patientId) { chartData }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}
