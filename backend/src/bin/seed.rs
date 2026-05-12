//! Dev/test database seeder.
//!
//! Usage:
//!   cargo run --bin seed                     # full profile (default)
//!   cargo run --bin seed -- --profile minimal
//!   cargo run --bin seed -- --profile full
//!   cargo run --bin seed -- --reset          # truncate + re-seed (interactive)
//!   cargo run --bin seed -- --reset --yes    # truncate + re-seed (no prompt)
//!   cargo run --bin seed -- --reset-only     # truncate without seeding
//!
//! Safety:
//!   Refuses to run if DATABASE_URL contains "prod", "production", or
//!   points to an AWS RDS/Aurora endpoint. Override with --i-know-what-i-am-doing.

use std::env;
use std::process;

use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

use cervantiq_backend::seed::{self, SeedProfile};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let args: Vec<String> = env::args().collect();

    // ── Parse flags ───────────────────────────────────────────────────────
    let profile = if args.iter().any(|a| a == "--profile") {
        match args.iter().position(|a| a == "--profile").and_then(|i| args.get(i + 1)) {
            Some(p) if p == "minimal" => SeedProfile::Minimal,
            Some(p) if p == "full"    => SeedProfile::Full,
            Some(p) => {
                eprintln!("Unknown profile: '{}'. Use 'minimal' or 'full'.", p);
                process::exit(1);
            }
            None => {
                eprintln!("--profile requires a value: minimal or full");
                process::exit(1);
            }
        }
    } else {
        SeedProfile::Full
    };

    let do_reset     = args.iter().any(|a| a == "--reset");
    let reset_only   = args.iter().any(|a| a == "--reset-only");
    let force        = args.iter().any(|a| a == "--i-know-what-i-am-doing");
    let yes          = args.iter().any(|a| a == "--yes" || a == "-y");

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    // ── Load DATABASE_URL ─────────────────────────────────────────────────
    if let Ok(path) = dotenvy_or_manual() {
        tracing::info!("Loaded .env from {}", path);
    }

    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
        eprintln!("DATABASE_URL is not set. Set it in .env or your shell.");
        process::exit(1);
    });

    // ── Production guard ──────────────────────────────────────────────────
    if !force {
        let lower = database_url.to_lowercase();
        let is_prod = lower.contains("prod")
            || lower.contains("rds.amazonaws.com")
            || lower.contains("cluster-")
            || lower.contains(".aws.");

        if is_prod {
            eprintln!("🛑 DATABASE_URL looks like a production database.");
            eprintln!("   URL: {}...{}", &database_url[..20.min(database_url.len())], &database_url[database_url.len().saturating_sub(15)..]);
            eprintln!();
            eprintln!("   If you really mean it, pass --i-know-what-i-am-doing");
            process::exit(1);
        }
    }

    // ── Connect ───────────────────────────────────────────────────────────
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .unwrap_or_else(|e| {
            eprintln!("Failed to connect to database: {}", e);
            process::exit(1);
        });

    // ── Check for existing user data ──────────────────────────────────────
    if !do_reset && !reset_only {
        let user_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM users")
            .fetch_one(&pool).await.unwrap().unwrap_or(0);

        if user_count > 0 {
            eprintln!("⚠️  Database already has {} user(s).", user_count);
            eprintln!("   Use --reset to truncate and re-seed, or --reset-only to just truncate.");
            process::exit(1);
        }
    }

    // ── Reset ─────────────────────────────────────────────────────────────
    if do_reset || reset_only {
        if !yes {
            eprint!("⚠️  This will TRUNCATE all user data. Continue? [y/N] ");
            let mut input = String::new();
            std::io::stdin().read_line(&mut input).unwrap_or_default();
            if !matches!(input.trim().to_lowercase().as_str(), "y" | "yes") {
                eprintln!("Aborted.");
                process::exit(1);
            }
        }
        println!("🗑️  Truncating all user data...");
        seed::reset_all(&pool).await;
        println!("   Done.");

        if reset_only {
            println!();
            println!("✅ Database reset. No seed data inserted.");
            return;
        }
    }

    // ── Seed ──────────────────────────────────────────────────────────────
    println!();
    println!("🌱 Seeding with profile: {:?}", profile);
    println!();

    let ids = seed::seed_all(&pool, profile).await;

    println!("✅ Seed complete.");
    println!();
    println!("   Key IDs:");
    println!("   Owner:       {}", ids.owner_id);
    println!("   Dentist:     {}", ids.dentist_id);
    println!("   Patient:     {}", ids.patient_full);
    println!("   Treatment:   {}", ids.tx_cleaning);
    if let Some(admin) = ids.admin_id {
        println!("   Admin:       {}", admin);
    }
    if let Some(d2) = ids.dentist2_id {
        println!("   Dentist 2:   {}", d2);
    }
    if let Some(bn) = ids.branch_north {
        println!("   North Branch:{}", bn);
    }
    println!();

    match profile {
        SeedProfile::Minimal => {
            println!("   Login: owner@clinic.local / ChangeMe123!");
            println!("          ana@clinic.local   / ChangeMe123!");
        }
        SeedProfile::Full => {
            println!("   Logins (all passwords: ChangeMe123!):");
            println!("     owner@clinic.local   (owner)");
            println!("     carlos@clinic.local  (admin)");
            println!("     ana@clinic.local     (dentist)");
            println!("     jose@clinic.local    (dentist)");
            println!("     rosa@clinic.local    (staff)");
            println!("     pedro@clinic.local   (staff — inactive)");
        }
    }
    println!();
}

/// Try to load .env manually (we don't want to add dotenvy as a dependency).
fn dotenvy_or_manual() -> Result<String, ()> {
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

fn print_help() {
    println!("cervantiq seed — populate the dev database with sample data");
    println!();
    println!("USAGE:");
    println!("  cargo run --bin seed [OPTIONS]");
    println!();
    println!("OPTIONS:");
    println!("  --profile <minimal|full>   Seed profile (default: full)");
    println!("  --reset                    Truncate all user data, then seed");
    println!("  --reset-only               Truncate all user data, don't seed");
    println!("  --yes, -y                  Skip confirmation prompt for --reset");
    println!("  --i-know-what-i-am-doing   Override production safety guard");
    println!("  -h, --help                 Show this help");
    println!();
    println!("PROFILES:");
    println!("  minimal  Owner + 1 dentist + 1 patient + 1 treatment");
    println!("  full     Complete clinic: 6 staff, 3 patients, appointments in");
    println!("           every status, invoices, cash register, inventory,");
    println!("           attendance, audit logs, notifications");
    println!();
    println!("ENVIRONMENT:");
    println!("  DATABASE_URL   PostgreSQL connection string (reads .env)");
    println!();
    println!("SAFETY:");
    println!("  Refuses to run against production-looking DATABASE_URLs.");
    println!("  Won't seed if users already exist (use --reset to force).");
}
