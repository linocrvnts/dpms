#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized,
    seed_user,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Seed a notification directly (domain-specific helper).
async fn seed_notification(pool: &PgPool, user_id: Option<Uuid>, title: &str, body: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO notifications (id, user_id, type, title, body, color, is_urgent, is_read)
         VALUES ($1, $2, 'general'::notification_type, $3, $4, 'blue', false, false)")
        .bind(id).bind(user_id).bind(title).bind(body)
        .execute(pool).await.unwrap();
    id
}

// ── create_notification helper tests ──────────────────────────────────────────

#[sqlx::test]
async fn test_create_notification_helper_targeted(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;

    // Act — call the helper directly
    let result = cervantiq_backend::domains::notifications::create::create_notification(
        &pool,
        Some(user_id),
        "appointment_reminder",
        "New appointment booked",
        "Jane Doe – Jan 7, 2025 at 10:00 AM",
        "blue",
        false,
    ).await;

    // Assert — helper succeeds
    assert!(result.is_ok());

    // Assert — DB: notification persisted for the user
    let row = sqlx::query!(
        r#"SELECT title, body, color, is_urgent, is_read
           FROM notifications WHERE user_id = $1"#,
        user_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(row.title, "New appointment booked");
    assert!(row.body.contains("Jane Doe"));
    assert_eq!(row.color, "blue");
    assert!(!row.is_urgent);
    assert!(!row.is_read);
}

#[sqlx::test]
async fn test_create_notification_helper_broadcast(pool: PgPool) {
    // Act — broadcast (user_id = None)
    let result = cervantiq_backend::domains::notifications::create::create_notification(
        &pool,
        None,
        "low_stock",
        "Low inventory alert",
        "Gloves – 3 Box remaining",
        "yellow",
        false,
    ).await;

    // Assert
    assert!(result.is_ok());

    // Assert — DB: notification with NULL user_id
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM notifications WHERE user_id IS NULL AND title = 'Low inventory alert'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

// ── notifications query tests ─────────────────────────────────────────────────

#[sqlx::test]
async fn test_notifications_query_returns_unread_for_user(pool: PgPool) {
    // Arrange — 2 unread for this user, 1 for another user
    let user_id = seed_user(&pool, "dentist").await;
    let other_id = seed_user(&pool, "staff").await;
    seed_notification(&pool, Some(user_id), "Your appointment", "Details").await;
    seed_notification(&pool, Some(user_id), "Reminder", "Follow up").await;
    seed_notification(&pool, Some(other_id), "Other user's notif", "Not visible").await;

    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { notifications { id title body } }"#,
    ).await;

    // Assert — only 2 for this user
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let notifs = data["notifications"].as_array().unwrap();
    assert_eq!(notifs.len(), 2);
}

#[sqlx::test]
async fn test_notifications_query_includes_broadcasts(pool: PgPool) {
    // Arrange — 1 targeted + 1 broadcast
    let user_id = seed_user(&pool, "dentist").await;
    seed_notification(&pool, Some(user_id), "Personal", "For you").await;
    seed_notification(&pool, None, "Broadcast", "For everyone").await;

    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { notifications { title } }"#,
    ).await;

    // Assert — both visible
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let notifs = data["notifications"].as_array().unwrap();
    assert_eq!(notifs.len(), 2);
    let titles: Vec<&str> = notifs.iter().map(|n| n["title"].as_str().unwrap()).collect();
    assert!(titles.contains(&"Personal"));
    assert!(titles.contains(&"Broadcast"));
}

#[sqlx::test]
async fn test_notifications_query_excludes_read(pool: PgPool) {
    // Arrange — 1 unread + 1 already read
    let user_id = seed_user(&pool, "dentist").await;
    seed_notification(&pool, Some(user_id), "Unread", "Visible").await;
    let read_id = seed_notification(&pool, Some(user_id), "Read", "Hidden").await;

    // Mark one as read
    sqlx::query!("UPDATE notifications SET is_read = true WHERE id = $1", read_id)
        .execute(&pool).await.unwrap();

    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { notifications { title } }"#,
    ).await;

    // Assert — only unread
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let notifs = data["notifications"].as_array().unwrap();
    assert_eq!(notifs.len(), 1);
    assert_eq!(notifs[0]["title"], "Unread");
}

#[sqlx::test]
async fn test_notifications_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { notifications { id } }"#).await;
    assert_unauthorized(&resp);
}

// ── dismissNotification tests ─────────────────────────────────────────────────

#[sqlx::test]
async fn test_dismiss_notification_marks_as_read(pool: PgPool) {
    // Arrange
    let user_id = seed_user(&pool, "dentist").await;
    let notif_id = seed_notification(&pool, Some(user_id), "Dismiss me", "Body").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let vars = Variables::from_json(json!({ "id": notif_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DismissNotification($id: UUID!) { dismissNotification(id: $id) }"#,
        vars,
    ).await;

    // Assert — mutation returns true
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["dismissNotification"], true);

    // Assert — DB: is_read = true
    let is_read: bool = sqlx::query_scalar!(
        "SELECT is_read FROM notifications WHERE id = $1", notif_id
    ).fetch_one(&pool).await.unwrap();
    assert!(is_read, "Notification should be marked as read");
}

#[sqlx::test]
async fn test_dismiss_notification_only_own_or_broadcast(pool: PgPool) {
    // Arrange — notification belongs to another user
    let user_id = seed_user(&pool, "dentist").await;
    let other_id = seed_user(&pool, "staff").await;
    let notif_id = seed_notification(&pool, Some(other_id), "Other's notif", "Body").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act — try to dismiss another user's notification
    let vars = Variables::from_json(json!({ "id": notif_id.to_string() }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation DismissNotification($id: UUID!) { dismissNotification(id: $id) }"#,
        vars,
    ).await;

    // Assert — DB: notification NOT marked as read (WHERE clause filters it out)
    let is_read: bool = sqlx::query_scalar!(
        "SELECT is_read FROM notifications WHERE id = $1", notif_id
    ).fetch_one(&pool).await.unwrap();
    assert!(!is_read, "Should not be able to dismiss another user's notification");
}

#[sqlx::test]
async fn test_dismiss_notification_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation DismissNotification($id: UUID!) { dismissNotification(id: $id) }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── dismissAllNotifications tests ─────────────────────────────────────────────

#[sqlx::test]
async fn test_dismiss_all_marks_own_and_broadcast_as_read(pool: PgPool) {
    // Arrange — 1 targeted + 1 broadcast + 1 for another user
    let user_id = seed_user(&pool, "dentist").await;
    let other_id = seed_user(&pool, "staff").await;
    let own_id = seed_notification(&pool, Some(user_id), "Mine", "Body").await;
    let broadcast_id = seed_notification(&pool, None, "Broadcast", "Body").await;
    let other_notif_id = seed_notification(&pool, Some(other_id), "Other's", "Body").await;

    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"mutation { dismissAllNotifications }"#,
    ).await;

    // Assert — mutation returns true
    assert!(resp.errors.is_empty());

    // Assert — DB: own and broadcast marked as read
    let own_read: bool = sqlx::query_scalar!(
        "SELECT is_read FROM notifications WHERE id = $1", own_id
    ).fetch_one(&pool).await.unwrap();
    assert!(own_read, "Own notification should be dismissed");

    let broadcast_read: bool = sqlx::query_scalar!(
        "SELECT is_read FROM notifications WHERE id = $1", broadcast_id
    ).fetch_one(&pool).await.unwrap();
    assert!(broadcast_read, "Broadcast notification should be dismissed");

    // Assert — DB: other user's notification NOT affected
    let other_read: bool = sqlx::query_scalar!(
        "SELECT is_read FROM notifications WHERE id = $1", other_notif_id
    ).fetch_one(&pool).await.unwrap();
    assert!(!other_read, "Other user's notification should not be affected");
}
