#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, seed_patient, SEED_TEMPLATE_ID,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Get the first statement ID from the seed template.
async fn first_seed_statement_id(pool: &PgPool) -> Uuid {
    sqlx::query_scalar!(
        "SELECT id FROM consent_statements WHERE template_id = $1 ORDER BY sort_order LIMIT 1",
        Uuid::parse_str(SEED_TEMPLATE_ID).unwrap(),
    )
    .fetch_one(pool).await.unwrap()
}

// ── createConsentTemplate tests ───────────────────────────────────────────────

#[sqlx::test]
async fn test_create_consent_template_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "version": "2.0",
            "title": "Updated Consent",
            "statements": [
                { "title": "Treatment", "body": "I consent to treatment.", "requiresInitials": true },
                { "body": "I understand the risks.", "isClosing": true }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateConsentTemplate($input: CreateConsentTemplateInput!) {
            createConsentTemplate(input: $input) {
                id version title isActive
                statements { sortOrder title body requiresInitials isClosing }
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let tmpl = &data["createConsentTemplate"];
    assert_eq!(tmpl["version"], "2.0");
    assert_eq!(tmpl["title"], "Updated Consent");
    assert_eq!(tmpl["isActive"], true);

    let stmts = tmpl["statements"].as_array().unwrap();
    assert_eq!(stmts.len(), 2);
    assert_eq!(stmts[0]["sortOrder"], 1);
    assert_eq!(stmts[0]["title"], "Treatment");
    assert_eq!(stmts[0]["requiresInitials"], true);
    assert_eq!(stmts[1]["isClosing"], true);

    // Assert — DB: template persisted
    let db_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM consent_templates WHERE version = '2.0'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_count, 1);

    // Assert — DB: statements persisted
    let tmpl_id = Uuid::parse_str(tmpl["id"].as_str().unwrap()).unwrap();
    let stmt_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM consent_statements WHERE template_id = $1",
        tmpl_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(stmt_count, 2);

    // Assert — audit
    assert_audit_logged(&pool, "consent_template", "created").await;
}

#[sqlx::test]
async fn test_create_consent_template_deactivates_previous(pool: PgPool) {
    // Arrange — seed template v1.0 is active
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Verify seed template is active
    let seed_active: bool = sqlx::query_scalar!(
        "SELECT is_active FROM consent_templates WHERE id = $1",
        Uuid::parse_str(SEED_TEMPLATE_ID).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(seed_active, "Seed template should start active");

    // Act — create v2.0 (deactivate_previous defaults to true)
    let vars = Variables::from_json(json!({
        "input": {
            "version": "2.0",
            "statements": [{ "body": "New consent text." }]
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateConsentTemplate($input: CreateConsentTemplateInput!) {
            createConsentTemplate(input: $input) { id isActive }
        }"#,
        vars,
    ).await;

    // Assert — seed template now inactive
    let seed_active: bool = sqlx::query_scalar!(
        "SELECT is_active FROM consent_templates WHERE id = $1",
        Uuid::parse_str(SEED_TEMPLATE_ID).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(!seed_active, "Previous template should be deactivated");
}

#[sqlx::test]
async fn test_create_consent_template_rejects_empty_statements(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": { "version": "3.0", "statements": [] }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateConsentTemplate($input: CreateConsentTemplateInput!) {
            createConsentTemplate(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_create_consent_template_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "input": { "version": "2.0", "statements": [{ "body": "Text" }] }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateConsentTemplate($input: CreateConsentTemplateInput!) {
            createConsentTemplate(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── signConsent tests ─────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_sign_consent_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let stmt_id = first_seed_statement_id(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — sign one statement with initials
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": SEED_TEMPLATE_ID,
            "signatures": [{
                "statementId": stmt_id.to_string(),
                "initialsText": "JD",
                "signerRole": "patient"
            }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SignConsent($input: SignConsentInput!) {
            signConsent(input: $input) {
                id patientId statementId templateVersion
                initialsText signerRole statementBody
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let sigs = data["signConsent"].as_array().unwrap();
    assert_eq!(sigs.len(), 1);
    assert_eq!(sigs[0]["initialsText"], "JD");
    assert_eq!(sigs[0]["signerRole"], "patient");
    assert_eq!(sigs[0]["templateVersion"], "1.0");
    // statement_body is denormalized from the statement
    assert!(!sigs[0]["statementBody"].as_str().unwrap().is_empty());

    // Assert — DB: signature persisted and immutable
    let db_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_consent_signatures WHERE patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_count, 1);

    // Assert — DB: denormalized fields preserved
    let db_body: String = sqlx::query_scalar!(
        "SELECT statement_body FROM patient_consent_signatures WHERE patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap();
    assert!(!db_body.is_empty(), "Statement body should be denormalized into signature");

    // Assert — audit
    assert_audit_logged(&pool, "consent", "created").await;
}

#[sqlx::test]
async fn test_sign_consent_rejects_duplicate_signature(pool: PgPool) {
    // Arrange — sign once, then try to sign the same statement again
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let stmt_id = first_seed_statement_id(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let sign_query = r#"mutation SignConsent($input: SignConsentInput!) {
        signConsent(input: $input) { id }
    }"#;

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": SEED_TEMPLATE_ID,
            "signatures": [{ "statementId": stmt_id.to_string(), "initialsText": "JD" }]
        }
    }));

    // First sign — should succeed
    let resp = execute_with_vars(&schema, &ctx, sign_query, vars.clone()).await;
    assert!(resp.errors.is_empty());

    // Act — second sign of same statement → CONFLICT
    let resp = execute_with_vars(&schema, &ctx, sign_query, vars).await;

    // Assert — immutability enforced
    assert!(!resp.errors.is_empty());
    assert_eq!(error_code(&resp).as_deref(), Some("CONFLICT"));
}

#[sqlx::test]
async fn test_sign_consent_rejects_empty_signatures(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": SEED_TEMPLATE_ID,
            "signatures": []
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SignConsent($input: SignConsentInput!) {
            signConsent(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_sign_consent_rejects_nonexistent_template(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": Uuid::new_v4().to_string(),
            "signatures": [{ "statementId": Uuid::new_v4().to_string(), "initialsText": "JD" }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SignConsent($input: SignConsentInput!) {
            signConsent(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

#[sqlx::test]
async fn test_sign_consent_rejects_anonymous(pool: PgPool) {
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": SEED_TEMPLATE_ID,
            "signatures": [{ "statementId": Uuid::new_v4().to_string(), "initialsText": "JD" }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation SignConsent($input: SignConsentInput!) {
            signConsent(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_active_consent_template_returns_seed_template(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — fetch active template (clinic-wide, no branch)
    let resp = execute(
        &schema, &ctx,
        r#"query { activeConsentTemplate { id version title isActive statements { sortOrder body } } }"#,
    ).await;

    // Assert — seed template v1.0 with 12 statements
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let tmpl = &data["activeConsentTemplate"];
    assert_eq!(tmpl["version"], "1.0");
    assert_eq!(tmpl["isActive"], true);
    let stmts = tmpl["statements"].as_array().unwrap();
    assert_eq!(stmts.len(), 12, "Seed template should have 12 statements");
}

#[sqlx::test]
async fn test_active_consent_template_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(
        &schema, &ctx,
        r#"query { activeConsentTemplate { id } }"#,
    ).await;

    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_patient_consent_signatures_returns_signed_entries(pool: PgPool) {
    // Arrange — sign a statement, then query signatures
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let stmt_id = first_seed_statement_id(&pool).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Sign
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": SEED_TEMPLATE_ID,
            "signatures": [{ "statementId": stmt_id.to_string(), "initialsText": "JD" }]
        }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation SignConsent($input: SignConsentInput!) { signConsent(input: $input) { id } }"#,
        vars,
    ).await;

    // Act — query signatures
    let vars = Variables::from_json(json!({ "patientId": patient_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PatientConsentSignatures($patientId: UUID!) {
            patientConsentSignatures(patientId: $patientId) {
                initialsText signerRole templateVersion
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let sigs = data["patientConsentSignatures"].as_array().unwrap();
    assert_eq!(sigs.len(), 1);
    assert_eq!(sigs[0]["initialsText"], "JD");
}

// ═══════════════════════════════════════════════════════════════════════════════
// Task 33: Statement category tests (initials, informational, closing)
// ═══════════════════════════════════════════════════════════════════════════════

const CREATE_TEMPLATE_MUTATION: &str = r#"
    mutation CreateConsentTemplate($input: CreateConsentTemplateInput!) {
        createConsentTemplate(input: $input) {
            id statements { id sortOrder requiresInitials isClosing }
        }
    }
"#;

const SIGN_CONSENT_MUTATION: &str = r#"
    mutation SignConsent($input: SignConsentInput!) {
        signConsent(input: $input) { id statementId }
    }
"#;

/// Helper: create a template with all three statement types.
/// Returns (template_id, initials_stmt_id, informational_stmt_id, closing_stmt_id).
async fn create_mixed_template(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
) -> (String, String, String, String) {
    let vars = Variables::from_json(json!({
        "input": {
            "version": "test-mixed",
            "statements": [
                { "title": "Treatment", "body": "I consent to treatment.", "requiresInitials": true, "isClosing": false },
                { "body": "Dentistry is not an exact science.", "requiresInitials": false, "isClosing": false },
                { "body": "I authorize the doctors to proceed.", "requiresInitials": false, "isClosing": true }
            ]
        }
    }));
    let resp = execute_with_vars(schema, ctx, CREATE_TEMPLATE_MUTATION, vars).await;
    assert!(resp.errors.is_empty(), "create_mixed_template failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let tmpl = &data["createConsentTemplate"];
    let tmpl_id = tmpl["id"].as_str().unwrap().to_string();
    let stmts = tmpl["statements"].as_array().unwrap();
    let initials_id = stmts[0]["id"].as_str().unwrap().to_string();
    let informational_id = stmts[1]["id"].as_str().unwrap().to_string();
    let closing_id = stmts[2]["id"].as_str().unwrap().to_string();
    (tmpl_id, initials_id, informational_id, closing_id)
}

#[sqlx::test]
async fn test_sign_mixed_template_only_signable_statements(pool: PgPool) {
    // Arrange — template with initials + informational + closing
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, initials_id, _info_id, closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — sign only the signable statements (initials + closing), skip informational
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": initials_id, "initialsText": "JD", "signerRole": "patient" },
                { "statementId": closing_id, "signatureData": "data:image/png;base64,abc123", "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert — success
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let sigs = data["signConsent"].as_array().unwrap();
    assert_eq!(sigs.len(), 2);

    // Assert — DB: only 2 signatures (not 3)
    let db_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_consent_signatures WHERE patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_count, 2);
}

#[sqlx::test]
async fn test_sign_rejects_informational_statement(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, _initials_id, info_id, _closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — try to sign the informational statement
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": info_id, "initialsText": "JD", "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("does not require a signature"));
}

#[sqlx::test]
async fn test_sign_rejects_initials_without_text(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, initials_id, _info_id, _closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — initials statement with empty initialsText
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": initials_id, "initialsText": "", "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Initials required"));
}

#[sqlx::test]
async fn test_sign_rejects_initials_without_text_null(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, initials_id, _info_id, _closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — initials statement with null initialsText (omitted)
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": initials_id, "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Initials required"));
}

#[sqlx::test]
async fn test_sign_rejects_closing_without_signature_data(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, _initials_id, _info_id, closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — closing statement with empty signatureData
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": closing_id, "signatureData": "", "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Signature required for closing"));
}

#[sqlx::test]
async fn test_sign_rejects_closing_without_signature_data_null(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, _initials_id, _info_id, closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — closing statement with null signatureData (omitted)
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": closing_id, "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Signature required for closing"));
}

#[sqlx::test]
async fn test_sign_rejects_statement_from_wrong_template(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let (tmpl_id, _initials_id, _info_id, _closing_id) = create_mixed_template(&schema, &ctx).await;

    // Act — use a statement ID from the seed template against the mixed template
    let seed_stmt_id = first_seed_statement_id(&pool).await;
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "templateId": tmpl_id,
            "signatures": [
                { "statementId": seed_stmt_id.to_string(), "initialsText": "JD", "signerRole": "patient" }
            ]
        }
    }));
    let resp = execute_with_vars(&schema, &ctx, SIGN_CONSENT_MUTATION, vars).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("does not belong to the specified template"));
}
