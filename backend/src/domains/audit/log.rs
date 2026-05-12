/// Shared helper for writing audit log entries from any domain.
/// Call after successful mutations — non-fatal if it fails.
///
/// DPA (RA 10173) / NPC Circular 2016-01: every audit entry records
/// who, what, which data, when, source IP, and user agent.

use crate::context::AppContext;
use sqlx::PgPool;
use uuid::Uuid;

/// Primary audit function — extracts IP and user agent from AppContext automatically.
/// Use this in all resolvers where `app_ctx` is available.
pub async fn audit(
    pool: &PgPool,
    user_id: Option<Uuid>,
    user_name: Option<&str>,
    action: &str,
    resource_type: &str,
    resource_id: Option<&str>,
    resource_name: Option<&str>,
    details: Option<&str>,
    app_ctx: &AppContext,
) -> Result<(), sqlx::Error> {
    audit_full(
        pool, user_id, user_name, action, resource_type, resource_id,
        resource_name, details, None,
        app_ctx.ip_address.as_deref(), app_ctx.user_agent.as_deref(),
    ).await
}

/// Audit with an optional correlation ID to link multi-step operations.
pub async fn audit_with_correlation(
    pool: &PgPool,
    user_id: Option<Uuid>,
    user_name: Option<&str>,
    action: &str,
    resource_type: &str,
    resource_id: Option<&str>,
    resource_name: Option<&str>,
    details: Option<&str>,
    correlation_id: Option<Uuid>,
    app_ctx: &AppContext,
) -> Result<(), sqlx::Error> {
    audit_full(
        pool, user_id, user_name, action, resource_type, resource_id,
        resource_name, details, correlation_id,
        app_ctx.ip_address.as_deref(), app_ctx.user_agent.as_deref(),
    ).await
}

/// Low-level audit insert — used when AppContext is not available (e.g. background jobs).
pub async fn audit_full(
    pool: &PgPool,
    user_id: Option<Uuid>,
    user_name: Option<&str>,
    action: &str,
    resource_type: &str,
    resource_id: Option<&str>,
    resource_name: Option<&str>,
    details: Option<&str>,
    correlation_id: Option<Uuid>,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO audit_logs
           (id, user_id, user_name, action, resource_type, resource_id, resource_name, details, correlation_id, ip_address, user_agent)
           VALUES ($1, $2, $3, $4::audit_action, $5, $6, $7, $8, $9, $10, $11)"#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(user_name)
    .bind(action)
    .bind(resource_type)
    .bind(resource_id)
    .bind(resource_name)
    .bind(details)
    .bind(correlation_id)
    .bind(ip_address)
    .bind(user_agent)
    .execute(pool)
    .await?;
    Ok(())
}
