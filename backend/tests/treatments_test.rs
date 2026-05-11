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

/// Create a treatment via GraphQL and return the response JSON.
async fn create_treatment_gql(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    name: &str,
    category: &str,
    price_cents: i64,
) -> serde_json::Value {
    let vars = Variables::from_json(json!({
        "input": {
            "name": name,
            "category": category,
            "durationMinutes": 30,
            "basePriceCents": price_cents,
            "insuranceCoverage": "NOT_COVERED"
        }
    }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation CreateTreatment($input: CreateTreatmentInput!) {
            createTreatment(input: $input) { id name category basePriceCents insuranceCoverage isActive }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "create_treatment errors: {:?}", resp.errors);
    resp.data.into_json().unwrap()["createTreatment"].clone()
}

// ── createTreatment tests ─────────────────────────────────────────────────────

#[sqlx::test]
async fn test_create_treatment_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "name": "Dental Implant",
            "category": "Oral Surgery",
            "description": "Titanium implant to replace missing teeth.",
            "durationMinutes": 120,
            "basePriceCents": 250000,
            "insuranceCoverage": "PARTIALLY_COVERED"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatment($input: CreateTreatmentInput!) {
            createTreatment(input: $input) {
                id name category description durationMinutes
                basePriceCents insuranceCoverage isActive
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let t = &data["createTreatment"];
    assert_eq!(t["name"], "Dental Implant");
    assert_eq!(t["category"], "Oral Surgery");
    assert_eq!(t["description"], "Titanium implant to replace missing teeth.");
    assert_eq!(t["durationMinutes"], 120);
    assert_eq!(t["basePriceCents"], 250000);
    assert_eq!(t["insuranceCoverage"], "PARTIALLY_COVERED");
    assert_eq!(t["isActive"], true); // default

    // Assert — DB: persisted
    let treatment_id = Uuid::parse_str(t["id"].as_str().unwrap()).unwrap();
    let db = sqlx::query!(
        r#"SELECT name, category, base_price_cents, insurance_coverage::text AS "coverage!",
                  is_active
           FROM treatments WHERE id = $1"#,
        treatment_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.name, "Dental Implant");
    assert_eq!(db.category, "Oral Surgery");
    assert_eq!(db.base_price_cents, 250000);
    assert_eq!(db.coverage, "partially_covered");
    assert!(db.is_active);

    // Note: treatments domain does not call audit() — no audit assertion needed
}

#[sqlx::test]
async fn test_create_treatment_requires_admin(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dentist", "dentist");

    let vars = Variables::from_json(json!({
        "input": {
            "name": "X", "category": "Y", "durationMinutes": 30,
            "basePriceCents": 1000, "insuranceCoverage": "NOT_COVERED"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatment($input: CreateTreatmentInput!) {
            createTreatment(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_create_treatment_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": {
            "name": "X", "category": "Y", "durationMinutes": 30,
            "basePriceCents": 1000, "insuranceCoverage": "NOT_COVERED"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatment($input: CreateTreatmentInput!) {
            createTreatment(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── updateTreatment tests ─────────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_treatment_coalesce_semantics(pool: PgPool) {
    // Arrange — create treatment, then update only the price
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let t = create_treatment_gql(&schema, &ctx, "Cleaning", "Preventive", 12000).await;
    let treatment_id = t["id"].as_str().unwrap();

    // Act — update only price (other fields null = COALESCE keeps existing)
    let vars = Variables::from_json(json!({
        "id": treatment_id,
        "input": { "basePriceCents": 15000 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) {
                name category basePriceCents insuranceCoverage isActive
            }
        }"#,
        vars,
    ).await;

    // Assert — name and category preserved, price updated
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let t = &data["updateTreatment"];
    assert_eq!(t["name"], "Cleaning");           // preserved
    assert_eq!(t["category"], "Preventive");     // preserved
    assert_eq!(t["basePriceCents"], 15000);      // updated
    assert_eq!(t["insuranceCoverage"], "NOT_COVERED"); // preserved
    assert_eq!(t["isActive"], true);             // preserved

    // Assert — DB
    let db_price: i64 = sqlx::query_scalar!(
        "SELECT base_price_cents FROM treatments WHERE id = $1",
        Uuid::parse_str(treatment_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_price, 15000);
}

#[sqlx::test]
async fn test_update_treatment_deactivate(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let t = create_treatment_gql(&schema, &ctx, "Old Procedure", "Legacy", 5000).await;
    let treatment_id = t["id"].as_str().unwrap();

    // Act — soft-deactivate
    let vars = Variables::from_json(json!({
        "id": treatment_id,
        "input": { "isActive": false }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) { isActive }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatment"]["isActive"], false);

    // Assert — DB
    let db_active: bool = sqlx::query_scalar!(
        "SELECT is_active FROM treatments WHERE id = $1",
        Uuid::parse_str(treatment_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(!db_active);
}

#[sqlx::test]
async fn test_update_treatment_change_insurance_coverage(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let t = create_treatment_gql(&schema, &ctx, "Root Canal", "Endodontics", 85000).await;
    let treatment_id = t["id"].as_str().unwrap();
    assert_eq!(t["insuranceCoverage"], "NOT_COVERED"); // from helper

    // Act — change to fully covered
    let vars = Variables::from_json(json!({
        "id": treatment_id,
        "input": { "insuranceCoverage": "FULLY_COVERED" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) { insuranceCoverage }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatment"]["insuranceCoverage"], "FULLY_COVERED");

    // Assert — DB
    let db_coverage: String = sqlx::query_scalar!(
        r#"SELECT insurance_coverage::text AS "coverage!" FROM treatments WHERE id = $1"#,
        Uuid::parse_str(treatment_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_coverage, "fully_covered");
}

#[sqlx::test]
async fn test_update_nonexistent_treatment_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "name": "Ghost" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

#[sqlx::test]
async fn test_update_treatment_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "name": "Hacked" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_treatments_query_returns_active_only_by_default(pool: PgPool) {
    // Arrange — seed migration includes 6 active treatments; deactivate one
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Create and deactivate a treatment
    let t = create_treatment_gql(&schema, &ctx, "Deprecated", "Legacy", 1000).await;
    let vars = Variables::from_json(json!({
        "id": t["id"].as_str().unwrap(),
        "input": { "isActive": false }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Act — default activeOnly = true
    let resp = execute(
        &schema, &ctx,
        r#"query { treatments { id isActive } }"#,
    ).await;

    // Assert — all returned treatments are active
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let treatments = data["treatments"].as_array().unwrap();
    for t in treatments {
        assert_eq!(t["isActive"], true);
    }
}

#[sqlx::test]
async fn test_treatments_query_includes_inactive_when_requested(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let t = create_treatment_gql(&schema, &ctx, "Inactive Proc", "Test", 1000).await;
    let vars = Variables::from_json(json!({
        "id": t["id"].as_str().unwrap(),
        "input": { "isActive": false }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
            updateTreatment(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Act — activeOnly = false
    let vars = Variables::from_json(json!({ "activeOnly": false }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Treatments($activeOnly: Boolean) {
            treatments(activeOnly: $activeOnly) { id isActive }
        }"#,
        vars,
    ).await;

    // Assert — includes inactive
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let treatments = data["treatments"].as_array().unwrap();
    let has_inactive = treatments.iter().any(|t| t["isActive"] == false);
    assert!(has_inactive, "Should include inactive treatments when activeOnly=false");
}

#[sqlx::test]
async fn test_treatment_query_by_id(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let t = create_treatment_gql(&schema, &ctx, "Whitening", "Cosmetic", 35000).await;
    let treatment_id = t["id"].as_str().unwrap();

    // Act
    let vars = Variables::from_json(json!({ "id": treatment_id }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Treatment($id: UUID!) {
            treatment(id: $id) { name category basePriceCents }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["treatment"]["name"], "Whitening");
    assert_eq!(data["treatment"]["category"], "Cosmetic");
    assert_eq!(data["treatment"]["basePriceCents"], 35000);
}

#[sqlx::test]
async fn test_treatment_query_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Treatment($id: UUID!) { treatment(id: $id) { id } }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

#[sqlx::test]
async fn test_treatments_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { treatments { id } }"#).await;
    assert_unauthorized(&resp);
}
