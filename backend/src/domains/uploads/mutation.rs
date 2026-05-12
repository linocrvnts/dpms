use std::sync::Arc;
use std::time::Duration;

use async_graphql::{Context, Object};
use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::types::{CompletedMultipartUpload, CompletedPart};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    delete_s3_object, generate_upload_key, presigned_get_url, upload_purpose_config,
    validate_upload_input, AddPatientAttachmentInput, CompleteMultipartInput,
    InitiateUploadInput, PatientAttachment, SetAvatarInput, UploadSession,
    VALID_CATEGORIES,
};
use crate::config::Config;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

/// Presigned URL expiry: 15 minutes.
const PRESIGN_EXPIRY_SECS: u64 = 900;

/// Single-part upload threshold: 5 MB.
const SINGLE_PART_MAX: i64 = 5 * 1024 * 1024;

/// Multipart part size: 5 MB.
const PART_SIZE: i64 = 5 * 1024 * 1024;

/// Determine the correct bucket for an S3 key by matching its path segment prefix.
/// Keys are formatted as `{path_segment}/{target_id}/{uuid}.{ext}`.
fn resolve_bucket_from_key<'a>(config: &'a Config, key: &str) -> Option<&'a str> {
    if key.starts_with("avatars/") {
        return Some(&config.s3.public_assets_bucket);
    }
    if key.starts_with("attachments/") || key.starts_with("patient-avatars/") {
        return Some(&config.s3.patient_files_bucket);
    }
    None
}

/// Extract the S3 client from GraphQL context, or return INTERNAL error.
fn require_s3_client<'a>(ctx: &'a Context<'_>) -> AppResult<&'a aws_sdk_s3::Client> {
    ctx.data_opt::<aws_sdk_s3::Client>()
        .ok_or_else(|| AppError::Internal("Upload service not configured".into()).extend())
}

/// Extract Config and verify at least one upload bucket is configured.
fn require_s3_config<'a>(ctx: &'a Context<'_>) -> AppResult<&'a Arc<Config>> {
    let config = ctx.data_unchecked::<Arc<Config>>();
    if !config.s3.uploads_enabled() {
        return Err(AppError::Internal("Upload service not configured".into()).extend());
    }
    Ok(config)
}

/// Build a PresigningConfig with the standard expiry.
fn presign_config() -> AppResult<PresigningConfig> {
    PresigningConfig::builder()
        .expires_in(Duration::from_secs(PRESIGN_EXPIRY_SECS))
        .build()
        .map_err(|e| AppError::Internal(format!("Presign config error: {}", e)).extend())
}

#[derive(Default)]
pub struct UploadMutation;

#[Object]
impl UploadMutation {
    /// Initiate a file upload by generating presigned URL(s).
    ///
    /// For files ≤ 5 MB: returns a single presigned PUT URL.
    /// For files > 5 MB: creates an S3 multipart upload and returns
    /// presigned UploadPart URLs for each chunk.
    ///
    /// The client uploads directly to S3, then calls a domain-specific
    /// mutation (e.g. `addPatientAttachment`, `setAvatar`) to persist the key.
    async fn initiate_upload(
        &self,
        ctx: &Context<'_>,
        input: InitiateUploadInput,
    ) -> AppResult<UploadSession> {
        // 1. Authenticate
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 2. S3 client + config
        let s3_client = require_s3_client(ctx)?;
        let config = require_s3_config(ctx)?;

        // 3. Purpose lookup
        let purpose_config = upload_purpose_config(&input.purpose)
            .ok_or_else(|| AppError::BadRequest("Unknown upload purpose".into()).extend())?;

        // 4. Validate file metadata
        validate_upload_input(
            &input.file_name,
            input.file_size,
            &input.content_type,
            &purpose_config,
        )
        .gql()?;

        // 5. Determine target entity ID
        let target_id = input.target_id.unwrap_or_else(|| {
            Uuid::parse_str(&claims.sub).unwrap_or_else(|_| Uuid::new_v4())
        });

        // 6. Generate S3 key
        let bucket = config.s3.bucket_for(purpose_config.bucket_class);

        if bucket.is_empty() {
            return Err(AppError::Internal("Upload bucket not configured for this purpose".into()).extend());
        }

        let key = generate_upload_key(
            "",  // no bucket-level prefix — path_segment provides the directory
            &purpose_config,
            &target_id,
            &input.file_name,
        );

        // 7. Single-part or multipart
        if input.file_size <= SINGLE_PART_MAX {
            // ── Single-part: presigned PUT ─────────────────────────────────
            let presigned = s3_client
                .put_object()
                .bucket(bucket)
                .key(&key)
                .content_type(&input.content_type)
                .presigned(presign_config()?)
                .await
                .map_err(|e| {
                    tracing::error!("S3 presign PUT error: {:?}", e);
                    AppError::Internal("Upload failed. Please try again.".into()).extend()
                })?;

            Ok(UploadSession {
                key,
                url: Some(presigned.uri().to_string()),
                part_urls: vec![],
                upload_id: None,
                part_count: 1,
            })
        } else {
            // ── Multipart: CreateMultipartUpload + presigned UploadPart ────
            let create_resp = s3_client
                .create_multipart_upload()
                .bucket(bucket)
                .key(&key)
                .content_type(&input.content_type)
                .send()
                .await
                .map_err(|e| {
                    tracing::error!("S3 CreateMultipartUpload error: {:?}", e);
                    AppError::Internal("Upload failed. Please try again.".into()).extend()
                })?;

            let upload_id = create_resp
                .upload_id()
                .ok_or_else(|| {
                    AppError::Internal("S3 did not return an upload ID".into()).extend()
                })?
                .to_string();

            let part_count = ((input.file_size + PART_SIZE - 1) / PART_SIZE) as i32;
            let pc = presign_config()?;

            let mut part_urls = Vec::with_capacity(part_count as usize);
            for part_number in 1..=part_count {
                let presigned = s3_client
                    .upload_part()
                    .bucket(bucket)
                    .key(&key)
                    .upload_id(&upload_id)
                    .part_number(part_number)
                    .presigned(pc.clone())
                    .await
                    .map_err(|e| {
                        tracing::error!("S3 presign UploadPart error (part {}): {:?}", part_number, e);
                        AppError::Internal("Upload failed. Please try again.".into()).extend()
                    })?;

                part_urls.push(presigned.uri().to_string());
            }

            Ok(UploadSession {
                key,
                url: None,
                part_urls,
                upload_id: Some(upload_id),
                part_count,
            })
        }
    }

    /// Complete a multipart upload after all parts have been uploaded to S3.
    ///
    /// The client must provide the key, upload ID, and the ETag for each part
    /// (received from S3 after uploading each part).
    async fn complete_multipart_upload(
        &self,
        ctx: &Context<'_>,
        input: CompleteMultipartInput,
    ) -> AppResult<String> {
        // 1. Authenticate
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 2. S3 client + config
        let s3_client = require_s3_client(ctx)?;
        let config = require_s3_config(ctx)?;

        // 3. Determine bucket from key prefix
        let bucket = resolve_bucket_from_key(&config, &input.key)
            .ok_or_else(|| AppError::BadRequest("Invalid upload key".into()).extend())?;

        // 4. Validate inputs
        if input.upload_id.is_empty() {
            return Err(AppError::BadRequest("Upload ID is required".into()).extend());
        }
        if input.parts.is_empty() {
            return Err(AppError::BadRequest("At least one part is required".into()).extend());
        }

        // 5. Build S3 CompletedMultipartUpload
        let mut s3_parts: Vec<CompletedPart> = input
            .parts
            .iter()
            .map(|p| {
                CompletedPart::builder()
                    .part_number(p.part_number)
                    .e_tag(&p.etag)
                    .build()
            })
            .collect();

        // S3 requires parts sorted by part number
        s3_parts.sort_by_key(|p| p.part_number());

        let completed = CompletedMultipartUpload::builder()
            .set_parts(Some(s3_parts))
            .build();

        // 6. Call S3 CompleteMultipartUpload
        s3_client
            .complete_multipart_upload()
            .bucket(bucket)
            .key(&input.key)
            .upload_id(&input.upload_id)
            .multipart_upload(completed)
            .send()
            .await
            .map_err(|e| {
                tracing::error!("S3 CompleteMultipartUpload error: {:?}", e);
                AppError::Internal("Upload failed. Please try again.".into()).extend()
            })?;

        Ok(input.key)
    }

    /// Abort a multipart upload, cleaning up any uploaded parts in S3.
    ///
    /// Called when the client cancels an in-progress multipart upload.
    async fn abort_multipart_upload(
        &self,
        ctx: &Context<'_>,
        key: String,
        upload_id: String,
    ) -> AppResult<bool> {
        // 1. Authenticate
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 2. S3 client + config
        let s3_client = require_s3_client(ctx)?;
        let config = require_s3_config(ctx)?;

        // 3. Determine bucket from key prefix
        let bucket = resolve_bucket_from_key(&config, &key)
            .ok_or_else(|| AppError::BadRequest("Invalid upload key".into()).extend())?;

        if upload_id.is_empty() {
            return Err(AppError::BadRequest("Upload ID is required".into()).extend());
        }

        // 4. Call S3 AbortMultipartUpload
        s3_client
            .abort_multipart_upload()
            .bucket(bucket)
            .key(&key)
            .upload_id(&upload_id)
            .send()
            .await
            .map_err(|e| {
                tracing::error!("S3 AbortMultipartUpload error: {:?}", e);
                AppError::Internal("Upload failed. Please try again.".into()).extend()
            })?;

        Ok(true)
    }

    // ── Patient attachment mutations ──────────────────────────────────────────

    /// Link a completed upload to a patient as an attachment.
    ///
    /// Call this after the file has been uploaded to S3 via `initiateUpload`.
    /// PHI — requires revocation-checked auth and writes an audit log.
    async fn add_patient_attachment(
        &self,
        ctx: &Context<'_>,
        input: AddPatientAttachmentInput,
    ) -> AppResult<PatientAttachment> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let s3_client = require_s3_client(ctx)?;
        let config = require_s3_config(ctx)?;

        // 2. Validate patient exists and is not archived
        let patient_exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1 AND status != 'archived')",
            input.patient_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(false);

        if !patient_exists {
            return Err(AppError::NotFound("Patient not found".into()).extend());
        }

        // 3. Validate category
        if !VALID_CATEGORIES.contains(&input.category.as_str()) {
            return Err(AppError::BadRequest(
                "Invalid category. Accepted: xray, document, photo, other".into(),
            ).extend());
        }

        // 4. Validate key prefix — must start with the attachments path segment
        if !input.key.starts_with("attachments/") {
            return Err(AppError::BadRequest("Invalid upload key".into()).extend());
        }

        // 5. Insert attachment record
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let attachment_id = Uuid::new_v4();

        #[derive(sqlx::FromRow)]
        struct InsertedRow {
            id:           Uuid,
            patient_id:   Uuid,
            s3_key:       String,
            file_name:    String,
            content_type: String,
            file_size:    i64,
            category:     String,
            description:  Option<String>,
            uploaded_by:  Option<Uuid>,
            created_at:   chrono::DateTime<chrono::Utc>,
        }

        let row = sqlx::query_as!(
            InsertedRow,
            r#"INSERT INTO patient_attachments
                 (id, patient_id, s3_key, file_name, content_type, file_size,
                  category, description, uploaded_by)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
               RETURNING id, patient_id, s3_key, file_name, content_type,
                         file_size, category, description, uploaded_by, created_at"#,
            attachment_id,
            input.patient_id,
            input.key,
            input.file_name,
            input.content_type,
            input.file_size,
            input.category,
            input.description,
            user_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // 6. Generate presigned GET URL (patient files bucket)
        let url = presigned_get_url(s3_client, &config.s3.patient_files_bucket, &row.s3_key)
            .await
            .gql()?;

        // 7. Audit log — non-fatal
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "created",
            "patient_attachment",
            Some(&attachment_id.to_string()),
            Some(&row.file_name),
            Some(&format!("Category: {}", row.category)),
            app_ctx,
        )
        .await;

        Ok(PatientAttachment {
            id: row.id,
            patient_id: row.patient_id,
            file_name: row.file_name,
            content_type: row.content_type,
            file_size: row.file_size,
            category: row.category,
            description: row.description,
            uploaded_by: row.uploaded_by,
            uploaded_by_name: Some(claims.name.clone()),
            url,
            created_at: row.created_at,
        })
    }

    /// Soft-delete a patient attachment and remove the file from S3 (best-effort).
    ///
    /// PHI — requires revocation-checked auth and writes an audit log.
    async fn delete_patient_attachment(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
    ) -> AppResult<bool> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let s3_client = require_s3_client(ctx)?;
        let config = require_s3_config(ctx)?;

        // 2. Soft-delete and get the S3 key
        let s3_key: Option<String> = sqlx::query_scalar!(
            r#"UPDATE patient_attachments
               SET deleted_at = NOW()
               WHERE id = $1 AND deleted_at IS NULL
               RETURNING s3_key"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let s3_key = s3_key
            .ok_or_else(|| AppError::NotFound("Attachment not found".into()).extend())?;

        // 3. Best-effort S3 delete (patient files bucket)
        delete_s3_object(s3_client, &config.s3.patient_files_bucket, &s3_key).await;

        // 4. Audit log — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let file_name = sqlx::query_scalar!(
            "SELECT file_name FROM patient_attachments WHERE id = $1",
            id
        ).fetch_optional(pool).await.ok().flatten();
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "deleted",
            "patient_attachment",
            Some(&id.to_string()),
            file_name.as_deref(),
            Some("Soft-deleted"),
            app_ctx,
        )
        .await;

        Ok(true)
    }

    // ── Avatar mutation ──────────────────────────────────────────────────────

    /// Set the avatar for a user.
    ///
    /// Omit `userId` to set your own avatar. Provide `userId` to set another
    /// user's avatar (requires admin role).
    ///
    /// Replaces the previous avatar and deletes the old file (best-effort).
    async fn set_avatar(
        &self,
        ctx: &Context<'_>,
        input: SetAvatarInput,
    ) -> AppResult<crate::domains::auth::User> {
        // 1. Authenticate
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let s3_client = require_s3_client(ctx)?;
        let config = require_s3_config(ctx)?;

        // 2. Determine target user
        let caller_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Internal("Invalid token subject".into()).extend())?;

        let target_id = input.user_id.unwrap_or(caller_id);

        // 3. If setting another user's avatar, require admin
        if target_id != caller_id {
            app_ctx.require_role("admin").gql()?;
        }

        // 4. Validate key prefix — must start with the avatars path segment
        if !input.key.starts_with("avatars/") {
            return Err(AppError::BadRequest("Invalid upload key".into()).extend());
        }

        // 5. Fetch current avatar_key for cleanup
        let old_key: Option<String> = sqlx::query_scalar!(
            "SELECT avatar_key FROM users WHERE id = $1",
            target_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .flatten();

        // 6. Update avatar_key
        let row = sqlx::query_as!(
            crate::domains::auth::UserRow,
            r#"UPDATE users SET avatar_key = $1, updated_at = NOW()
               WHERE id = $2
               RETURNING id, first_name, last_name, email, password_hash,
                         role, is_active, created_at, updated_at, password_changed_at,
                         invite_token_hash, invite_expires_at, invite_accepted_at,
                         invited_by_user_id, must_change_password,
                         avatar_key,
                         reset_token_hash, reset_token_expires_at, is_dpo"#,
            input.key,
            target_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("User not found".into()).extend())?;

        // 7. Delete old avatar from S3 (best-effort, public assets bucket)
        if let Some(old) = old_key {
            if !old.is_empty() {
                delete_s3_object(s3_client, &config.s3.public_assets_bucket, &old).await;
            }
        }

        // 8. Audit log — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "updated",
            "user",
            Some(&target_id.to_string()),
            Some(&format!("{} {}", row.first_name, row.last_name)),
            Some("Avatar changed"),
            app_ctx,
        )
        .await;

        Ok(row.into_user(&config.s3.cdn_domain))
    }
}
