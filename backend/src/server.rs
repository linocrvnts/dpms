#![recursion_limit = "512"]
//! # Local Development Server
//!
//! A plain Axum HTTP server that exposes the same GraphQL schema as the Lambda
//! function, without needing cargo-lambda or any AWS tooling.
//!
//! This binary is only compiled when the `local-server` feature is active
//! (the default for `cargo run` / `cargo build`). The Lambda deploy script
//! passes `--no-default-features` so none of this code is included in the
//! production `bootstrap` binary.
//!
//! ## Usage
//!
//! ```bash
//! # From the backend/ directory
//! cargo run --bin server
//! ```

#![cfg(feature = "local-server")]

use async_graphql::http::GraphiQLSource;
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;

use cervantiq_backend::config::Config;
use cervantiq_backend::context::AppContext;
use cervantiq_backend::db;
use cervantiq_backend::domains::mailer::{create_transport, DeliveryMode};
use cervantiq_backend::schema;
use cervantiq_backend::schema::AppSchema;

#[derive(Clone)]
struct AppState {
    schema: AppSchema,
    config: Arc<Config>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env file if present — convenient for local dev
    load_dotenv();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_target(true)
        .init();

    let config = Config::from_env()?;

    // Validate configuration and log status — fails fast on critical errors
    config.validate()?;

    let pool = db::create_pool(&config).await?;
    let config = Arc::new(config);

    // Initialize S3 client when any upload bucket is configured.
    // When empty, upload features are dormant — no AWS SDK calls at startup.
    let s3_client = if config.s3.uploads_enabled() {
        let aws_cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_config::Region::new(config.s3.region.clone()))
            .load()
            .await;
        Some(aws_sdk_s3::Client::new(&aws_cfg))
    } else {
        None
    };

    // Initialize SES client only when email delivery mode is Sync and SES_FROM_EMAIL is configured.
    // When empty, invite emails use manual fallback (admin gets raw token).
    let ses_client = if config.email.delivery_mode == DeliveryMode::Sync && config.email_enabled() {
        let aws_cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_config::Region::new(config.email.region.clone()))
            .load()
            .await;
        Some(aws_sdk_sesv2::Client::new(&aws_cfg))
    } else {
        None
    };

    // Create email transport based on delivery mode.
    // In S3Async mode, reuse the existing S3 client (or create one if only EVENTS_BUCKET is set).
    let mailer_s3_client = if config.email.delivery_mode == DeliveryMode::S3Async && config.email_enabled() {
        if s3_client.is_some() {
            s3_client.clone()
        } else if !config.s3.events_bucket.is_empty() {
            let aws_cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
                .region(aws_config::Region::new(config.s3.region.clone()))
                .load()
                .await;
            Some(aws_sdk_s3::Client::new(&aws_cfg))
        } else {
            None
        }
    } else {
        None
    };

    let email_transport = create_transport(
        &config.email.delivery_mode,
        ses_client,
        mailer_s3_client,
        &config.email.from_email,
        &config.email.from_name,
        &config.s3.events_bucket,
        &config.s3.mailer_jobs_prefix,
    );

    if email_transport.is_some() {
        info!("📧 Email transport active ({:?})", config.email.delivery_mode);
    } else {
        info!("📧 Email transport not configured — emails will be skipped");
    }

    let schema = schema::build(&config, pool, s3_client, email_transport);

    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let addr = format!("0.0.0.0:{}", port);

    let state = AppState { schema, config };

    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(Any)
        .allow_origin(Any);

    let app = Router::new()
        .route("/health",       get(health))
        .route("/graphql",      get(graphiql).post(graphql))
        .route("/auth/logout",  post(logout))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    info!("🦷 Dental backend running at http://{}", addr);
    info!("   GraphiQL playground → http://{}/graphql", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

// ── Handlers ──────────────────────────────────────────────────────────────────

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn graphiql() -> impl IntoResponse {
    Html(
        GraphiQLSource::build()
            .endpoint("/graphql")
            .finish()
    )
}

async fn graphql(
    State(state): State<AppState>,
    headers: HeaderMap,
    req: GraphQLRequest,
) -> GraphQLResponse {
    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let ip_address = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .or_else(|| Some("127.0.0.1".to_string()));

    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let ctx = AppContext {
        auth_header,
        jwt_secret: state.config.auth.jwt_secret.clone(),
        cookie_mode: false,   // always local mode in the dev server
        jwt_expiry_secs: state.config.auth.jwt_expiry_secs,
        ip_address,
        user_agent,
    };

    state.schema.execute(req.into_inner().data(ctx)).await.into()
}

async fn logout(State(state): State<AppState>) -> impl IntoResponse {
    // In local mode there's no cookie to clear — just acknowledge.
    // In a real cookie-mode test you'd set Set-Cookie: Max-Age=0 here,
    // but the dev server always runs in local mode.
    let _ = &state.config;
    (StatusCode::OK, Json(serde_json::json!({ "ok": true })))
}

// ── .env loader ───────────────────────────────────────────────────────────────
// Reads a .env file from the current directory if it exists.
// Avoids adding the `dotenv` crate as a dependency — keeps it simple.

fn load_dotenv() {
    let path = std::path::Path::new(".env");
    if !path.exists() {
        return;
    }
    let Ok(contents) = std::fs::read_to_string(path) else { return };
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim().trim_matches('"').trim_matches('\'');
            // Don't override variables already set in the environment
            if std::env::var(key).is_err() {
                std::env::set_var(key, value);
            }
        }
    }
}
