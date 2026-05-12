#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_audit_logged,
    seed_user_with_email, KNOWN_HASH,
};
use async_graphql::Variables;
use serde_json::json;
use sha2::{Sha256, Digest};
use sqlx::PgPool;
use uuid::Uuid;

// ── Login tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_login_success(pool: PgPool) {
    // Arrange
    seed_user_with_email(&pool, "login-ok@test.local", "dentist").await;
    let schema = test_schema(pool.clone());
    let ctx = anon_context();

    // Act
    let query = r#"
        mutation Login($input: LoginInput!) {
            login(input: $input) { token user { email role } }
        }
    "#;
    let vars = Variables::from_json(json!({
        "input": { "email": "login-ok@test.local", "password": "ChangeMe123!" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — returns token and user
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert!(!data["login"]["token"].as_str().unwrap().is_empty());
    assert_eq!(data["login"]["user"]["email"], "login-ok@test.local");
    assert_eq!(data["login"]["user"]["role"], "dentist");

    // Assert — successful attempt recorded in DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM login_attempts WHERE email = 'login-ok@test.local' AND succeeded = true"
    )
    .fetch_one(&pool)
    .await
    .unwrap()
    .unwrap_or(0);
    assert_eq!(count, 1);

    // Assert — audit: login logged
    assert_audit_logged(&pool, "session", "login").await;
}

#[sqlx::test]
async fn test_login_wrong_password(pool: PgPool) {
    // Arrange
    seed_user_with_email(&pool, "wrong-pw@test.local", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = anon_context();

    // Act
    let query = r#"
        mutation Login($input: LoginInput!) {
            login(input: $input) { token }
        }
    "#;
    let vars = Variables::from_json(json!({
        "input": { "email": "wrong-pw@test.local", "password": "WrongPassword!" }
    }));
    let resp = execute_with_vars(&schema, &ctx, query, vars).await;

    // Assert — UNAUTHORIZED error
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));

    // Assert — failed attempt recorded
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM login_attempts WHERE email = 'wrong-pw@test.local' AND succeeded = false"
    )
    .fetch_one(&pool)
    .await
    .unwrap()
    .unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_login_nonexistent_email(pool: PgPool) {
    // Arrange — no user seeded
    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act
    let vars = Variables::from_json(json!({
        "input": { "email": "ghost@test.local", "password": "anything" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation Login($input: LoginInput!) { login(input: $input) { token } }"#,
        vars,
    ).await;

    // Assert — same UNAUTHORIZED (no email enumeration)
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

#[sqlx::test]
async fn test_login_rate_limiting(pool: PgPool) {
    // Arrange — seed user and 5 failed attempts (the configured max)
    seed_user_with_email(&pool, "locked@test.local", "staff").await;
    for _ in 0..5 {
        sqlx::query!(
            "INSERT INTO login_attempts (id, email, succeeded) VALUES ($1, 'locked@test.local', false)",
            Uuid::new_v4(),
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act — 6th attempt should be blocked
    let vars = Variables::from_json(json!({
        "input": { "email": "locked@test.local", "password": "ChangeMe123!" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation Login($input: LoginInput!) { login(input: $input) { token } }"#,
        vars,
    ).await;

    // Assert — locked out even with correct password
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
    assert!(resp.errors[0].message.contains("Too many failed"));
}

// ── Me query tests ────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_me_returns_authenticated_user(pool: PgPool) {
    // Arrange
    let user_id = seed_user_with_email(&pool, "me@test.local", "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Test User", "admin");

    // Act
    let resp = execute(&schema, &ctx, "query { me { id email role } }").await;

    // Assert
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["me"]["email"], "me@test.local");
    assert_eq!(data["me"]["role"], "admin");
}

#[sqlx::test]
async fn test_me_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, "query { me { id } }").await;
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

// ── Invite tests ──────────────────────────────────────────────────────────────

/// Task 54: test_invite_user_success
/// - No tempPassword in input
/// - Mutation returns InvitePayload { user { ... }, inviteLink }
/// - Verify invite_token_hash is stored (not invite_token)
/// - Verify inviteLink is returned
/// - Verify invited_by_user_id is set
#[sqlx::test]
async fn test_invite_user_success(pool: PgPool) {
    // Arrange
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(owner_id, "Owner", "owner");

    // Act — no tempPassword field
    let vars = Variables::from_json(json!({
        "input": {
            "firstName": "New", "lastName": "Dentist",
            "email": "newdentist@test.local", "role": "dentist"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation InviteUser($input: InviteUserInput!) {
            inviteUser(input: $input) {
                user { id email role mustChangePassword }
                inviteLink
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let payload = &data["inviteUser"];
    assert_eq!(payload["user"]["email"], "newdentist@test.local");
    assert_eq!(payload["user"]["role"], "dentist");
    assert_eq!(payload["user"]["mustChangePassword"], true);

    // Assert — inviteLink is returned and contains a token
    let invite_link = payload["inviteLink"].as_str().unwrap();
    assert!(invite_link.starts_with("http://localhost:5173/accept-invite?token="), "inviteLink should be a valid URL");
    let raw_token = invite_link.split("token=").nth(1).unwrap();
    assert_eq!(raw_token.len(), 64, "Raw token should be 64 hex chars (32 bytes)");

    // Assert — DB: invite_token_hash is stored (SHA-256 of raw token)
    let row = sqlx::query!(
        "SELECT invite_token_hash, must_change_password, invited_by_user_id FROM users WHERE email = 'newdentist@test.local'"
    ).fetch_one(&pool).await.unwrap();
    assert!(row.invite_token_hash.is_some(), "invite_token_hash should be set");

    // Verify the stored hash matches SHA-256 of the raw token
    let expected_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));
    assert_eq!(row.invite_token_hash.unwrap(), expected_hash, "Stored hash should be SHA-256 of raw token");

    assert!(row.must_change_password, "must_change_password should be true");

    // Assert — invited_by_user_id is set to the owner
    assert_eq!(row.invited_by_user_id.unwrap(), owner_id, "invited_by_user_id should be the owner");

    // Assert — audit
    assert_audit_logged(&pool, "user", "invited").await;
}

/// Task 55: test_invite_user_requires_admin — staff cannot invite
#[sqlx::test]
async fn test_invite_user_requires_admin(pool: PgPool) {
    // Arrange — staff cannot invite
    let staff_id = seed_user_with_email(&pool, "staff@test.local", "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff User", "staff");

    // Act — no tempPassword
    let vars = Variables::from_json(json!({
        "input": {
            "firstName": "New", "lastName": "User",
            "email": "new@test.local", "role": "staff"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation InviteUser($input: InviteUserInput!) {
            inviteUser(input: $input) { user { id } inviteLink }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

/// Task 55: test_invite_admin_requires_owner — admin cannot invite another admin
#[sqlx::test]
async fn test_invite_admin_requires_owner(pool: PgPool) {
    // Arrange — admin cannot invite another admin
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — no tempPassword
    let vars = Variables::from_json(json!({
        "input": {
            "firstName": "New", "lastName": "Admin",
            "email": "newadmin@test.local", "role": "admin"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation InviteUser($input: InviteUserInput!) {
            inviteUser(input: $input) { user { id } inviteLink }
        }"#,
        vars,
    ).await;

    // Assert — only owner can invite admin
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

/// Task 56: test_invite_duplicate_email_returns_conflict
#[sqlx::test]
async fn test_invite_duplicate_email_returns_conflict(pool: PgPool) {
    // Arrange
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    seed_user_with_email(&pool, "existing@test.local", "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(owner_id, "Owner", "owner");

    // Act — no tempPassword
    let vars = Variables::from_json(json!({
        "input": {
            "firstName": "Dup", "lastName": "User",
            "email": "existing@test.local", "role": "staff"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation InviteUser($input: InviteUserInput!) {
            inviteUser(input: $input) { user { id } inviteLink }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("CONFLICT"));
}

// ── Change password tests ─────────────────────────────────────────────────────

#[sqlx::test]
async fn test_change_password_wrong_current(pool: PgPool) {
    // Arrange
    let user_id = seed_user_with_email(&pool, "chpw@test.local", "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "currentPassword": "WrongCurrent!", "newPassword": "NewPass123!!" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation ChangePassword($input: ChangePasswordInput!) { changePassword(input: $input) }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

#[sqlx::test]
async fn test_change_password_success_sets_password_changed_at(pool: PgPool) {
    // Arrange
    let user_id = seed_user_with_email(&pool, "chpw-ok@test.local", "dentist").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(user_id, "Test User", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "currentPassword": "ChangeMe123!", "newPassword": "NewSecure456!" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation ChangePassword($input: ChangePasswordInput!) { changePassword(input: $input) }"#,
        vars,
    ).await;

    // Assert — mutation succeeds
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);

    // Assert — password_changed_at is now set (session invalidation)
    let changed_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar!(
        "SELECT password_changed_at FROM users WHERE id = $1",
        user_id
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(changed_at.is_some(), "password_changed_at should be set after change");

    // Assert — audit
    assert_audit_logged(&pool, "user", "password_changed").await;
}

// ── Accept invite tests ───────────────────────────────────────────────────────

/// Task 57: Updated helper — invites a user via GraphQL and extracts the raw token
/// from the inviteLink URL. Returns (user_id, raw_token).
async fn invite_and_get_token(
    _pool: &PgPool,
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    email: &str,
    role: &str,
) -> (Uuid, String) {
    let vars = Variables::from_json(json!({
        "input": {
            "firstName": "Invited", "lastName": "User",
            "email": email, "role": role
        }
    }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation InviteUser($input: InviteUserInput!) {
            inviteUser(input: $input) { user { id } inviteLink }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Invite failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let user_id = Uuid::parse_str(
        data["inviteUser"]["user"]["id"].as_str().unwrap()
    ).unwrap();

    // Extract raw token from inviteLink URL query param
    let invite_link = data["inviteUser"]["inviteLink"].as_str().unwrap();
    let raw_token = invite_link.split("token=").nth(1)
        .expect("inviteLink should contain token= query param")
        .to_string();

    (user_id, raw_token)
}

/// Task 57: test_accept_invite_success
/// - Uses updated invite_and_get_token helper (no tempPassword, extracts token from inviteLink)
/// - Verifies invite_token_hash is NULL after accept
/// - Verifies invite_accepted_at is set
#[sqlx::test]
async fn test_accept_invite_success(pool: PgPool) {
    // Arrange — invite a dentist, then accept with a new password
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (user_id, raw_token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "newdoc@test.local", "dentist"
    ).await;

    // Act — accept the invite (no auth needed — token is the credential)
    let anon = anon_context();
    let vars = Variables::from_json(json!({
        "token": raw_token,
        "newPassword": "MySecurePassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &anon,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) {
                token user { id email role mustChangePassword }
            }
        }"#,
        vars,
    ).await;

    // Assert — response: returns JWT + user
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let payload = &data["acceptInvite"];
    assert!(!payload["token"].as_str().unwrap().is_empty(), "Should return a JWT");
    assert_eq!(payload["user"]["email"], "newdoc@test.local");
    assert_eq!(payload["user"]["role"], "dentist");

    // Assert — DB: invite_token_hash cleared (NULL)
    let db_hash: Option<String> = sqlx::query_scalar!(
        "SELECT invite_token_hash FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(db_hash.is_none(), "invite_token_hash should be NULL after accept");

    // Assert — DB: invite_accepted_at is set
    let accepted_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar!(
        "SELECT invite_accepted_at FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(accepted_at.is_some(), "invite_accepted_at should be set after accept");

    // Assert — DB: password_changed_at set (session invalidation)
    let changed_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar!(
        "SELECT password_changed_at FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(changed_at.is_some(), "password_changed_at should be set");

    // Assert — DB: must_change_password = false
    let must_change: bool = sqlx::query_scalar!(
        "SELECT must_change_password FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(!must_change);
}

/// Task 58: test_accept_invite_expired_token
/// - Insert user with invite_token_hash (SHA-256 hash) instead of invite_token
/// - The raw token provided to acceptInvite must hash to the stored hash
#[sqlx::test]
async fn test_accept_invite_expired_token(pool: PgPool) {
    // Arrange — create user with an expired invite token using hash-based storage
    let user_id = Uuid::new_v4();
    let raw_token = hex::encode([0u8; 32]);
    let token_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));
    let expired = chrono::Utc::now() - chrono::Duration::hours(49); // past 48h default

    sqlx::query!(
        r#"INSERT INTO users (id, first_name, last_name, email, password_hash, role,
                              invite_token_hash, invite_expires_at, must_change_password)
           VALUES ($1, 'Expired', 'User', 'expired@test.local', $2, 'staff', $3, $4, true)"#,
        user_id, KNOWN_HASH, token_hash, expired,
    ).execute(&pool).await.unwrap();

    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act — provide the raw token; backend will SHA-256 hash it for lookup
    let vars = Variables::from_json(json!({
        "token": raw_token,
        "newPassword": "NewPassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) { token }
        }"#,
        vars,
    ).await;

    // Assert — expired → generic UNAUTHORIZED
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

/// Task 59: test_accept_invite_reused_token — accept once, then try again → UNAUTHORIZED
#[sqlx::test]
async fn test_accept_invite_reused_token(pool: PgPool) {
    // Arrange — invite and accept once
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (_user_id, raw_token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "used@test.local", "staff"
    ).await;

    // Accept the first time
    let anon = anon_context();
    let vars = Variables::from_json(json!({
        "token": raw_token.clone(),
        "newPassword": "FirstPassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &anon,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) { token }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "First accept should succeed");

    // Act — try to accept again with the same raw token
    let vars = Variables::from_json(json!({
        "token": raw_token,
        "newPassword": "SecondPassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &anon,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) { token }
        }"#,
        vars,
    ).await;

    // Assert — token was cleared after first accept, so lookup fails
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

/// Task 60: test_accept_invite_invalid_token — random token → UNAUTHORIZED
#[sqlx::test]
async fn test_accept_invite_invalid_token(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    // Act — random token that doesn't exist
    let vars = Variables::from_json(json!({
        "token": Uuid::new_v4().to_string(),
        "newPassword": "SomePassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) { token }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

/// Task 61: test_accept_invite_disabled_user
/// Create invited user, deactivate them, attempt accept → UNAUTHORIZED
#[sqlx::test]
async fn test_accept_invite_disabled_user(pool: PgPool) {
    // Arrange — invite a user, then deactivate them
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (user_id, raw_token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "disabled@test.local", "staff"
    ).await;

    // Deactivate the user directly in DB
    sqlx::query!("UPDATE users SET is_active = false WHERE id = $1", user_id)
        .execute(&pool)
        .await
        .unwrap();

    // Act — attempt to accept invite for disabled user
    let anon = anon_context();
    let vars = Variables::from_json(json!({
        "token": raw_token,
        "newPassword": "SecurePassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &anon,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) { token }
        }"#,
        vars,
    ).await;

    // Assert — disabled user cannot accept → generic UNAUTHORIZED
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
}

/// Task 62: test_login_blocked_for_invited_user
/// Create invite, attempt login → UNAUTHORIZED with "accept invitation" message
#[sqlx::test]
async fn test_login_blocked_for_invited_user(pool: PgPool) {
    // Arrange — invite a user (they have invite_token_hash set, pending invite)
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (_user_id, _raw_token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "pending@test.local", "dentist"
    ).await;

    // Act — attempt to login as the invited user (any password)
    let anon = anon_context();
    let vars = Variables::from_json(json!({
        "input": { "email": "pending@test.local", "password": "AnyPassword123!" }
    }));
    let resp = execute_with_vars(
        &schema, &anon,
        r#"mutation Login($input: LoginInput!) {
            login(input: $input) { token }
        }"#,
        vars,
    ).await;

    // Assert — UNAUTHORIZED with "accept invitation" message
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));
    assert!(
        resp.errors[0].message.to_lowercase().contains("accept")
            && resp.errors[0].message.to_lowercase().contains("invitation"),
        "Error should mention accepting invitation, got: {}",
        resp.errors[0].message
    );
}

// ── Resend invite tests ───────────────────────────────────────────────────────

/// Task 63: test_resend_invite_success
/// Invite user, resend → new hash stored, old hash gone, new inviteLink returned
#[sqlx::test]
async fn test_resend_invite_success(pool: PgPool) {
    // Arrange — invite a user
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (user_id, _original_token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "resend@test.local", "staff"
    ).await;

    // Capture the original hash
    let original_hash: Option<String> = sqlx::query_scalar!(
        "SELECT invite_token_hash FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(original_hash.is_some(), "Original hash should exist");

    // Act — resend the invite
    let vars = Variables::from_json(json!({ "userId": user_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &owner_ctx,
        r#"mutation ResendInvite($userId: UUID!) {
            resendInvite(userId: $userId) {
                user { id email }
                inviteLink
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let payload = &data["resendInvite"];
    assert_eq!(payload["user"]["email"], "resend@test.local");

    // Assert — new inviteLink returned
    let new_invite_link = payload["inviteLink"].as_str().unwrap();
    assert!(new_invite_link.contains("token="), "New inviteLink should contain token");
    let new_raw_token = new_invite_link.split("token=").nth(1).unwrap();

    // Assert — DB: new hash stored, different from original
    let new_hash: Option<String> = sqlx::query_scalar!(
        "SELECT invite_token_hash FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(new_hash.is_some(), "New hash should exist");
    assert_ne!(new_hash, original_hash, "New hash should differ from original");

    // Assert — new hash matches SHA-256 of new raw token
    let expected_hash = hex::encode(Sha256::digest(new_raw_token.as_bytes()));
    assert_eq!(new_hash.unwrap(), expected_hash, "Stored hash should match SHA-256 of new token");

    // Assert — audit
    assert_audit_logged(&pool, "user", "invite_resent").await;
}

/// Task 64: test_resend_invite_requires_admin — staff cannot resend
#[sqlx::test]
async fn test_resend_invite_requires_admin(pool: PgPool) {
    // Arrange — invite a user as owner, then try to resend as staff
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let staff_id = seed_user_with_email(&pool, "staff@test.local", "staff").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (user_id, _token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "target@test.local", "dentist"
    ).await;

    // Act — staff tries to resend
    let staff_ctx = auth_context(staff_id, "Staff User", "staff");
    let vars = Variables::from_json(json!({ "userId": user_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &staff_ctx,
        r#"mutation ResendInvite($userId: UUID!) {
            resendInvite(userId: $userId) { user { id } inviteLink }
        }"#,
        vars,
    ).await;

    // Assert — FORBIDDEN
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── Revoke invite tests ──────────────────────────────────────────────────────

/// Task 65: test_revoke_invite_success
/// Invite user, revoke → hash cleared, user deactivated
#[sqlx::test]
async fn test_revoke_invite_success(pool: PgPool) {
    // Arrange — invite a user
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (user_id, _token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "revoke@test.local", "staff"
    ).await;

    // Act — revoke the invite
    let vars = Variables::from_json(json!({ "userId": user_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &owner_ctx,
        r#"mutation RevokeInvite($userId: UUID!) {
            revokeInvite(userId: $userId)
        }"#,
        vars,
    ).await;

    // Assert — response: returns true
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["revokeInvite"], true);

    // Assert — DB: invite_token_hash cleared
    let hash: Option<String> = sqlx::query_scalar!(
        "SELECT invite_token_hash FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(hash.is_none(), "invite_token_hash should be NULL after revoke");

    // Assert — DB: user deactivated
    let is_active: bool = sqlx::query_scalar!(
        "SELECT is_active FROM users WHERE id = $1", user_id
    ).fetch_one(&pool).await.unwrap();
    assert!(!is_active, "User should be deactivated after revoke");

    // Assert — audit
    assert_audit_logged(&pool, "user", "invite_revoked").await;
}

/// Task 66: test_revoke_accepted_invite_fails
/// Invite user, accept invite, then try to revoke → BAD_REQUEST
#[sqlx::test]
async fn test_revoke_accepted_invite_fails(pool: PgPool) {
    // Arrange — invite and accept
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let owner_ctx = auth_context(owner_id, "Owner", "owner");

    let (user_id, raw_token) = invite_and_get_token(
        &pool, &schema, &owner_ctx, "accepted@test.local", "dentist"
    ).await;

    // Accept the invite
    let anon = anon_context();
    let vars = Variables::from_json(json!({
        "token": raw_token,
        "newPassword": "SecurePassword123!"
    }));
    let resp = execute_with_vars(
        &schema, &anon,
        r#"mutation AcceptInvite($token: String!, $newPassword: String!) {
            acceptInvite(token: $token, newPassword: $newPassword) { token }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Accept should succeed: {:?}", resp.errors);

    // Act — try to revoke the already-accepted invite
    let vars = Variables::from_json(json!({ "userId": user_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &owner_ctx,
        r#"mutation RevokeInvite($userId: UUID!) {
            revokeInvite(userId: $userId)
        }"#,
        vars,
    ).await;

    // Assert — BAD_REQUEST (cannot revoke already-accepted invite)
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

/// Task 67: test_invite_token_not_in_user_type
/// Query `me` or `users` and verify the response does NOT contain inviteTokenHash field
#[sqlx::test]
async fn test_invite_token_not_in_user_type(pool: PgPool) {
    // Arrange
    let admin_id = seed_user_with_email(&pool, "admin@test.local", "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — try to query inviteTokenHash on the me query (should fail at schema level)
    let resp = execute(
        &schema, &ctx,
        r#"query { me { id email inviteTokenHash } }"#,
    ).await;

    // Assert — GraphQL should reject the field as it doesn't exist on User type
    assert!(
        !resp.errors.is_empty(),
        "Querying inviteTokenHash should produce a schema error"
    );
    // The error should be about the field not existing
    let err_msg = &resp.errors[0].message;
    assert!(
        err_msg.contains("inviteTokenHash") || err_msg.contains("Unknown field"),
        "Error should mention the unknown field, got: {}",
        err_msg
    );
}
