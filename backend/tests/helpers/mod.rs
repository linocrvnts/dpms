use std::sync::Arc;

use async_graphql::{EmptySubscription, Schema};
use sqlx::PgPool;
use uuid::Uuid;

use cervantiq_backend::config::{Config, AppConfig, ServerConfig, DatabaseConfig, AuthConfig, EmailConfig, S3Config, PatientAssetsConfig};
use cervantiq_backend::context::AppContext;
use cervantiq_backend::domains::auth::jwt::create_token;
use cervantiq_backend::schema::{AppSchema, MutationRoot, QueryRoot};

pub mod seed;

// ── Constants ─────────────────────────────────────────────────────────────────

/// JWT secret used in all tests (must be ≥32 chars).
pub const TEST_JWT_SECRET: &str = "test-secret-that-is-at-least-32-characters-long!!";

/// Argon2id hash for password "ChangeMe123!" — shared across all test files.
pub const KNOWN_HASH: &str = "$argon2id$v=19$m=4096,t=3,p=1$HD0CUKc9gD+RPgq1gm98pA$ylnMRZfOnNr2HQaS0ZSQy3dVem9559fPQ6ghTp+bffw";

/// The seed migration inserts a branch with this well-known ID.
pub const SEED_BRANCH_ID: &str = "00000000-0000-0000-0000-000000000001";

/// The seed migration inserts a consent template with this well-known ID.
pub const SEED_TEMPLATE_ID: &str = "10000000-0000-0000-0000-000000000001";

// ── Schema & Context ──────────────────────────────────────────────────────────

/// Build a test GraphQL schema wired to the given pool.
pub fn test_schema(pool: PgPool) -> AppSchema {
    let config = Arc::new(Config {
        app: AppConfig {
            name: "Test Clinic".to_string(),
            short_name: "Test".to_string(),
        },
        server: ServerConfig {
            cors_origin: "*".to_string(),
            disable_introspection: false,
            enabled_domains: vec![],
            frontend_url: "http://localhost:5173".to_string(),
        },
        database: DatabaseConfig {
            url: String::new(),
        },
        auth: AuthConfig {
            jwt_secret: TEST_JWT_SECRET.to_string(),
            jwt_expiry_secs: 86400,
            cookie_mode: false,
            invite_expiry_secs: 172800,
            login_max_attempts: 5,
            login_window_secs: 900,
            reset_expiry_secs: 3600,
        },
        email: EmailConfig {
            from_email: String::new(),
            from_name: "Test Clinic".to_string(),
            region: "us-west-2".to_string(),
            delivery_mode: cervantiq_backend::domains::mailer::DeliveryMode::Sync,
        },
        s3: S3Config {
            region: "us-west-2".to_string(),
            public_assets_bucket: String::new(),
            cdn_domain: String::new(),
            patient_files_bucket: String::new(),
            events_bucket: String::new(),
            mailer_jobs_prefix: "mailer/jobs/".to_string(),
            mailer_failed_prefix: "mailer/failed/".to_string(),
        },
        patient_assets: PatientAssetsConfig {
            domain: String::new(),
            key_pair_id: String::new(),
            private_key_param: String::new(),
            cookie_ttl_secs: 900,
            cookie_domain: String::new(),
        },
    });

    Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .data(pool)
    .data(config)
    .limit_depth(10)
    .limit_complexity(500)
    .finish()
}

/// Create an AppContext with a valid JWT for the given role.
pub fn auth_context(user_id: Uuid, name: &str, role: &str) -> AppContext {
    let token = create_token(user_id, name, role, TEST_JWT_SECRET, 86400)
        .expect("Failed to create test token");

    AppContext {
        auth_header:    Some(format!("Bearer {}", token)),
        jwt_secret:     TEST_JWT_SECRET.to_string(),
        cookie_mode:    false,
        jwt_expiry_secs: 86400,
        ip_address:     Some("127.0.0.1".to_string()),
        user_agent:     Some("test-agent".to_string()),
    }
}

/// Create an AppContext with no auth (anonymous).
pub fn anon_context() -> AppContext {
    AppContext {
        auth_header:    None,
        jwt_secret:     TEST_JWT_SECRET.to_string(),
        cookie_mode:    false,
        jwt_expiry_secs: 86400,
        ip_address:     None,
        user_agent:     None,
    }
}

// ── Execution helpers ─────────────────────────────────────────────────────────

/// Execute a GraphQL query against the test schema with the given context.
pub async fn execute(
    schema: &AppSchema,
    ctx: &AppContext,
    query: &str,
) -> async_graphql::Response {
    let request = async_graphql::Request::new(query)
        .data(ctx.clone());
    schema.execute(request).await
}

/// Execute a GraphQL query with variables.
pub async fn execute_with_vars(
    schema: &AppSchema,
    ctx: &AppContext,
    query: &str,
    variables: async_graphql::Variables,
) -> async_graphql::Response {
    let request = async_graphql::Request::new(query)
        .data(ctx.clone())
        .variables(variables);
    schema.execute(request).await
}

// ── Assertion helpers ─────────────────────────────────────────────────────────

/// Extract the error code from the first error in a response.
pub fn error_code(resp: &async_graphql::Response) -> Option<String> {
    resp.errors.first()
        .and_then(|e| e.extensions.as_ref())
        .and_then(|ext| ext.get("code"))
        .and_then(|v| match v {
            async_graphql::Value::String(s) => Some(s.clone()),
            _ => None,
        })
}

/// Assert that a response is an UNAUTHORIZED error.
/// Handles both `error_code = "UNAUTHORIZED"` (from `require_auth`) and
/// the message-only path (from `require_auth_checked` which wraps without code extension).
pub fn assert_unauthorized(resp: &async_graphql::Response) {
    assert!(!resp.errors.is_empty(), "Expected UNAUTHORIZED error, got success");
    let has_code = error_code(resp).as_deref() == Some("UNAUTHORIZED");
    let has_msg  = resp.errors[0].message.contains("Authorization")
                || resp.errors[0].message.contains("Unauthorized");
    assert!(
        has_code || has_msg,
        "Expected UNAUTHORIZED, got: {:?}",
        resp.errors[0]
    );
}

/// Assert that an audit log entry was written for the given resource_type and action.
pub async fn assert_audit_logged(pool: &PgPool, resource_type: &str, action: &str) {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = $1 AND action::text = $2",
        resource_type,
        action,
    )
    .fetch_one(pool)
    .await
    .unwrap()
    .unwrap_or(0);
    assert!(
        count >= 1,
        "Expected audit log entry: action='{}' resource_type='{}', found 0",
        action, resource_type,
    );
}

// ── Seed helpers ──────────────────────────────────────────────────────────────

/// Seed a user with auto-generated name and email. Returns the user UUID.
pub async fn seed_user(pool: &PgPool, role: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO users (id, first_name, last_name, email, password_hash, role)
           VALUES ($1, 'Test', 'User', $2, $3, $4)"#,
        id,
        format!("test-{}@clinic.local", id),
        KNOWN_HASH,
        role,
    )
    .execute(pool)
    .await
    .expect("seed_user failed");
    id
}

/// Seed a user with explicit first/last name. Returns the user UUID.
pub async fn seed_user_named(pool: &PgPool, first: &str, last: &str, role: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO users (id, first_name, last_name, email, password_hash, role)
           VALUES ($1, $2, $3, $4, $5, $6)"#,
        id,
        first,
        last,
        format!("test-{}@clinic.local", id),
        KNOWN_HASH,
        role,
    )
    .execute(pool)
    .await
    .expect("seed_user_named failed");
    id
}

/// Seed a user with an explicit email (needed for login tests). Returns the user UUID.
pub async fn seed_user_with_email(pool: &PgPool, email: &str, role: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO users (id, first_name, last_name, email, password_hash, role)
           VALUES ($1, 'Test', 'User', $2, $3, $4)"#,
        id,
        email,
        KNOWN_HASH,
        role,
    )
    .execute(pool)
    .await
    .expect("seed_user_with_email failed");
    id
}

/// Seed a patient (Jane Doe). Returns the patient UUID.
pub async fn seed_patient(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query_unchecked!(
        r#"INSERT INTO patients (id, first_name, last_name, date_of_birth, gender)
           VALUES ($1, 'Jane', 'Doe', '1992-08-10', 'female'::gender)"#,
        id,
    )
    .execute(pool)
    .await
    .expect("seed_patient failed");
    id
}

/// Seed a complete medical history for a patient (all 7 required questions answered).
/// Used by tests that need to pass the medical history completeness guard.
pub async fn seed_complete_medical_history(pool: &PgPool, patient_id: Uuid) {
    let conditions = serde_json::json!([]);
    let missing_fields = serde_json::json!([]);
    sqlx::query!(
        r#"INSERT INTO patient_medical_history (
               patient_id,
               in_good_health, under_medical_treatment, has_serious_illness,
               has_been_hospitalized, taking_medications, uses_tobacco, uses_drugs_alcohol,
               conditions, completion_status, missing_fields
           ) VALUES ($1, true, false, false, false, false, false, false, $2, 'complete', $3)
           ON CONFLICT (patient_id) DO NOTHING"#,
        patient_id, conditions, missing_fields,
    )
    .execute(pool)
    .await
    .expect("seed_complete_medical_history failed");
}

/// Seed a treatment. Returns the treatment UUID.
pub async fn seed_treatment(pool: &PgPool, name: &str, price_cents: i64) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO treatments (id, name, category, base_price_cents) VALUES ($1, $2, 'General', $3)",
        id,
        name,
        price_cents,
    )
    .execute(pool)
    .await
    .expect("seed_treatment failed");
    id
}
