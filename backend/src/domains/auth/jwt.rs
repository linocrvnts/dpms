use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

use crate::error::AppError;

/// JWT claims payload
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    /// Subject — user UUID
    pub sub: String,
    /// User's display name
    pub name: String,
    /// Role: "owner" | "admin" | "dentist" | "staff"
    pub role: String,
    /// Issued-at (Unix seconds)
    pub iat: i64,
    /// Expiry (Unix seconds)
    pub exp: i64,
}

pub fn create_token(
    user_id: Uuid,
    name: &str,
    role: &str,
    secret: &str,
    expiry_secs: u64,
) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        name: name.to_string(),
        role: role.to_string(),
        iat: now,
        exp: now + expiry_secs as i64,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(AppError::Jwt)
}

pub fn decode_token(token: &str, secret: &str) -> Result<Claims, AppError> {
    let mut validation = Validation::default();

    // Explicitly require exp and sub to be present in every token.
    // This prevents tokens crafted without these claims from being accepted,
    // and closes the CVE-2026-25537 type-confusion window for these fields.
    validation.required_spec_claims = HashSet::from([
        "exp".to_string(),
        "sub".to_string(),
    ]);

    // exp validation is on by default; be explicit for clarity.
    validation.validate_exp = true;

    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(AppError::Jwt)?;

    Ok(data.claims)
}

/// Validate that the token was issued AFTER the user's last password change.
/// If `password_changed_at` is Some and the token's `iat` is before it,
/// the token is considered invalidated.
pub fn validate_not_revoked(
    claims: &Claims,
    password_changed_at: Option<chrono::DateTime<chrono::Utc>>,
) -> Result<(), AppError> {
    if let Some(changed_at) = password_changed_at {
        if claims.iat < changed_at.timestamp() {
            return Err(AppError::Unauthorized(
                "Session expired. Please sign in again.".into(),
            ));
        }
    }
    Ok(())
}
