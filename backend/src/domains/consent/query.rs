use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    ConsentSignature, ConsentSignatureRow,
    ConsentStatementRow,
    ConsentTemplate, ConsentTemplateRow,
};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct ConsentQuery;

#[Object]
impl ConsentQuery {
    /// Fetch the active consent template for a branch (or clinic-wide if null).
    async fn active_consent_template(
        &self,
        ctx: &Context<'_>,
        branch_id: Option<Uuid>,
    ) -> AppResult<Option<ConsentTemplate>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let template_row = sqlx::query_as!(
            ConsentTemplateRow,
            r#"SELECT id, branch_id, version, title, is_active, created_at, updated_at
               FROM consent_templates
               WHERE is_active = TRUE
                 AND (branch_id = $1 OR branch_id IS NULL)
               ORDER BY branch_id NULLS LAST, created_at DESC
               LIMIT 1"#,
            branch_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let Some(t) = template_row else { return Ok(None) };

        let statement_rows = sqlx::query_as!(
            ConsentStatementRow,
            r#"SELECT id, template_id, sort_order, title, body,
                      requires_initials, is_closing, created_at
               FROM consent_statements
               WHERE template_id = $1
               ORDER BY sort_order"#,
            t.id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(Some(ConsentTemplate {
            id:         t.id,
            branch_id:  t.branch_id,
            version:    t.version,
            title:      t.title,
            is_active:  t.is_active,
            statements: statement_rows.into_iter().map(Into::into).collect(),
            created_at: t.created_at,
            updated_at: t.updated_at,
        }))
    }

    /// List all consent templates — admin only.
    async fn consent_templates(&self, ctx: &Context<'_>) -> AppResult<Vec<ConsentTemplate>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let template_rows = sqlx::query_as!(
            ConsentTemplateRow,
            r#"SELECT id, branch_id, version, title, is_active, created_at, updated_at
               FROM consent_templates
               ORDER BY branch_id NULLS FIRST, created_at DESC"#,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let mut templates = Vec::new();
        for t in template_rows {
            let statement_rows = sqlx::query_as!(
                ConsentStatementRow,
                r#"SELECT id, template_id, sort_order, title, body,
                          requires_initials, is_closing, created_at
                   FROM consent_statements
                   WHERE template_id = $1
                   ORDER BY sort_order"#,
                t.id
            )
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

            templates.push(ConsentTemplate {
                id:         t.id,
                branch_id:  t.branch_id,
                version:    t.version,
                title:      t.title,
                is_active:  t.is_active,
                statements: statement_rows.into_iter().map(Into::into).collect(),
                created_at: t.created_at,
                updated_at: t.updated_at,
            });
        }
        Ok(templates)
    }

    /// Fetch all consent signatures for a patient.
    async fn patient_consent_signatures(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Vec<ConsentSignature>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as!(
            ConsentSignatureRow,
            r#"SELECT id, patient_id, statement_id, template_id,
                      template_version, statement_body,
                      initials_text, signature_data, signer_role,
                      signed_at, signed_by_user_id
               FROM patient_consent_signatures
               WHERE patient_id = $1
               ORDER BY signed_at"#,
            patient_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
