#![recursion_limit = "512"]
//! # Dental Clinic Backend
//!
//! AWS Lambda function serving a GraphQL API for the dental clinic system.
//!
//! ## Architecture
//!
//! ```text
//! API Gateway (HTTP API)
//!     ↓
//! Lambda Handler  (main.rs)
//!     ↓
//! GraphQL Schema  (schema.rs)
//!     ├─→ Query / Mutation
//!     │       ├─→ auth      (login, invite, password ops — Argon2id)
//!     │       ├─→ patients  (CRUD)
//!     │       ├─→ appointments (CRUD)
//!     │       ├─→ staff     (CRUD)
//!     │       ├─→ treatments (CRUD)
//!     │       ├─→ billing   (invoices)
//!     │       └─→ inventory (items, reorder)
//!     ↓
//! PostgreSQL (via sqlx)
//! ```
//!
//! ## Deployment
//!
//! Single Lambda function (512 MB) serving all routes:
//!
//!   - `POST /graphql`                    — GraphQL endpoint (all domains)
//!   - `GET  /graphql`                    — GraphQL playground (disabled in prod)
//!   - `GET  /health`                     — health check
//!   - `POST /auth/logout`               — cookie session clear
//!
//! Patient asset cookies (`POST /auth/patient-assets-cookies`) are served by
//! a dedicated non-VPC Lambda (`LAMBDA_MODE=patient-assets`). That endpoint
//! only needs JWT + SSM + RSA — no database access.
//!
//! 512 MB gives adequate CPU for Argon2id password hashing during login
//! (Lambda scales CPU proportionally to memory).

use lambda_runtime::{run, service_fn, Error, LambdaEvent};
use serde_json::{json, Value};
use std::sync::Arc;
use tracing::info;

use cervantiq_backend::config::Config;
use cervantiq_backend::context::AppContext;
use cervantiq_backend::db;
use cervantiq_backend::domains::mailer::{create_transport, DeliveryMode};
use cervantiq_backend::schema;

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_max_level(
            std::env::var("LOG_LEVEL")
                .unwrap_or_else(|_| "warn".into())
                .parse::<tracing::Level>()
                .unwrap_or(tracing::Level::WARN)
        )
        .with_target(false)
        .without_time()
        .init();

    info!("Initializing dental-backend Lambda");

    let config = Config::from_env()
        .map_err(|e| format!("Config error: {}", e))?;

    // Validate configuration and log status — fails fast on critical errors
    config.validate()
        .map_err(|e| format!("Config validation error: {}", e))?;

    // Eagerly connect during cold start so the first warm invocation pays no
    // connection setup cost. PgPool is internally Arc-backed — cloning it is
    // a cheap reference-count increment, not a new connection.
    let pool = db::create_pool(&config).await
        .map_err(|e| format!("DB pool error: {}", e))?;

    // Initialize S3 client when any upload bucket is configured.
    // On Lambda this uses the execution role — no explicit credentials needed.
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
    // On Lambda this uses the execution role — no explicit credentials needed.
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

    // Wrap config in Arc so per-invocation clones are O(1) pointer copies,
    // not String allocations. Recommended by AWS Lambda Managed Instances docs:
    // "wrap shared state in Arc and clone the Arc into each invocation."
    let config = Arc::new(config);

    // Schema is also Arc-backed internally (async-graphql). The pool is
    // embedded inside the schema via .data(pool), so it is shared too.
    let schema = schema::build(&config, pool, s3_client, email_transport);

    info!("Lambda initialized — handler ready");

    let func = service_fn(move |event: LambdaEvent<Value>| {
        // Both clones are O(1) Arc reference-count increments.
        let schema = schema.clone();
        let config = Arc::clone(&config);
        async move { handler(event, schema, config).await }
    });

    run(func).await
}

async fn handler(
    event: LambdaEvent<Value>,
    schema: schema::AppSchema,
    config: Arc<Config>,
) -> Result<Value, Error> {
    let payload = &event.payload;

    // Support both API Gateway v1 (REST) and v2 (HTTP) payload formats
    let method = payload["requestContext"]["http"]["method"]
        .as_str()
        .or_else(|| payload["httpMethod"].as_str())
        .unwrap_or("POST");

    let path = payload["requestContext"]["http"]["path"]
        .as_str()
        .or_else(|| payload["path"].as_str())
        .unwrap_or("/graphql");

    // ── CORS headers ──────────────────────────────────────────────────────────
    // In cookie mode the origin must be explicit (not "*") for credentials to work.
    let cors_origin = config.server.cors_origin.clone();
    let base_headers = json!({
        "content-type": "application/json",
        "access-control-allow-origin": cors_origin,
        "access-control-allow-headers": "content-type,authorization",
        "access-control-allow-credentials": "true"
    });

    // ── Preflight ─────────────────────────────────────────────────────────────
    if method == "OPTIONS" {
        return Ok(json!({
            "statusCode": 204,
            "headers": base_headers
        }));
    }

    // ── Health check ──────────────────────────────────────────────────────────
    if path == "/health" {
        return Ok(json!({
            "statusCode": 200,
            "headers": { "content-type": "application/json" },
            "body": r#"{"status":"ok"}"#
        }));
    }

    // ── Logout (cookie mode only) ─────────────────────────────────────────────
    // Clears the HttpOnly cookie by setting Max-Age=0.
    if method == "POST" && path == "/auth/logout" {
        let mut headers = base_headers.clone();
        if config.auth.cookie_mode {
            let domain_attr = if config.auth.cookie_domain.is_empty() {
                String::new()
            } else {
                format!("; Domain={}", config.auth.cookie_domain)
            };
            headers["set-cookie"] = json!(format!(
                "token=; HttpOnly; Secure; SameSite=None; Path=/; Max-Age=0{}",
                domain_attr
            ));
        }
        return Ok(json!({
            "statusCode": 200,
            "headers": headers,
            "body": r#"{"ok":true}"#
        }));
    }

    // ── GraphQL playground (GET) ──────────────────────────────────────────────
    // Disabled in production when DISABLE_INTROSPECTION=true.
    if method == "GET" && path == "/graphql" {
        if config.server.disable_introspection {
            return Ok(json!({
                "statusCode": 404,
                "headers": { "content-type": "application/json" },
                "body": r#"{"message":"Not found"}"#
            }));
        }
        return Ok(json!({
            "statusCode": 200,
            "headers": { "content-type": "text/html" },
            "body": graphql_playground_html()
        }));
    }

    // ── Reject non-GraphQL requests ───────────────────────────────────────────
    if method != "POST" || path != "/graphql" {
        return Ok(json!({
            "statusCode": 404,
            "headers": { "content-type": "application/json" },
            "body": r#"{"message":"Not found"}"#
        }));
    }

    // ── Resolve auth token ────────────────────────────────────────────────────
    // Local mode:  read Authorization: Bearer <token> header
    // Cookie mode: read the HttpOnly cookie named "token"
    //              API Gateway v2 passes cookies as an array in event.cookies
    let auth_header = if config.auth.cookie_mode {
        // Extract token from cookie and reformat as a Bearer value so the
        // rest of the pipeline (AppContext) stays unchanged.
        extract_token_from_cookies(payload)
            .map(|t| format!("Bearer {}", t))
    } else {
        payload["headers"]["authorization"]
            .as_str()
            .or_else(|| payload["headers"]["Authorization"].as_str())
            .map(|s| s.to_string())
    };

    // ── Execute GraphQL ───────────────────────────────────────────────────────
    let body_str = payload["body"].as_str().unwrap_or("{}");
    let gql_request: async_graphql::Request = serde_json::from_str(body_str)
        .unwrap_or_else(|_| async_graphql::Request::new("{ __typename }"));

    // ── Extract client IP — DPA (RA 10173) / NPC Circular 2016-01 ─────────────
    // API Gateway v2 puts source IP in requestContext.http.sourceIp
    // API Gateway v1 puts it in requestContext.identity.sourceIp
    // X-Forwarded-For header is also available (first entry = client)
    let ip_address = payload["requestContext"]["http"]["sourceIp"]
        .as_str()
        .or_else(|| payload["requestContext"]["identity"]["sourceIp"].as_str())
        .or_else(|| {
            payload["headers"]["x-forwarded-for"]
                .as_str()
                .or_else(|| payload["headers"]["X-Forwarded-For"].as_str())
                .and_then(|s| s.split(',').next())
                .map(|s| s.trim())
        })
        .map(|s| s.to_string());

    let user_agent = payload["headers"]["user-agent"]
        .as_str()
        .or_else(|| payload["headers"]["User-Agent"].as_str())
        .map(|s| s.to_string());

    let ctx = AppContext {
        auth_header,
        jwt_secret: config.auth.jwt_secret.clone(),
        cookie_mode: config.auth.cookie_mode,
        jwt_expiry_secs: config.auth.jwt_expiry_secs,
        ip_address,
        user_agent,
    };

    let response = schema.execute(gql_request.data(ctx)).await;

    // Serialise to a mutable JSON value so we can post-process in cookie mode.
    let mut body_json = serde_json::to_value(&response)
        .unwrap_or_else(|_| json!({"errors":[{"message":"serialization error"}]}));

    // ── Cookie mode: intercept auth tokens ────────────────────────────────────
    // Resolvers that return tokens: login, acceptInvite.
    // Here we extract the token, set it as an HttpOnly cookie, and blank it in
    // the body so the raw JWT never reaches the browser's JavaScript context.
    let mut headers = base_headers.clone();

    if config.auth.cookie_mode {
        // Check both login and acceptInvite response paths for a token
        let token_paths = ["/data/login/token", "/data/acceptInvite/token"];
        let domain_attr = if config.auth.cookie_domain.is_empty() {
            String::new()
        } else {
            format!("; Domain={}", config.auth.cookie_domain)
        };
        for token_path in &token_paths {
            if let Some(token) = body_json
                .pointer(token_path)
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
            {
                if !token.is_empty() {
                    // Set the HttpOnly cookie
                    headers["set-cookie"] = json!(format!(
                        "token={}; HttpOnly; Secure; SameSite=None; Path=/; Max-Age={}{}",
                        token, config.auth.jwt_expiry_secs, domain_attr
                    ));
                    // Blank the token in the response body — JS never sees it
                    if let Some(t) = body_json.pointer_mut(token_path) {
                        *t = json!("");
                    }
                    break; // only one token per response
                }
            }
        }
    }

    let body = serde_json::to_string(&body_json)
        .unwrap_or_else(|_| r#"{"errors":[{"message":"serialization error"}]}"#.into());

    Ok(json!({
        "statusCode": 200,
        "headers": headers,
        "body": body
    }))
}

/// Extract the `token` cookie value from the API Gateway v2 event.
/// API Gateway v2 passes cookies as an array: ["token=abc", "other=xyz"]
fn extract_token_from_cookies(payload: &Value) -> Option<String> {
    // API Gateway HTTP API v2 — cookies array
    if let Some(cookies) = payload["cookies"].as_array() {
        for cookie in cookies {
            if let Some(s) = cookie.as_str() {
                if let Some(token) = s.strip_prefix("token=") {
                    return Some(token.to_string());
                }
            }
        }
    }
    // API Gateway REST API v1 — single Cookie header
    if let Some(cookie_header) = payload["headers"]["cookie"]
        .as_str()
        .or_else(|| payload["headers"]["Cookie"].as_str())
    {
        for part in cookie_header.split(';') {
            let part = part.trim();
            if let Some(token) = part.strip_prefix("token=") {
                return Some(token.to_string());
            }
        }
    }
    None
}

fn graphql_playground_html() -> &'static str {
    r#"<!DOCTYPE html>
<html>
<head><title>Dental API — GraphQL Playground</title>
<link rel="stylesheet" href="https://unpkg.com/graphiql/graphiql.min.css" />
</head>
<body style="margin:0">
<div id="graphiql" style="height:100vh"></div>
<script crossorigin src="https://unpkg.com/react/umd/react.production.min.js"></script>
<script crossorigin src="https://unpkg.com/react-dom/umd/react-dom.production.min.js"></script>
<script crossorigin src="https://unpkg.com/graphiql/graphiql.min.js"></script>
<script>
  ReactDOM.render(
    React.createElement(GraphiQL, { fetcher: GraphiQL.createFetcher({ url: '/graphql' }) }),
    document.getElementById('graphiql')
  );
</script>
</body>
</html>"#
}
