#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_audit_logged,
    seed_user,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── createBranch tests ────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_create_branch_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "name": "Downtown Branch",
            "address": "456 Rizal Ave, Makati",
            "phone": "+639009876543",
            "email": "downtown@clinic.ph"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateBranch($input: CreateBranchInput!) {
            createBranch(input: $input) {
                id name address phone email isActive
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let b = &data["createBranch"];
    assert_eq!(b["name"], "Downtown Branch");
    assert_eq!(b["address"], "456 Rizal Ave, Makati");
    assert_eq!(b["phone"], "+639009876543");
    assert_eq!(b["email"], "downtown@clinic.ph");
    assert_eq!(b["isActive"], true); // default

    // Assert — DB: persisted
    let branch_id = Uuid::parse_str(b["id"].as_str().unwrap()).unwrap();
    let db = sqlx::query!(
        "SELECT name, address, phone, is_active FROM branches WHERE id = $1",
        branch_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.name, "Downtown Branch");
    assert_eq!(db.address.as_deref(), Some("456 Rizal Ave, Makati"));
    assert!(db.is_active);

    // Assert — audit logged
    assert_audit_logged(&pool, "branch", "created").await;
}

#[sqlx::test]
async fn test_create_branch_minimal_fields(pool: PgPool) {
    // Arrange — only name required
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "name": "Satellite Office" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateBranch($input: CreateBranchInput!) {
            createBranch(input: $input) { name address phone email isActive }
        }"#,
        vars,
    ).await;

    // Assert — nulls for optional fields, active by default
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let b = &data["createBranch"];
    assert_eq!(b["name"], "Satellite Office");
    assert!(b["address"].is_null());
    assert!(b["phone"].is_null());
    assert!(b["email"].is_null());
    assert_eq!(b["isActive"], true);
}

#[sqlx::test]
async fn test_create_branch_requires_admin(pool: PgPool) {
    let dentist_id = seed_user(&pool, "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dentist", "dentist");

    let vars = Variables::from_json(json!({
        "input": { "name": "Unauthorized Branch" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateBranch($input: CreateBranchInput!) {
            createBranch(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_create_branch_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": { "name": "Anon Branch" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateBranch($input: CreateBranchInput!) {
            createBranch(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

// ── updateBranch tests ────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_branch_coalesce_name(pool: PgPool) {
    // Arrange — create branch, then update only address
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": { "name": "Original Name", "phone": "+639001111111" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateBranch($input: CreateBranchInput!) {
            createBranch(input: $input) { id }
        }"#,
        vars,
    ).await;
    let branch_id = resp.data.into_json().unwrap()["createBranch"]["id"]
        .as_str().unwrap().to_string();

    // Act — update only address (name null = COALESCE keeps existing)
    let vars = Variables::from_json(json!({
        "id": branch_id,
        "input": { "address": "789 New Street" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateBranch($id: UUID!, $input: UpdateBranchInput!) {
            updateBranch(id: $id, input: $input) { name address phone isActive }
        }"#,
        vars,
    ).await;

    // Assert — name preserved, address updated, phone cleared (set directly, not COALESCE)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let b = &data["updateBranch"];
    assert_eq!(b["name"], "Original Name");     // preserved (COALESCE)
    assert_eq!(b["address"], "789 New Street");  // updated
    // phone is set directly (not COALESCE) — null input clears it
    assert!(b["phone"].is_null());

    // Assert — DB
    let db_name: String = sqlx::query_scalar!(
        "SELECT name FROM branches WHERE id = $1",
        Uuid::parse_str(&branch_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_name, "Original Name");
}

#[sqlx::test]
async fn test_update_branch_deactivate(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": { "name": "Closing Branch" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateBranch($input: CreateBranchInput!) {
            createBranch(input: $input) { id }
        }"#,
        vars,
    ).await;
    let branch_id = resp.data.into_json().unwrap()["createBranch"]["id"]
        .as_str().unwrap().to_string();

    // Act — deactivate
    let vars = Variables::from_json(json!({
        "id": branch_id,
        "input": { "isActive": false }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateBranch($id: UUID!, $input: UpdateBranchInput!) {
            updateBranch(id: $id, input: $input) { isActive }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateBranch"]["isActive"], false);

    // Assert — DB
    let db_active: bool = sqlx::query_scalar!(
        "SELECT is_active FROM branches WHERE id = $1",
        Uuid::parse_str(&branch_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(!db_active);

    // Assert — audit logged
    assert_audit_logged(&pool, "branch", "updated").await;
}

#[sqlx::test]
async fn test_update_branch_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "name": "Hacked" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateBranch($id: UUID!, $input: UpdateBranchInput!) {
            updateBranch(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_update_nonexistent_branch_returns_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "name": "Ghost" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateBranch($id: UUID!, $input: UpdateBranchInput!) {
            updateBranch(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_branches_query_returns_seed_branch(pool: PgPool) {
    // Arrange — seed migration creates "Main Branch"
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { branches { id name isActive } }"#,
    ).await;

    // Assert — at least the seed branch
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let branches = data["branches"].as_array().unwrap();
    assert!(!branches.is_empty());
    let main = branches.iter().find(|b| b["name"] == "Main Branch");
    assert!(main.is_some(), "Seed branch 'Main Branch' should exist");
    assert_eq!(main.unwrap()["isActive"], true);
}

#[sqlx::test]
async fn test_branches_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { branches { id } }"#).await;
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

#[sqlx::test]
async fn test_branch_query_not_found(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Branch($id: UUID!) { branch(id: $id) { id } }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}
