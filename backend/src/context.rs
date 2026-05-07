use sqlx::PgPool;
use uuid::Uuid;

use crate::domains::auth::jwt::{Claims, decode_token, validate_not_revoked};
use crate::error::AppError;

/// Role hierarchy (highest to lowest):
///   owner > admin > dentist > staff
///
/// - owner:   The clinic owner. Full access. Cannot be deactivated by anyone.
///            Only one owner should exist. Can do everything admin can do.
/// - admin:   Clinic managers. User management, settings, billing.
///            Cannot touch owner accounts.
/// - dentist: Clinical staff. Appointments, patients, treatments.
/// - staff:   Assistants, receptionists. Operational read/write.

/// Per-request context injected into every GraphQL resolver via `ctx.data::<AppContext>()`.
#[derive(Clone)]
pub struct AppContext {
    pub auth_header: Option<String>,
    pub jwt_secret: String,
    #[allow(dead_code)]
    pub cookie_mode: bool,
    #[allow(dead_code)]
    pub jwt_expiry_secs: u64,
    /// Client IP address — DPA (RA 10173) / NPC Circular 2016-01 requirement.
    /// Extracted from X-Forwarded-For (API Gateway) or peer address (local).
    pub ip_address: Option<String>,
    /// Client User-Agent header — aids breach investigation and access tracing.
    pub user_agent: Option<String>,
}

impl AppContext {
    /// Decode the JWT and validate it hasn't been revoked by a password change.
    /// Requires the PgPool to check `password_changed_at`.
    pub async fn claims_checked(&self, pool: &PgPool) -> Result<Claims, AppError> {
        let claims = self.claims_raw()?;

        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid token subject".into()))?;

        // Check if the token was issued before the last password change.
        let password_changed_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar!(
            "SELECT password_changed_at FROM users WHERE id = $1 AND is_active = true",
            user_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?
        .flatten(); // Option<Option<T>> → Option<T>

        validate_not_revoked(&claims, password_changed_at)?;

        Ok(claims)
    }

    /// Decode the JWT without the DB revocation check.
    /// Use only where a pool is unavailable (e.g. schema-level middleware).
    pub fn claims_raw(&self) -> Result<Claims, AppError> {
        let header = self.auth_header.as_deref()
            .ok_or_else(|| AppError::Unauthorized("Missing Authorization header".into()))?;

        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized("Authorization header must be 'Bearer <token>'".into()))?;

        decode_token(token, &self.jwt_secret)
    }

    /// Synchronous auth check (no revocation check). Used in resolvers that
    /// don't have easy async pool access or where the overhead isn't justified
    /// (e.g. non-PHI resolvers). PHI resolvers must use require_auth_checked.
    pub fn require_auth(&self) -> Result<Claims, AppError> {
        self.claims_raw()
    }

    /// Async auth check with password-change revocation validation.
    /// Required for all resolvers that access PHI (patients, appointments).
    pub async fn require_auth_checked(&self, pool: &PgPool) -> Result<Claims, AppError> {
        self.claims_checked(pool).await
    }

    /// Require at least the given role level.
    /// owner passes all checks. admin passes all except owner-only checks.
    pub fn require_role(&self, role: &str) -> Result<Claims, AppError> {
        let claims = self.require_auth()?;
        check_role(&claims, role)?;
        Ok(claims)
    }

    /// Async version of require_role — includes revocation check.
    #[allow(dead_code)]
    pub async fn require_role_checked(&self, pool: &PgPool, role: &str) -> Result<Claims, AppError> {
        let claims = self.require_auth_checked(pool).await?;
        check_role(&claims, role)?;
        Ok(claims)
    }

    /// Require owner role specifically — for operations no one else can perform.
    pub fn require_owner(&self) -> Result<Claims, AppError> {
        self.require_role("owner")
    }
}

pub fn check_role(claims: &Claims, role: &str) -> Result<(), AppError> {
    let passes = match role {
        "owner"   => claims.role == "owner",
        "admin"   => matches!(claims.role.as_str(), "owner" | "admin"),
        "dentist" => matches!(claims.role.as_str(), "owner" | "admin" | "dentist"),
        "staff"   => matches!(claims.role.as_str(), "owner" | "admin" | "dentist" | "staff"),
        _         => false,
    };

    if !passes {
        return Err(AppError::Forbidden(
            format!("Insufficient permissions. Required role: {}", role)
        ));
    }

    Ok(())
}
