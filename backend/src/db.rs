use sqlx::{postgres::PgPoolOptions, PgPool};
use std::time::Duration;
use tracing::info;

use crate::config::Config;
use crate::error::AppError;

/// Create a PostgreSQL connection pool optimised for Lambda.
///
/// Lambda processes one request at a time per instance, so a small pool
/// (max 5) is sufficient. The pool is stored in a `OnceCell` in main.rs
/// and reused across warm invocations.
pub async fn create_pool(config: &Config) -> Result<PgPool, AppError> {
    info!("Connecting to PostgreSQL");

    let pool = PgPoolOptions::new()
        // Lambda: one concurrent request per instance; keep pool small to
        // avoid exhausting RDS/Aurora connection limits at scale.
        .max_connections(5)
        // 0 min connections — don't hold a connection open on idle instances.
        // Lambda instances that receive one request and die would otherwise
        // hold a connection until idle_timeout, exhausting RDS limits at scale.
        .min_connections(0)
        // Fail fast — API Gateway timeout is 29s; leave room for the query.
        .acquire_timeout(Duration::from_secs(5))
        // Release idle connections so they don't go stale during Lambda freeze.
        .idle_timeout(Duration::from_secs(60))
        .max_lifetime(Duration::from_secs(1800))
        .connect(&config.database.url)
        .await?;

    info!("PostgreSQL pool established");
    Ok(pool)
}
