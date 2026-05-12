//! Data retention enforcement job.
//!
//! Scans records against processing purpose retention periods and applies
//! the appropriate action (anonymize, archive, restrict).
//!
//! ## Usage
//!
//! Local / CLI:
//!   cargo run --bin retention                  # execute retention enforcement
//!   cargo run --bin retention -- --dry-run     # preview only, no changes
//!
//! AWS Lambda (triggered by EventBridge schedule):
//!   Deployed as a standalone Lambda function.
//!   EventBridge rule: rate(1 day) or cron(0 2 * * ? *)
//!
//! ## Environment
//!
//!   DATABASE_URL                      — PostgreSQL connection string (reads .env)
//!   DRY_RUN                           — set to "true" to enable dry-run mode (Lambda env var)
//!   LOG_LEVEL                         — tracing level (default: info)
//!   LOGIN_ATTEMPTS_RETENTION_DAYS     — days to keep login attempts (default: 90)
//!   SECURITY_RECORDS_RETENTION_DAYS   — days to keep security-relevant records (default: 365)

use std::env;
use std::process;

use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

use cervantiq_backend::domains::privacy::retention;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info"))
        )
        .init();

    let args: Vec<String> = env::args().collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("cervantiq retention — automated data retention enforcement");
        println!();
        println!("USAGE:");
        println!("  cargo run --bin retention [OPTIONS]");
        println!();
        println!("OPTIONS:");
        println!("  --dry-run    Preview actions without making changes");
        println!("  -h, --help   Show this help");
        println!();
        println!("ENVIRONMENT:");
        println!("  DATABASE_URL                      PostgreSQL connection string (reads .env)");
        println!("  DRY_RUN=true                      Enable dry-run mode (alternative to --dry-run flag)");
        println!("  LOG_LEVEL                         Tracing level (default: info)");
        println!("  LOGIN_ATTEMPTS_RETENTION_DAYS     Days to keep login attempts (default: 90)");
        println!("  SECURITY_RECORDS_RETENTION_DAYS   Days to keep security-relevant records (default: 365)");
        return;
    }

    // Determine dry-run mode from flag or env var
    let dry_run = args.iter().any(|a| a == "--dry-run")
        || env::var("DRY_RUN").unwrap_or_default().to_lowercase() == "true";

    // Load .env
    if let Ok(path) = load_dotenv() {
        tracing::info!("Loaded .env from {}", path);
    }

    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
        eprintln!("DATABASE_URL is not set. Set it in .env or your shell.");
        process::exit(1);
    });

    // Production guard
    let lower = database_url.to_lowercase();
    if lower.contains("prod") || lower.contains("rds.amazonaws.com") {
        if dry_run {
            tracing::warn!("Running against production database in DRY-RUN mode");
        } else {
            tracing::info!("Running retention enforcement against production database");
        }
    }

    // Connect
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .unwrap_or_else(|e| {
            eprintln!("Failed to connect to database: {}", e);
            process::exit(1);
        });

    // Determine trigger source
    let triggered_by = if env::var("AWS_LAMBDA_FUNCTION_NAME").is_ok() {
        "EventBridge/Lambda".to_string()
    } else {
        format!("CLI ({})", whoami())
    };

    // Run the retention job
    println!();
    if dry_run {
        println!("🔍 Running retention enforcement in DRY-RUN mode (no changes will be made)");
    } else {
        println!("⚙️  Running retention enforcement");
    }
    println!("   Triggered by: {}", triggered_by);
    println!();

    let report = retention::run_retention_job(&pool, dry_run, &triggered_by).await;

    // Print report
    println!();
    println!("═══════════════════════════════════════════════════════════════");
    println!("  RETENTION JOB REPORT");
    println!("═══════════════════════════════════════════════════════════════");
    println!("  Job ID:            {}", report.job_id);
    println!("  Mode:              {}", if dry_run { "DRY RUN" } else { "LIVE" });
    println!("  Started:           {}", report.started_at.format("%Y-%m-%d %H:%M:%S UTC"));
    if let Some(completed) = report.completed_at {
        println!("  Completed:         {}", completed.format("%Y-%m-%d %H:%M:%S UTC"));
        let duration = completed - report.started_at;
        println!("  Duration:          {}ms", duration.num_milliseconds());
    }
    println!("  ─────────────────────────────────────────────────────────────");
    println!("  Records scanned:   {}", report.records_scanned);
    println!("  Records anonymized:{}", report.records_anonymized);
    println!("  Records archived:  {}", report.records_archived);
    println!("  Records restricted:{}", report.records_restricted);
    println!("  Records deleted:   {}", report.records_deleted);
    println!("  Records skipped:   {}", report.records_skipped);
    println!("  Errors:            {}", report.errors);
    if !report.error_details.is_empty() {
        println!("  ─────────────────────────────────────────────────────────────");
        println!("  Error details:");
        for err in &report.error_details {
            println!("    • {}", err);
        }
    }
    println!("═══════════════════════════════════════════════════════════════");
    println!();

    if report.errors > 0 {
        process::exit(1);
    }
}

/// Try to load .env manually.
fn load_dotenv() -> Result<String, ()> {
    let path = std::path::Path::new(".env");
    if !path.exists() {
        return Err(());
    }
    let content = std::fs::read_to_string(path).map_err(|_| ())?;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim().trim_matches('"').trim_matches('\'');
            if env::var(key).is_err() {
                env::set_var(key, value);
            }
        }
    }
    Ok(path.display().to_string())
}

fn whoami() -> String {
    env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown".into())
}
