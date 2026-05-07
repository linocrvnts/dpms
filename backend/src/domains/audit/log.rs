/// Shared helper for writing audit log entries from any domain.
/// Call after successful mutations — non-fatal if it fails.

use sqlx::PgPool;
use uuid::Uuid;

pub async fn audit(
    pool: &PgPool,
    user_id: Option<Uuid>,
    user_name: Option<&str>,
    action: &str,
    resource_type: &str,
    resource_id: Option<&str>,
    resource_name: Option<&str>,
    details: Option<&str>,
) -> Result<(), sqlx::Error> {
    audit_with_correlation(pool, user_id, user_name, action, resource_type, resource_id, resource_name, details, None).await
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
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO audit_logs
           (id, user_id, user_name, action, resource_type, resource_id, resource_name, details, correlation_id)
           VALUES ($1, $2, $3, $4::audit_action, $5, $6, $7, $8, $9)"#,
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
    .execute(pool)
    .await?;
    Ok(())
}
