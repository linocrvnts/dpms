use std::sync::Arc;

use async_graphql::{Context, Object};
use chrono::{DateTime, Utc};
use sha2::{Sha256, Digest};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{User, UserRow};
use crate::config::Config;
use crate::context::AppContext;
use crate::error::{AppResult, IntoGqlError};

#[derive(Default)]
pub struct AuthQuery;

#[Object]
impl AuthQuery {
    /// Returns the currently authenticated user.
    async fn me(&self, ctx: &Context<'_>) -> AppResult<User> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let config  = ctx.data_unchecked::<Arc<Config>>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token subject"))?;

        let row = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users WHERE id = $1 AND is_active = true"#,
            user_id
        )
        .fetch_optional(pool)
        .await
        .map_err(crate::error::AppError::Database)
        .gql()?
        .ok_or_else(|| async_graphql::Error::new("User not found"))?;

        Ok(row.into_user(&config.s3.cdn_domain))
    }

    /// List all users — admin only.
    async fn users(&self, ctx: &Context<'_>) -> AppResult<Vec<User>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let config = ctx.data_unchecked::<Arc<Config>>();

        let pool = ctx.data_unchecked::<PgPool>();
        let rows = sqlx::query_as!(
            UserRow,
            r#"SELECT id, first_name, last_name, email, password_hash,
                      role, is_active, created_at, updated_at, password_changed_at,
                      invite_token_hash, invite_expires_at, invite_accepted_at,
                      invited_by_user_id, must_change_password,
                      avatar_key,
                      reset_token_hash, reset_token_expires_at, is_dpo
               FROM users ORDER BY last_name, first_name"#
        )
        .fetch_all(pool)
        .await
        .map_err(crate::error::AppError::Database)
        .gql()?;

        let cdn = &config.s3.cdn_domain;
        Ok(rows.into_iter().map(|r| r.into_user(cdn)).collect())
    }

    /// Verify an invite token is valid and not expired — without consuming it.
    /// Returns `true` if the token is valid, `false` otherwise.
    /// Used by the frontend to show an error immediately on page load
    /// instead of letting the user fill in a form for an expired link.
    async fn verify_invite_token(&self, ctx: &Context<'_>, token: String) -> AppResult<bool> {
        let pool = ctx.data_unchecked::<PgPool>();

        let provided_hash = hex::encode(Sha256::digest(token.as_bytes()));

        let row = sqlx::query_as::<_, InviteExpiryRow>(
            r#"SELECT invite_expires_at
               FROM users
               WHERE invite_token_hash = $1 AND is_active = true"#,
        )
        .bind(&provided_hash)
        .fetch_optional(pool)
        .await
        .map_err(crate::error::AppError::Database)
        .gql()?;

        match row {
            None => Ok(false),
            Some(r) => match r.invite_expires_at {
                Some(exp) if Utc::now() > exp => Ok(false),
                _ => Ok(true),
            },
        }
    }

    /// Verify a password reset token is valid and not expired — without consuming it.
    /// Returns `true` if the token is valid, `false` otherwise.
    /// Used by the frontend to show an error immediately on page load
    /// instead of letting the user fill in a form for an expired link.
    async fn verify_reset_token(&self, ctx: &Context<'_>, token: String) -> AppResult<bool> {
        let pool = ctx.data_unchecked::<PgPool>();

        let provided_hash = hex::encode(Sha256::digest(token.as_bytes()));

        let row = sqlx::query_as::<_, ResetExpiryRow>(
            r#"SELECT reset_token_expires_at
               FROM users
               WHERE reset_token_hash = $1 AND is_active = true"#,
        )
        .bind(&provided_hash)
        .fetch_optional(pool)
        .await
        .map_err(crate::error::AppError::Database)
        .gql()?;

        match row {
            None => Ok(false),
            Some(r) => match r.reset_token_expires_at {
                Some(exp) if Utc::now() > exp => Ok(false),
                _ => Ok(true),
            },
        }
    }
}

// ── Helper structs for token verification queries ─────────────────────────────

#[derive(sqlx::FromRow)]
struct InviteExpiryRow {
    invite_expires_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct ResetExpiryRow {
    reset_token_expires_at: Option<DateTime<Utc>>,
}
