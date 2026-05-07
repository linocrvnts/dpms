use std::sync::Arc;

use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{presigned_get_url, PatientAttachment, PatientAttachmentFilter, PatientAttachmentRow};
use crate::config::Config;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

/// Extract the S3 client from GraphQL context.
fn require_s3_client<'a>(ctx: &'a Context<'_>) -> AppResult<&'a aws_sdk_s3::Client> {
    ctx.data_opt::<aws_sdk_s3::Client>()
        .ok_or_else(|| {
            use crate::error::ErrorExtensions;
            AppError::Internal("Upload service not configured".into()).extend()
        })
}

#[derive(Default)]
pub struct UploadQuery;

#[Object]
impl UploadQuery {
    /// List attachments for a patient.
    ///
    /// PHI — requires revocation-checked auth and writes an audit log.
    /// Returns attachments with presigned GET URLs (1-hour expiry).
    async fn patient_attachments(
        &self,
        ctx: &Context<'_>,
        filter: PatientAttachmentFilter,
    ) -> AppResult<Vec<PatientAttachment>> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let s3_client = require_s3_client(ctx)?;
        let config = ctx.data_unchecked::<Arc<Config>>();

        // 2. Query attachments
        let search = filter.search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        let rows = sqlx::query_as_unchecked!(
            PatientAttachmentRow,
            r#"SELECT
                 pa.id, pa.patient_id, pa.s3_key, pa.file_name, pa.content_type,
                 pa.file_size, pa.category, pa.description, pa.uploaded_by,
                 u.first_name || ' ' || u.last_name AS uploader_name,
                 pa.created_at
               FROM patient_attachments pa
               LEFT JOIN users u ON pa.uploaded_by = u.id
               WHERE pa.patient_id = $1
                 AND pa.deleted_at IS NULL
                 AND ($2::text IS NULL OR pa.category = $2)
                 AND ($3::text IS NULL OR LOWER(pa.file_name) LIKE $3)
               ORDER BY pa.created_at DESC"#,
            filter.patient_id,
            filter.category as Option<String>,
            search as Option<String>,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // 3. Generate presigned GET URLs
        let mut attachments = Vec::with_capacity(rows.len());
        for row in rows {
            let url = presigned_get_url(s3_client, &config.s3.patient_files_bucket, &row.s3_key)
                .await
                .gql()?;

            attachments.push(PatientAttachment {
                id: row.id,
                patient_id: row.patient_id,
                file_name: row.file_name,
                content_type: row.content_type,
                file_size: row.file_size,
                category: row.category,
                description: row.description,
                uploaded_by: row.uploaded_by,
                uploaded_by_name: row.uploader_name,
                url,
                created_at: row.created_at,
            });
        }

        // 4. Audit log — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            filter.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten()
         .unwrap_or_else(|| filter.patient_id.to_string());
        let detail = format!("Listed {} attachments", attachments.len());
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "accessed",
            "patient_attachment",
            Some(&filter.patient_id.to_string()),
            Some(&patient_name),
            Some(&detail),
            app_ctx,
        )
        .await;

        Ok(attachments)
    }
}
