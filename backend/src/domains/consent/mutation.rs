use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    ConsentSignature, ConsentSignatureRow,
    ConsentStatement, ConsentStatementRow,
    ConsentTemplate, ConsentTemplateRow,
    CreateConsentTemplateInput, SignConsentInput,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct ConsentMutation;

#[Object]
impl ConsentMutation {
    /// Create a new consent template version with its statements — admin only.
    async fn create_consent_template(
        &self,
        ctx: &Context<'_>,
        input: CreateConsentTemplateInput,
        deactivate_previous: Option<bool>,
    ) -> AppResult<ConsentTemplate> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        if input.statements.is_empty() {
            return Err(AppError::BadRequest(
                "A consent template must have at least one statement.".into()
            ).extend());
        }

        let title = input.title.unwrap_or_else(|| "Informed Consent".into());
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        if deactivate_previous.unwrap_or(true) {
            sqlx::query!(
                r#"UPDATE consent_templates SET is_active = FALSE, updated_at = NOW()
                   WHERE is_active = TRUE
                     AND ($1::uuid IS NULL AND branch_id IS NULL OR branch_id = $1)"#,
                input.branch_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        let template_id = Uuid::new_v4();
        let template_row = sqlx::query_as!(
            ConsentTemplateRow,
            r#"INSERT INTO consent_templates (id, branch_id, version, title, is_active)
               VALUES ($1, $2, $3, $4, TRUE)
               RETURNING id, branch_id, version, title, is_active, created_at, updated_at"#,
            template_id, input.branch_id, input.version, title,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let mut statements = Vec::new();
        for (i, s) in input.statements.iter().enumerate() {
            let row = sqlx::query_as!(
                ConsentStatementRow,
                r#"INSERT INTO consent_statements
                     (id, template_id, sort_order, title, body, requires_initials, is_closing)
                   VALUES ($1, $2, $3, $4, $5, $6, $7)
                   RETURNING id, template_id, sort_order, title, body,
                             requires_initials, is_closing, created_at"#,
                Uuid::new_v4(),
                template_id,
                (i + 1) as i32,
                s.title,
                s.body,
                s.requires_initials.unwrap_or(true),
                s.is_closing.unwrap_or(false),
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
            statements.push(ConsentStatement::from(row));
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "consent_template",
            Some(&template_id.to_string()),
            Some(&template_row.version),
            Some(&format!("{} statements", statements.len())), app_ctx).await;

        Ok(ConsentTemplate {
            id:         template_row.id,
            branch_id:  template_row.branch_id,
            version:    template_row.version,
            title:      template_row.title,
            is_active:  template_row.is_active,
            statements,
            created_at: template_row.created_at,
            updated_at: template_row.updated_at,
        })
    }

    /// Record consent signatures/initials for a patient.
    /// Immutable — once recorded, cannot be changed.
    async fn sign_consent(
        &self,
        ctx: &Context<'_>,
        input: SignConsentInput,
    ) -> AppResult<Vec<ConsentSignature>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        if input.signatures.is_empty() {
            return Err(AppError::BadRequest("No signatures provided.".into()).extend());
        }

        let template = sqlx::query!(
            "SELECT version FROM consent_templates WHERE id = $1",
            input.template_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(
            format!("Consent template {} not found", input.template_id)
        ).extend())?;

        // Check for duplicates — UNIQUE (patient_id, statement_id, signer_role)
        let statement_ids: Vec<Uuid> = input.signatures.iter()
            .map(|s| s.statement_id)
            .collect();
        let signer_roles: Vec<String> = input.signatures.iter()
            .map(|s| s.signer_role.clone().unwrap_or_else(|| "patient".into()))
            .collect();

        let already_signed: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM patient_consent_signatures
               WHERE patient_id = $1
                 AND statement_id = ANY($2)
                 AND signer_role = ANY($3)"#,
            input.patient_id,
            &statement_ids,
            &signer_roles,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        if already_signed > 0 {
            return Err(AppError::Conflict(
                "One or more statements have already been signed. \
                 Consent signatures cannot be modified once recorded.".into()
            ).extend());
        }

        // Fetch ALL statements for this template to classify them
        let all_statements = sqlx::query_as!(
            ConsentStatementRow,
            r#"SELECT id, template_id, sort_order, title, body,
                      requires_initials, is_closing, created_at
               FROM consent_statements
               WHERE template_id = $1
               ORDER BY sort_order"#,
            input.template_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Build a lookup of all statement IDs in this template
        let template_statement_ids: std::collections::HashSet<Uuid> =
            all_statements.iter().map(|s| s.id).collect();

        // Validate every submitted statement_id belongs to this template
        for sig in &input.signatures {
            if !template_statement_ids.contains(&sig.statement_id) {
                return Err(AppError::BadRequest(
                    format!("Statement {} does not belong to the specified template.", sig.statement_id)
                ).extend());
            }
        }

        // Reject signatures for informational statements (requires_initials=false AND is_closing=false)
        // and validate required input per statement type
        for sig in &input.signatures {
            let stmt = all_statements.iter().find(|s| s.id == sig.statement_id).unwrap();
            if !stmt.requires_initials && !stmt.is_closing {
                return Err(AppError::BadRequest(
                    format!("Statement {} does not require a signature.", sig.statement_id)
                ).extend());
            }
            if stmt.requires_initials {
                let has_initials = sig.initials_text.as_ref()
                    .map(|t| !t.trim().is_empty())
                    .unwrap_or(false);
                if !has_initials {
                    return Err(AppError::BadRequest(
                        format!("Initials required for statement {}.", sig.statement_id)
                    ).extend());
                }
            }
            if stmt.is_closing {
                let has_signature = sig.signature_data.as_ref()
                    .map(|d| !d.trim().is_empty())
                    .unwrap_or(false);
                if !has_signature {
                    return Err(AppError::BadRequest(
                        format!("Signature required for closing statement {}.", sig.statement_id)
                    ).extend());
                }
            }
        }

        // Build the filtered set of statement rows that were actually submitted
        let statement_rows: Vec<&ConsentStatementRow> = all_statements.iter()
            .filter(|s| statement_ids.contains(&s.id))
            .collect();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;
        let mut sig_ids: Vec<Uuid> = Vec::new();

        for sig_input in &input.signatures {
            let stmt = statement_rows.iter()
                .find(|s| s.id == sig_input.statement_id)
                .ok_or_else(|| AppError::BadRequest(
                    format!("Statement {} does not belong to the specified template.", sig_input.statement_id)
                ).extend())?;

            let signer_role = sig_input.signer_role.clone()
                .unwrap_or_else(|| "patient".into());

            let sig_id = Uuid::new_v4();
            sqlx::query!(
                r#"INSERT INTO patient_consent_signatures
                   (id, patient_id, statement_id, template_id, template_version,
                    statement_body, initials_text, signature_data, signer_role,
                    signed_by_user_id)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"#,
                sig_id,
                input.patient_id,
                sig_input.statement_id,
                input.template_id,
                template.version,
                stmt.body,
                sig_input.initials_text,
                sig_input.signature_data,
                signer_role,
                user_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            sig_ids.push(sig_id);
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        let rows = sqlx::query_as!(
            ConsentSignatureRow,
            r#"SELECT id, patient_id, statement_id, template_id,
                      template_version, statement_body,
                      initials_text, signature_data, signer_role,
                      signed_at, signed_by_user_id
               FROM patient_consent_signatures
               WHERE id = ANY($1)
               ORDER BY signed_at"#,
            &sig_ids,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            input.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            user_id,
            Some(claims.name.as_str()),
            "created", "consent",
            Some(&input.patient_id.to_string()),
            patient_name.as_deref(),
            Some(&format!("{} statement(s) signed, template v{}",
                sig_ids.len(), template.version)), app_ctx).await;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
