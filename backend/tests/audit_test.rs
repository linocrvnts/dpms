#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized,
    seed_user_with_email, KNOWN_HASH,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Seed audit log entries directly (domain-specific helper).
async fn seed_audit_entry(
    pool: &PgPool,
    user_name: &str,
    action: &str,
    resource_type: &str,
    resource_name: Option<&str>,
    details: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO audit_logs (id, user_name, action, resource_type, resource_name, details)
         VALUES ($1, $2, $3::audit_action, $4, $5, $6)")
        .bind(Uuid::new_v4())
        .bind(user_name)
        .bind(action)
        .bind(resource_type)
        .bind(resource_name)
        .bind(details)
        .execute(pool).await.unwrap();
}

/// Seed an old audit entry with a specific created_at timestamp.
async fn seed_old_audit_entry(pool: &PgPool, years_ago: i32) {
    sqlx::query(
        "INSERT INTO audit_logs (id, user_name, action, resource_type, details, created_at)
         VALUES ($1, 'Old User', 'created'::audit_action, 'test',
                 'Old entry', NOW() - ($2 || ' years')::interval)")
        .bind(Uuid::new_v4())
        .bind(years_ago)
        .execute(pool).await.unwrap();
}

// ── audit() helper tests ──────────────────────────────────────────────────────

#[sqlx::test]
async fn test_audit_helper_writes_entry(pool: PgPool) {
    // Arrange
    let user_id = seed_user_with_email(&pool, "auditor@test.local", "admin").await;

    // Act — call the audit helper directly
    let result = cervantiq_backend::domains::audit::log::audit_full(
        &pool,
        Some(user_id),
        Some("Test User"),
        "created",
        "invoice",
        Some("inv-123"),
        Some("INV-20250101-0001"),
        Some("Generated from 2 treatment records"),
        None,
        Some("127.0.0.1"),
        Some("test-agent"),
    ).await;

    // Assert — helper succeeds
    assert!(result.is_ok());

    // Assert — DB: entry persisted with correct fields
    let row = sqlx::query!(
        r#"SELECT user_name, action::text AS "action!", resource_type,
                  resource_id, resource_name, details
           FROM audit_logs
           WHERE resource_type = 'invoice' AND resource_id = 'inv-123'"#
    ).fetch_one(&pool).await.unwrap();

    assert_eq!(row.user_name.as_deref(), Some("Test User"));
    assert_eq!(row.action, "created");
    assert_eq!(row.resource_type, "invoice");
    assert_eq!(row.resource_name.as_deref(), Some("INV-20250101-0001"));
    assert!(row.details.unwrap().contains("2 treatment records"));
}

#[sqlx::test]
async fn test_audit_helper_works_without_user(pool: PgPool) {
    // Act — anonymous audit entry (e.g. failed login)
    let result = cervantiq_backend::domains::audit::log::audit_full(
        &pool,
        None,
        None,
        "login",
        "session",
        None,
        None,
        Some("Failed login attempt"),
        None,
        None,
        None,
    ).await;

    // Assert
    assert!(result.is_ok());

    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = 'session' AND action = 'login'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

// ── auditLogs query tests ─────────────────────────────────────────────────────

#[sqlx::test]
async fn test_audit_logs_query_returns_paginated_results(pool: PgPool) {
    // Arrange — seed 3 entries
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_audit_entry(&pool, "Admin", "created", "patient", Some("Jane Doe"), None).await;
    seed_audit_entry(&pool, "Admin", "updated", "invoice", Some("INV-001"), None).await;
    seed_audit_entry(&pool, "Admin", "accessed", "appointment", Some("John Smith"), None).await;

    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — query with pageSize=2
    let vars = Variables::from_json(json!({ "pageSize": 2 }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AuditLogs($pageSize: Int) {
            auditLogs(pageSize: $pageSize) {
                total page pageSize
                items { action resourceType resourceName }
            }
        }"#,
        vars,
    ).await;

    // Assert — 2 items returned, total >= 3
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let page = &data["auditLogs"];
    assert_eq!(page["pageSize"], 2);
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    assert!(page["total"].as_i64().unwrap() >= 3);
}

#[sqlx::test]
async fn test_audit_logs_query_filters_by_action(pool: PgPool) {
    // Arrange
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_audit_entry(&pool, "Admin", "created", "patient", None, None).await;
    seed_audit_entry(&pool, "Admin", "accessed", "patient", None, None).await;
    seed_audit_entry(&pool, "Admin", "accessed", "appointment", None, None).await;

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — filter by action=ACCESSED
    let vars = Variables::from_json(json!({ "action": "ACCESSED" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AuditLogs($action: AuditAction) {
            auditLogs(action: $action) {
                total items { action resourceType }
            }
        }"#,
        vars,
    ).await;

    // Assert — only "accessed" entries
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["auditLogs"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["action"], "ACCESSED");
    }
}

#[sqlx::test]
async fn test_audit_logs_query_filters_by_resource_type(pool: PgPool) {
    // Arrange
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_audit_entry(&pool, "Admin", "created", "invoice", Some("INV-001"), None).await;
    seed_audit_entry(&pool, "Admin", "created", "patient", Some("Jane"), None).await;

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({ "resourceType": "invoice" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AuditLogs($resourceType: String) {
            auditLogs(resourceType: $resourceType) {
                total items { resourceType resourceName }
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let items = data["auditLogs"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["resourceType"], "invoice");
    assert_eq!(items[0]["resourceName"], "INV-001");
}

#[sqlx::test]
async fn test_audit_logs_query_search_matches_details(pool: PgPool) {
    // Arrange
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_audit_entry(&pool, "Admin", "created", "invoice", None, Some("Payment ₱500.00")).await;
    seed_audit_entry(&pool, "Admin", "updated", "patient", None, Some("Changed address")).await;

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — search for "payment"
    let vars = Variables::from_json(json!({ "search": "payment" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AuditLogs($search: String) {
            auditLogs(search: $search) {
                total items { details }
            }
        }"#,
        vars,
    ).await;

    // Assert — only the payment entry matches
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let items = data["auditLogs"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert!(items[0]["details"].as_str().unwrap().contains("Payment"));
}

#[sqlx::test]
async fn test_audit_logs_query_requires_admin(pool: PgPool) {
    // Arrange — dentist cannot view audit logs
    let dentist_id = seed_user_with_email(&pool, "dentist@test.local", "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Dentist", "dentist");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { auditLogs { total items { id } } }"#,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_audit_logs_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(
        &schema, &ctx,
        r#"query { auditLogs { total } }"#,
    ).await;

    assert_unauthorized(&resp);
}

// ── purgeOldAuditLogs tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_purge_old_audit_logs_deletes_expired_entries(pool: PgPool) {
    // Arrange — seed entries: one 7 years old (past 6-year retention), one recent
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_old_audit_entry(&pool, 7).await;  // 7 years ago — should be purged
    seed_audit_entry(&pool, "Admin", "created", "recent", None, Some("Fresh entry")).await;

    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Count before purge
    let before: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM audit_logs")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(before >= 2);

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"mutation { purgeOldAuditLogs }"#,
    ).await;

    // Assert — mutation returns count of deleted rows
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let deleted = data["purgeOldAuditLogs"].as_i64().unwrap();
    assert!(deleted >= 1, "Should have purged at least the 7-year-old entry");

    // Assert — DB: old entry gone, recent entry still exists
    let after: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM audit_logs")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(after < before, "Total count should decrease after purge");

    let recent_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM audit_logs WHERE details = 'Fresh entry')"
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(recent_exists, "Recent entries should survive the purge");
}

#[sqlx::test]
async fn test_purge_old_audit_logs_requires_admin(pool: PgPool) {
    let staff_id = seed_user_with_email(&pool, "staff@test.local", "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let resp = execute(
        &schema, &ctx,
        r#"mutation { purgeOldAuditLogs }"#,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_purge_returns_zero_when_nothing_to_delete(pool: PgPool) {
    // Arrange — no old entries, only seed data (all recent)
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"mutation { purgeOldAuditLogs }"#,
    ).await;

    // Assert — zero deleted
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["purgeOldAuditLogs"], 0);
}

// ── invite-related audit action decoding tests ────────────────────────────────

#[sqlx::test]
async fn test_audit_logs_decode_invite_actions(pool: PgPool) {
    // Arrange — seed entries with each invite-related action
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_audit_entry(&pool, "Admin", "invite_accepted", "user", Some("Jane Doe"), Some("Accepted invite and set password")).await;
    seed_audit_entry(&pool, "Admin", "invite_resent", "user", Some("John Smith"), Some("Resent invite email")).await;
    seed_audit_entry(&pool, "Admin", "invite_revoked", "user", Some("Bob Lee"), Some("Revoked pending invite")).await;

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — query without action filter to get all entries
    let vars = Variables::from_json(json!({ "resourceType": "user" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AuditLogs($resourceType: String) {
            auditLogs(resourceType: $resourceType) {
                total items { action resourceName details }
            }
        }"#,
        vars,
    ).await;

    // Assert — no errors (the decode that previously failed)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["auditLogs"]["items"].as_array().unwrap();
    assert!(items.len() >= 3, "Expected at least 3 invite-related entries, got {}", items.len());

    // Collect returned actions
    let actions: Vec<&str> = items.iter().map(|i| i["action"].as_str().unwrap()).collect();
    assert!(actions.contains(&"INVITE_ACCEPTED"), "Missing INVITE_ACCEPTED in {:?}", actions);
    assert!(actions.contains(&"INVITE_RESENT"), "Missing INVITE_RESENT in {:?}", actions);
    assert!(actions.contains(&"INVITE_REVOKED"), "Missing INVITE_REVOKED in {:?}", actions);
}

#[sqlx::test]
async fn test_audit_logs_filter_by_invite_accepted(pool: PgPool) {
    // Arrange
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    seed_audit_entry(&pool, "Admin", "invite_accepted", "user", Some("Jane Doe"), None).await;
    seed_audit_entry(&pool, "Admin", "created", "patient", Some("Other"), None).await;

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — filter by INVITE_ACCEPTED
    let vars = Variables::from_json(json!({ "action": "INVITE_ACCEPTED" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query AuditLogs($action: AuditAction) {
            auditLogs(action: $action) {
                total items { action resourceName }
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let items = data["auditLogs"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["action"], "INVITE_ACCEPTED");
    assert_eq!(items[0]["resourceName"], "Jane Doe");
}
