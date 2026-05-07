use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Database row for the `users` table
#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct UserRow {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub password_hash: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // HIPAA: session invalidation after password change
    pub password_changed_at: Option<DateTime<Utc>>,
    // HIPAA: SHA-256 hash of the invite token (raw token never stored)
    pub invite_token_hash: Option<String>,
    pub invite_expires_at: Option<DateTime<Utc>>,
    /// Timestamp when the invite was accepted and password was set.
    pub invite_accepted_at: Option<DateTime<Utc>>,
    /// The admin/owner who created this invite.
    pub invited_by_user_id: Option<Uuid>,
    pub must_change_password: bool,
    /// Opaque storage key for the user's avatar file.
    pub avatar_key: Option<String>,
    // Password reset: SHA-256 hash of the reset token (raw token never stored)
    pub reset_token_hash: Option<String>,
    pub reset_token_expires_at: Option<DateTime<Utc>>,
    /// DPA: Data Protection Officer designation
    pub is_dpo: bool,
}

/// GraphQL output type — NEVER exposes password_hash, invite_token_hash,
/// invite_expires_at, or invited_by_user_id.
#[derive(SimpleObject, Debug)]
pub struct User {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    /// True if the user must change their password on next login.
    pub must_change_password: bool,
    /// Public CDN URL for the user's avatar. Null if no avatar is set.
    pub avatar_url: Option<String>,
    /// Public CDN URL for the user's avatar thumbnail (128px). Preferred for small displays.
    pub avatar_thumbnail_url: Option<String>,
    /// DPA: True if this user is designated as Data Protection Officer.
    pub is_dpo: bool,
}

/// Returned after a successful invite — contains the user and a one-time invite link.
#[derive(SimpleObject)]
pub struct InvitePayload {
    pub user: User,
    pub invite_link: String,
}

impl UserRow {
    /// Convert to the GraphQL User type, computing the avatar URL from the CDN domain.
    pub fn into_user(self, cdn_domain: &str) -> User {
        let avatar_url = self.avatar_key.as_ref().and_then(|key| {
            if cdn_domain.is_empty() || key.is_empty() {
                None
            } else {
                Some(crate::domains::uploads::model::cdn_url(cdn_domain, key))
            }
        });
        let avatar_thumbnail_url = self.avatar_key.as_ref().and_then(|key| {
            if cdn_domain.is_empty() || key.is_empty() {
                return None;
            }
            crate::domains::uploads::model::thumbnail_key(key, 128)
                .map(|thumb_key| crate::domains::uploads::model::cdn_url(cdn_domain, &thumb_key))
        });
        User {
            id: self.id,
            first_name: self.first_name,
            last_name: self.last_name,
            email: self.email,
            role: self.role,
            is_active: self.is_active,
            created_at: self.created_at,
            must_change_password: self.must_change_password,
            avatar_url,
            avatar_thumbnail_url,
            is_dpo: self.is_dpo,
        }
    }
}

/// Returned after a successful login
#[derive(SimpleObject)]
pub struct AuthPayload {
    pub token: String,
    pub user: User,
}

// ── Input types ──────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

#[derive(InputObject)]
pub struct InviteUserInput {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    /// Role to assign: "owner" | "admin" | "dentist" | "staff"
    pub role: String,
}

#[derive(InputObject)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(InputObject)]
pub struct UpdateProfileInput {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
}

#[derive(InputObject)]
pub struct ForgotPasswordInput {
    pub email: String,
}

#[derive(InputObject)]
pub struct ResetPasswordInput {
    pub token: String,
    pub new_password: String,
}
