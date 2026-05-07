use async_graphql::{Context, Object};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::Utc;
use rand::RngCore;
use sha2::{Sha256, Digest};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

use super::jwt::create_token;
use super::model::{AuthPayload, ChangePasswordInput, ForgotPasswordInput, InvitePayload, InviteUserInput, LoginInput, ResetPasswordInput, UpdateProfileInput, User, UserRow};
use crate::config::Config;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

// ── Argon2id helpers ──────────────────────────────────────────────────────────
// Parameters tuned for Lambda:
//   m=4096 KiB  (4 MiB) — reduced from default 19 MiB to fit Lambda memory
//   t=3          iterations — compensates for lower memory cost
//   p=1          parallelism
//
// Still far above OWASP minimums (64 KiB / 1 iteration).
// On a 512 MB Lambda this uses <1% of available memory.

fn argon2_hash(password: &str) -> Result<String, AppError> {
    use argon2::Params;
    let params = Params::new(4096, 3, 1, None)
        .map_err(|e| AppError::Argon2(e.to_string()))?;
    let argon2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let salt = SaltString::generate(&mut OsRng);
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Argon2(e.to_string()))
}

/// Validate password length: min 12 chars, max 128 chars.
/// Returns user-friendly error messages.
fn validate_password(password: &str) -> AppResult<()> {
    if password.len() < 12 {
        return Err(AppError::BadRequest("Password must be at least 12 characters.".into()).extend());
    }
    if password.len() > 128 {
        return Err(AppError::BadRequest("Password must not exceed 128 characters.".into()).extend());
    }
    Ok(())
}

fn argon2_verify(password: &str, hash: &str) -> Result<bool, AppError> {
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Argon2(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[derive(Default)]
pub struct AuthMutation;

#[Object]
impl AuthMutation {
    /// Authenticate with email + password.
    ///
    /// Rate-limited: after LOGIN_MAX_ATTEMPTS failures within LOGIN_WINDOW_SECS,
    /// the account is temporarily locked out.
    ///
    /// Always returns `AuthPayload { token, user }` in the GraphQL body.
    ///
    /// - Local mode  (AUTH_COOKIE_MODE=false): frontend reads and stores the token.
    /// - Cookie mode (AUTH_COOKIE_MODE=true):  main.rs intercepts the response,
    ///   moves the token into a Set-Cookie header, and strips it from the body
    ///   before sending to the client. The frontend never sees the raw token.
    async fn login(&self, ctx: &Context<'_>, input: LoginInput) -> AppResult<AuthPayload> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool   = ctx.data_unchecked::<PgPool>();
        let config = ctx.data_unchecked::<Arc<Config>>();

        let email = input.email.to_lowercase();

        // ── Rate limiting ─────────────────────────────────────────────────────
        // Count failed attempts for this email within the rolling window.
        let window_start = Utc::now() - chrono::Duration::seconds(config.auth.login_window_secs);
        let failed_count: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM login_attempts
               WHERE email = $1
                 AND succeeded = false
                 AND created_at > $2"#,
            email,
            window_start,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        if failed_count >= config.auth.login_max_attempts {
            // Record this blocked attempt too (for audit visibility)
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), email, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;

            return Err(AppError::Unauthorized(
                "Too many failed login attempts. Please try again later.".into()
            ).extend());
        }

        // ── Fetch user ────────────────────────────────────────────────────────
        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users WHERE email = $1 AND is_active = true"#,
            email
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // ── Verify password ───────────────────────────────────────────────────
        // Always run Argon2 verify even if user not found (timing-safe).
        let dummy_hash = "$argon2id$v=19$m=19456,t=2,p=1$dummysaltdummysaltdummysa$dummyhashvaluedummyhashvaluedummyhashvalue";
        let (row, valid) = match row {
            Some(r) => {
                let ok = argon2_verify(&input.password, &r.password_hash)
                    .map_err(AppError::from)
                    .gql()?;
                (Some(r), ok)
            }
            None => {
                let _ = argon2_verify(&input.password, dummy_hash);
                (None, false)
            }
        };

        if !valid || row.is_none() {
            // Record failed attempt
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), email, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;

            return Err(AppError::Unauthorized("Invalid email or password".into()).extend());
        }

        let row = row.unwrap();

        // ── Reject invited users who haven't accepted yet ─────────────────────
        // This check is AFTER password verification to keep timing consistent.
        if row.invite_token_hash.is_some() {
            // Record failed attempt
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), email, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;

            return Err(AppError::Unauthorized(
                "Please accept your invitation first.".into()
            ).extend());
        }

        // ── Record successful attempt ─────────────────────────────────────────
        let _ = sqlx::query!(
            "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, true)",
            Uuid::new_v4(), row.email, app_ctx.ip_address.as_deref(),
        )
        .execute(pool)
        .await;

        let full_name = format!("{} {}", row.first_name, row.last_name);
        let token = create_token(row.id, &full_name, &row.role, &config.auth.jwt_secret, config.auth.jwt_expiry_secs)
            .gql()?;

        // Audit login — non-fatal
        let _ = audit(pool, Some(row.id), Some(&full_name), "login",
            "session", None, None, None, app_ctx).await;

        let cdn = &config.s3.cdn_domain;
        Ok(AuthPayload { token, user: row.into_user(cdn) })
    }

    /// Invite a new user. Creates the account with a placeholder password and
    /// a secure invite token (SHA-256 hashed). Returns `InvitePayload` with
    /// the raw token in the invite link (shown once to the admin).
    ///
    /// - Inviting an owner/admin: requires owner
    /// - Inviting dentist/staff:  requires admin or above
    async fn invite_user(&self, ctx: &Context<'_>, input: InviteUserInput) -> AppResult<InvitePayload> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let config  = ctx.data_unchecked::<Arc<Config>>();

        // Validate role value first
        const VALID_ROLES: &[&str] = &["owner", "admin", "dentist", "staff"];
        if !VALID_ROLES.contains(&input.role.as_str()) {
            return Err(AppError::BadRequest(
                format!("Invalid role '{}'. Must be one of: owner, admin, dentist, staff", input.role)
            ).extend());
        }

        // Only an owner can create another owner or admin
        let claims = match input.role.as_str() {
            "owner" | "admin" => app_ctx.require_owner().gql()?,
            _                 => app_ctx.require_role("admin").gql()?,
        };

        let pool = ctx.data_unchecked::<PgPool>();

        // Check for duplicate email
        let exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM users WHERE email = $1)",
            input.email.to_lowercase()
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(false);

        if exists {
            return Err(AppError::Conflict("Email already in use".into()).extend());
        }

        // ── Generate cryptographically secure invite token ────────────────────
        let mut token_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut token_bytes);
        let raw_token = hex::encode(token_bytes);

        // Store only the SHA-256 hash — raw token never persisted
        let token_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));

        // Placeholder password hash — user cannot log in with this
        let password_hash = argon2_hash(&Uuid::new_v4().to_string())
            .gql()?;

        let invite_expires = Utc::now() + chrono::Duration::seconds(config.auth.invite_expiry_secs);

        let caller_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        // ── Database transaction ──────────────────────────────────────────────
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        let row = sqlx::query_as!(
            UserRow,
            r#"INSERT INTO users
                 (id, first_name, last_name, email, password_hash, role,
                  invite_token_hash, invite_expires_at, invited_by_user_id,
                  must_change_password)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, true)
               RETURNING id, first_name, last_name, email, password_hash,
                         role, is_active, created_at, updated_at, password_changed_at,
                         invite_token_hash, invite_expires_at, invite_accepted_at,
                         invited_by_user_id, must_change_password,
                         avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo"#,
            Uuid::new_v4(),
            input.first_name,
            input.last_name,
            input.email.to_lowercase(),
            password_hash,
            input.role,
            token_hash,
            invite_expires,
            caller_id,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // ── Fetch caller's current name from DB (JWT name may be stale) ─────
        let caller_name: String = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM users WHERE id = $1",
            caller_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or_else(|| claims.name.clone());

        // ── Audit log ─────────────────────────────────────────────────────────
        let invited_name = format!("{} {}", row.first_name, row.last_name);
        let _ = audit(pool,
            Some(caller_id),
            Some(&caller_name),
            "invited", "user",
            Some(&row.id.to_string()),
            Some(&invited_name),
            Some(&format!("Invited as {} (expires {})", row.role, invite_expires.format("%Y-%m-%d %H:%M UTC"))), app_ctx).await;

        // ── Build invite link and return payload ──────────────────────────────
        let invite_link = format!("{}/accept-invite?token={}", config.server.frontend_url, raw_token);

        // ── Attempt email delivery (non-fatal) ───────────────────────────────
        let expiry_hours = config.auth.invite_expiry_secs / 3600;
        let transport_opt = ctx.data_opt::<Arc<dyn crate::domains::mailer::EmailTransport>>();

        if let Some(transport) = transport_opt {
            let job = crate::domains::mailer::EmailJob::staff_invite(
                row.email.clone(),
                row.first_name.clone(),
                caller_name.clone(),
                config.app.name.clone(),
                input.role.clone(),
                invite_link.clone(),
                expiry_hours,
                row.id.to_string(),
            );
            if let Err(err_msg) = transport.send(&job).await {
                tracing::warn!("Invite email failed for user {}: {}", row.id, err_msg);
                let _ = audit(pool,
                    Some(caller_id),
                    Some(&caller_name),
                    "invited", "user",
                    Some(&row.id.to_string()),
                    Some(&invited_name),
                    Some("Email delivery failed — manual fallback"), app_ctx).await;
            }
        } else {
            tracing::warn!("No email transport configured — invite email not sent for user {}", row.id);
        }

        let cdn = &config.s3.cdn_domain;
        Ok(InvitePayload {
            user: row.into_user(cdn),
            invite_link,
        })
    }

    /// Accept an invite using the raw invite token. Hashes the provided token
    /// with SHA-256, looks up the user by hash, validates with constant-time
    /// comparison (defense in depth), checks expiry, sets the user's real
    /// password, clears the invite token (single-use), and returns an auth
    /// token on success.
    ///
    /// Rate-limited: after 5 failed attempts for the same token hash within
    /// 15 minutes, the endpoint returns a generic error without processing.
    ///
    /// All error paths return a generic "Invalid or expired invite link."
    /// message to prevent user/token enumeration.
    async fn accept_invite(
        &self,
        ctx: &Context<'_>,
        token: String,
        new_password: String,
    ) -> AppResult<AuthPayload> {
        use subtle::ConstantTimeEq;

        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool   = ctx.data_unchecked::<PgPool>();
        let config = ctx.data_unchecked::<Arc<Config>>();

        let generic_err = || AppError::Unauthorized("Invalid or expired invite link.".into()).extend();

        // ── Hash the provided raw token with SHA-256 (early, for rate limiting) ──
        let provided_hash = hex::encode(Sha256::digest(token.as_bytes()));

        // ── Rate limiting ─────────────────────────────────────────────────────
        // Count failed attempts for this token hash within the last 15 minutes.
        // Uses the `email` column in `login_attempts` to store the token hash.
        let window_start = Utc::now() - chrono::Duration::seconds(900);
        let failed_count: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM login_attempts
               WHERE email = $1
                 AND succeeded = false
                 AND created_at > $2"#,
            provided_hash,
            window_start,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        if failed_count >= 5 {
            // Record this blocked attempt too (for audit visibility)
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;

            return Err(generic_err());
        }

        // ── Fetch user by computed hash ───────────────────────────────────────
        // DB lookup by hash is already constant-time from the attacker's
        // perspective (they don't control the hash). We add constant-time
        // comparison below as defense in depth.
        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users
               WHERE invite_token_hash = $1 AND is_active = true"#,
            provided_hash,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let row = match row {
            Some(r) => r,
            None => {
                // Record failed attempt — token not found
                let _ = sqlx::query!(
                    "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                    Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
                )
                .execute(pool)
                .await;
                return Err(generic_err());
            }
        };

        // ── Constant-time comparison (defense in depth) ───────────────────────
        let stored_hash = row.invite_token_hash.as_deref().unwrap_or("");
        let ct_match: bool = provided_hash.as_bytes().ct_eq(stored_hash.as_bytes()).into();
        if !ct_match {
            // Record failed attempt — hash mismatch
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;
            return Err(generic_err());
        }

        // ── Check expiry ──────────────────────────────────────────────────────
        if let Some(expires) = row.invite_expires_at {
            if Utc::now() > expires {
                // Record failed attempt — expired token
                let _ = sqlx::query!(
                    "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                    Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
                )
                .execute(pool)
                .await;
                return Err(generic_err());
            }
        }

        // ── Validate password ─────────────────────────────────────────────────
        // Password validation errors are user errors, not brute-force attempts,
        // so we don't record them as failed login attempts.
        validate_password(&new_password)?;

        // ── Hash new password with Argon2id ───────────────────────────────────
        let new_hash = argon2_hash(&new_password).gql()?;

        // ── Database transaction ──────────────────────────────────────────────
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"UPDATE users SET
                 password_hash        = $1,
                 invite_token_hash    = NULL,
                 invite_expires_at    = NULL,
                 invite_accepted_at   = NOW(),
                 must_change_password = FALSE,
                 password_changed_at  = NOW(),
                 updated_at           = NOW()
               WHERE id = $2"#,
            new_hash,
            row.id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // ── Record successful attempt ─────────────────────────────────────────
        let _ = sqlx::query!(
            "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, true)",
            Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
        )
        .execute(pool)
        .await;

        // ── Issue JWT ─────────────────────────────────────────────────────────
        let full_name = format!("{} {}", row.first_name, row.last_name);
        let jwt = create_token(row.id, &full_name, &row.role, &config.auth.jwt_secret, config.auth.jwt_expiry_secs)
            .gql()?;

        // ── Audit log — non-fatal ─────────────────────────────────────────────
        let _ = audit(pool, Some(row.id), Some(&full_name), "invite_accepted",
            "user", Some(&row.id.to_string()), Some(&full_name),
            Some("Accepted invite and set password"), app_ctx).await;

        let cdn = &config.s3.cdn_domain;
        Ok(AuthPayload { token: jwt, user: row.into_user(cdn) })
    }

    /// Resend an invite for a user with a pending invitation.
    /// Admin/owner only. Generates a new token, replaces the old hash,
    /// resets the expiry, and returns the new raw token in an InvitePayload.
    ///
    /// Returns a generic error for non-existent users or users without
    /// a pending invite to prevent user enumeration (Req 38).
    async fn resend_invite(&self, ctx: &Context<'_>, user_id: Uuid) -> AppResult<InvitePayload> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let config  = ctx.data_unchecked::<Arc<Config>>();
        let claims  = app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        // ── Fetch target user ─────────────────────────────────────────────────
        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users WHERE id = $1"#,
            user_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Generic error — don't reveal whether user exists or has a pending invite
        let generic_err = || AppError::BadRequest("No pending invite found.".into()).extend();

        let row = match row {
            Some(r) if r.invite_token_hash.is_some() => r,
            _ => return Err(generic_err()),
        };

        // ── Generate new cryptographically secure invite token ────────────────
        let mut token_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut token_bytes);
        let raw_token = hex::encode(token_bytes);

        // Store only the SHA-256 hash — raw token never persisted
        let new_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));
        let invite_expires = Utc::now() + chrono::Duration::seconds(config.auth.invite_expiry_secs);

        // ── Database transaction ──────────────────────────────────────────────
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"UPDATE users SET
                 invite_token_hash = $1,
                 invite_expires_at = $2,
                 updated_at        = NOW()
               WHERE id = $3"#,
            new_hash,
            invite_expires,
            row.id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // ── Audit log ─────────────────────────────────────────────────────────
        let caller_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        // Fetch caller's current name from DB (JWT name may be stale)
        let caller_name: String = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM users WHERE id = $1",
            caller_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or_else(|| claims.name.clone());

        let target_name = format!("{} {}", row.first_name, row.last_name);
        let _ = audit(pool,
            Some(caller_id),
            Some(&caller_name),
            "invite_resent", "user",
            Some(&row.id.to_string()),
            Some(&target_name),
            Some(&format!("Resent invite (expires {})", invite_expires.format("%Y-%m-%d %H:%M UTC"))), app_ctx).await;

        // ── Build invite link and return payload ──────────────────────────────
        let invite_link = format!("{}/accept-invite?token={}", config.server.frontend_url, raw_token);

        // ── Attempt email delivery (non-fatal) ───────────────────────────────
        let expiry_hours = config.auth.invite_expiry_secs / 3600;
        let transport_opt = ctx.data_opt::<Arc<dyn crate::domains::mailer::EmailTransport>>();

        if let Some(transport) = transport_opt {
            let job = crate::domains::mailer::EmailJob::staff_invite(
                row.email.clone(),
                row.first_name.clone(),
                caller_name.clone(),
                config.app.name.clone(),
                row.role.clone(),
                invite_link.clone(),
                expiry_hours,
                row.id.to_string(),
            );
            if let Err(err_msg) = transport.send(&job).await {
                tracing::warn!("Resend invite email failed for user {}: {}", row.id, err_msg);
                let _ = audit(pool,
                    Some(caller_id),
                    Some(&caller_name),
                    "invite_resent", "user",
                    Some(&row.id.to_string()),
                    Some(&target_name),
                    Some("Email delivery failed — manual fallback"), app_ctx).await;
            }
        } else {
            tracing::warn!("No email transport configured — resend invite email not sent for user {}", row.id);
        }

        let cdn = &config.s3.cdn_domain;
        Ok(InvitePayload {
            user: row.into_user(cdn),
            invite_link,
        })
    }

    /// Revoke a pending invite. Admin/owner only.
    /// Clears the invite token hash and deactivates the user.
    ///
    /// Returns `true` for non-existent users (generic success, Req 41).
    /// Returns BadRequest if the user has already accepted their invite.
    async fn revoke_invite(&self, ctx: &Context<'_>, user_id: Uuid) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let claims  = app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        // ── Fetch target user ─────────────────────────────────────────────────
        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users WHERE id = $1"#,
            user_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Non-existent user → generic success (don't reveal existence)
        let row = match row {
            Some(r) => r,
            None => return Ok(true),
        };

        // Already accepted (no pending invite hash) → BadRequest
        if row.invite_token_hash.is_none() {
            return Err(AppError::BadRequest(
                "Cannot revoke an already-accepted invite.".into()
            ).extend());
        }

        // ── Database transaction ──────────────────────────────────────────────
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"UPDATE users SET
                 invite_token_hash = NULL,
                 is_active         = FALSE,
                 updated_at        = NOW()
               WHERE id = $1"#,
            row.id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // ── Audit log ─────────────────────────────────────────────────────────
        let caller_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;
        let target_name = format!("{} {}", row.first_name, row.last_name);
        let _ = audit(pool,
            Some(caller_id),
            Some(&claims.name),
            "invite_revoked", "user",
            Some(&row.id.to_string()),
            Some(&target_name),
            Some("Pending invite revoked and user deactivated"), app_ctx).await;

        Ok(true)
    }

    /// Change the authenticated user's password.
    /// Invalidates all existing sessions by updating password_changed_at.
    async fn change_password(&self, ctx: &Context<'_>, input: ChangePasswordInput) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users WHERE id = $1"#,
            user_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let valid = argon2_verify(&input.current_password, &row.password_hash)
            .gql()?;

        if !valid {
            return Err(AppError::Unauthorized("Current password is incorrect".into()).extend());
        }

        validate_password(&input.new_password)?;

        let new_hash = argon2_hash(&input.new_password)
            .gql()?;

        // Update password AND set password_changed_at to NOW().
        // Any JWT issued before this timestamp will be rejected by claims_checked().
        sqlx::query!(
            r#"UPDATE users SET
                 password_hash       = $1,
                 password_changed_at = NOW(),
                 must_change_password = FALSE,
                 updated_at          = NOW()
               WHERE id = $2"#,
            new_hash,
            user_id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Audit password change — non-fatal
        let _ = audit(pool, Some(user_id), Some(&claims.name), "password_changed",
            "user", Some(&user_id.to_string()), Some(&claims.name), None, app_ctx).await;

        Ok(true)
    }

    /// Update the authenticated user's profile fields.
    async fn update_profile(&self, ctx: &Context<'_>, input: UpdateProfileInput) -> AppResult<User> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let config  = ctx.data_unchecked::<Arc<Config>>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        let row = sqlx::query_as!(
            UserRow,
            r#"UPDATE users SET
                 first_name  = COALESCE($1, first_name),
                 last_name   = COALESCE($2, last_name),
                 email       = COALESCE($3, email),
                 updated_at  = NOW()
               WHERE id = $4
               RETURNING id, first_name, last_name, email, password_hash,
                         role, is_active, created_at, updated_at, password_changed_at,
                         invite_token_hash, invite_expires_at, invite_accepted_at,
                         invited_by_user_id, must_change_password,
                         avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo"#,
            input.first_name,
            input.last_name,
            input.email.map(|e| e.to_lowercase()),
            user_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let cdn = &config.s3.cdn_domain;
        Ok(row.into_user(cdn))
    }

    /// Request a password reset email.
    ///
    /// Always returns `true` regardless of whether the email exists — prevents
    /// email enumeration. If the user exists and is active, generates a secure
    /// reset token, stores only its SHA-256 hash, and sends a reset email.
    async fn forgot_password(&self, ctx: &Context<'_>, input: ForgotPasswordInput) -> AppResult<bool> {
        let pool   = ctx.data_unchecked::<PgPool>();
        let config = ctx.data_unchecked::<Arc<Config>>();

        let email = input.email.to_lowercase();

        // Look up user — do NOT branch on existence in the response
        let row = sqlx::query!(
            "SELECT id, email, first_name FROM users WHERE email = $1 AND is_active = true",
            email
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if let Some(user) = row {
            // Generate cryptographically secure reset token (32 bytes)
            let mut token_bytes = [0u8; 32];
            OsRng.fill_bytes(&mut token_bytes);
            let raw_token  = hex::encode(token_bytes);

            // Store only the SHA-256 hash — raw token never persisted
            let token_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));
            let expires_at = Utc::now() + chrono::Duration::seconds(config.auth.reset_expiry_secs);

            sqlx::query!(
                r#"UPDATE users SET
                     reset_token_hash       = $1,
                     reset_token_expires_at = $2,
                     updated_at             = NOW()
                   WHERE id = $3"#,
                token_hash,
                expires_at,
                user.id,
            )
            .execute(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

            // Build reset link — raw token in URL, never in DB
            let reset_link = format!(
                "{}/reset-password?token={}",
                config.server.frontend_url, raw_token
            );

            // Send email (non-fatal — log warning on failure)
            let expiry_hours = config.auth.reset_expiry_secs / 3600;
            let transport_opt = ctx.data_opt::<Arc<dyn crate::domains::mailer::EmailTransport>>();
            if let Some(transport) = transport_opt {
                let job = crate::domains::mailer::EmailJob::password_reset(
                    user.email.clone(),
                    user.first_name.clone(),
                    config.app.name.clone(),
                    reset_link,
                    expiry_hours,
                );
                if let Err(err_msg) = transport.send(&job).await {
                    tracing::warn!("Password reset email failed for user {}: {}", user.id, err_msg);
                }
            } else {
                tracing::warn!("No email transport configured — password reset email not sent for user {}", user.id);
            }
        }

        // Always return true — do not reveal whether email exists
        Ok(true)
    }

    /// Reset a user's password using a valid reset token.
    ///
    /// Rate-limited: after 5 failed attempts for the same token hash within
    /// 15 minutes, the endpoint returns a generic error.
    ///
    /// All error paths return a generic message to prevent token enumeration.
    async fn reset_password(&self, ctx: &Context<'_>, input: ResetPasswordInput) -> AppResult<bool> {
        use subtle::ConstantTimeEq;

        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();

        let generic_err = || AppError::BadRequest("Invalid or expired reset link.".into()).extend();

        // Hash the provided raw token with SHA-256
        let provided_hash = hex::encode(Sha256::digest(input.token.as_bytes()));

        // Rate limiting — reuse login_attempts table (token hash stored as "email")
        let window_start = Utc::now() - chrono::Duration::seconds(900);
        let failed_count: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM login_attempts
               WHERE email = $1
                 AND succeeded = false
                 AND created_at > $2"#,
            provided_hash,
            window_start,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        if failed_count >= 5 {
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;
            return Err(generic_err());
        }

        // Look up user by reset token hash
        let row = sqlx::query!(
            r#"SELECT id, first_name, last_name, reset_token_hash, reset_token_expires_at, is_dpo
               FROM users
               WHERE reset_token_hash = $1 AND is_active = true"#,
            provided_hash,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let row = match row {
            Some(r) => r,
            None => {
                let _ = sqlx::query!(
                    "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                    Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
                )
                .execute(pool)
                .await;
                return Err(generic_err());
            }
        };

        // Constant-time comparison (defense in depth)
        let stored_hash = row.reset_token_hash.as_deref().unwrap_or("");
        let ct_match: bool = provided_hash.as_bytes().ct_eq(stored_hash.as_bytes()).into();
        if !ct_match {
            let _ = sqlx::query!(
                "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
            )
            .execute(pool)
            .await;
            return Err(generic_err());
        }

        // Check expiry
        if let Some(expires) = row.reset_token_expires_at {
            if Utc::now() > expires {
                let _ = sqlx::query!(
                    "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, false)",
                    Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
                )
                .execute(pool)
                .await;
                return Err(generic_err());
            }
        }

        // Validate password strength
        validate_password(&input.new_password)?;

        // Hash new password with Argon2id
        let new_hash = argon2_hash(&input.new_password).gql()?;

        // Update user — clear reset token (single-use), set new password
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        sqlx::query!(
            r#"UPDATE users SET
                 password_hash          = $1,
                 reset_token_hash       = NULL,
                 reset_token_expires_at = NULL,
                 password_changed_at    = NOW(),
                 must_change_password   = FALSE,
                 updated_at             = NOW()
               WHERE id = $2"#,
            new_hash,
            row.id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Record successful attempt
        let _ = sqlx::query!(
            "INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, true)",
            Uuid::new_v4(), provided_hash, app_ctx.ip_address.as_deref(),
        )
        .execute(pool)
        .await;

        // Audit log (non-fatal)
        let full_name = format!("{} {}", row.first_name, row.last_name);
        let _ = audit(pool, Some(row.id), Some(&full_name), "password_changed",
            "user", Some(&row.id.to_string()), Some(&full_name),
            Some("Password reset via email link"), app_ctx).await;

        Ok(true)
    }

    /// Purge audit log entries older than the configured retention period.
    /// Admin only. Returns the number of rows deleted.
    async fn purge_old_audit_logs(&self, ctx: &Context<'_>) -> AppResult<i64> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let retention_days: i32 = sqlx::query_scalar!(
            "SELECT audit_retention_days FROM clinic_settings WHERE id = 1"
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let cutoff = Utc::now() - chrono::Duration::days(retention_days as i64);

        let result = sqlx::query!(
            "DELETE FROM audit_logs WHERE created_at < $1",
            cutoff
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(result.rows_affected() as i64)
    }
}
