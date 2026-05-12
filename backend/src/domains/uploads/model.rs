use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::AppError;

// ── Upload purpose registry ───────────────────────────────────────────────────

/// Per-purpose validation rules for file uploads.
pub struct UploadPurposeConfig {
    /// Maximum file size in bytes.
    pub max_size_bytes: i64,
    /// Allowed MIME content types.
    pub allowed_types: &'static [&'static str],
    /// Path segment used in the S3 key (e.g. "patient-avatars", "avatars").
    pub path_segment: &'static str,
    /// Sub-path within the target_id directory (e.g. "original" for avatar uploads).
    /// Empty string means no sub-path.
    pub sub_path: &'static str,
    /// Which bucket class this purpose targets.
    pub bucket_class: BucketClass,
}

/// Determines which S3 bucket an upload targets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BucketClass {
    /// Public assets — served via CDN, no presigning for reads.
    PublicAssets,
    /// Patient files — PHI, presigned URLs only.
    PatientFiles,
}

/// Look up validation rules for an upload purpose.
/// Returns `None` for unknown purposes.
pub fn upload_purpose_config(purpose: &str) -> Option<UploadPurposeConfig> {
    match purpose {
        "attachment" => Some(UploadPurposeConfig {
            max_size_bytes: 20 * 1024 * 1024, // 20 MB
            allowed_types: &["image/jpeg", "image/png", "image/webp", "application/pdf"],
            path_segment: "attachments",
            sub_path: "",
            bucket_class: BucketClass::PatientFiles,
        }),
        "avatar" => Some(UploadPurposeConfig {
            max_size_bytes: 10 * 1024 * 1024, // 10 MB
            allowed_types: &["image/jpeg", "image/png", "image/webp"],
            path_segment: "avatars",
            sub_path: "original",
            bucket_class: BucketClass::PublicAssets,
        }),
        "patient-avatar" => Some(UploadPurposeConfig {
            max_size_bytes: 10 * 1024 * 1024, // 10 MB
            allowed_types: &["image/jpeg", "image/png", "image/webp"],
            path_segment: "patient-avatars",
            sub_path: "original",
            bucket_class: BucketClass::PatientFiles,
        }),
        _ => None,
    }
}

// ── Validation helpers ────────────────────────────────────────────────────────

/// Validate file metadata against a purpose's rules.
/// Returns `Ok(())` or an `AppError::BadRequest` with a user-friendly message.
pub fn validate_upload_input(
    file_name: &str,
    file_size: i64,
    content_type: &str,
    purpose_config: &UploadPurposeConfig,
) -> Result<(), AppError> {
    // File name
    if file_name.is_empty() {
        return Err(AppError::BadRequest("File name is required".into()));
    }
    if file_name.len() > 255 {
        return Err(AppError::BadRequest("File name must be 255 characters or fewer".into()));
    }

    // File size
    if file_size <= 0 {
        return Err(AppError::BadRequest("File size must be greater than 0".into()));
    }
    let max_mb = purpose_config.max_size_bytes / (1024 * 1024);
    if file_size > purpose_config.max_size_bytes {
        return Err(AppError::BadRequest(
            format!("File exceeds maximum size of {} MB", max_mb),
        ));
    }

    // Content type
    if !purpose_config.allowed_types.contains(&content_type) {
        let types = purpose_config.allowed_types.join(", ");
        return Err(AppError::BadRequest(
            format!("File type not allowed. Accepted: {}", types),
        ));
    }

    Ok(())
}

// ── Key generation ────────────────────────────────────────────────────────────

/// Generate an S3 object key for an upload.
///
/// Format: `{prefix}{path_segment}/{target_id}/{sub_path}/{uuid}.{ext}`
/// When sub_path is empty: `{prefix}{path_segment}/{target_id}/{uuid}.{ext}`
///
/// Examples:
///   - Attachment: `attachments/550e8400-.../a1b2c3d4.jpg`
///   - Staff avatar: `avatars/550e8400-.../original/a1b2c3d4.jpg`
///   - Patient avatar: `patient-avatars/550e8400-.../original/a1b2c3d4.jpg`
pub fn generate_upload_key(
    prefix: &str,
    purpose_config: &UploadPurposeConfig,
    target_id: &Uuid,
    file_name: &str,
) -> String {
    let ext = file_name
        .rsplit('.')
        .next()
        .filter(|e| !e.is_empty() && e.len() <= 10)
        .map(|e| e.to_lowercase())
        .unwrap_or_else(|| "bin".into());

    let unique = Uuid::new_v4();

    if purpose_config.sub_path.is_empty() {
        format!(
            "{}{}/{}/{}.{}",
            prefix,
            purpose_config.path_segment,
            target_id,
            unique,
            ext,
        )
    } else {
        format!(
            "{}{}/{}/{}/{}.{}",
            prefix,
            purpose_config.path_segment,
            target_id,
            purpose_config.sub_path,
            unique,
            ext,
        )
    }
}

// ── CDN URL helper ────────────────────────────────────────────────────────────

/// Construct a public CDN URL for a stored file.
/// Used for non-sensitive files (e.g. avatars).
pub fn cdn_url(cdn_domain: &str, key: &str) -> String {
    format!("{}/{}", cdn_domain.trim_end_matches('/'), key)
}

// ── Thumbnail key derivation ──────────────────────────────────────────────────

/// Derive the thumbnail S3 key from an original key.
///
/// Replaces `/original/` with `/thumbnails/` and appends `_128` before the extension.
///
/// Example:
///   `avatars/{id}/original/abc.jpg` → `avatars/{id}/thumbnails/abc_128.jpg`
///   `patient-avatars/{id}/original/abc.png` → `patient-avatars/{id}/thumbnails/abc_128.png`
///
/// Returns `None` if the key doesn't contain `/original/`.
pub fn thumbnail_key(original_key: &str, size: u32) -> Option<String> {
    if !original_key.contains("/original/") {
        return None;
    }
    let thumb_path = original_key.replace("/original/", "/thumbnails/");
    match thumb_path.rfind('.') {
        Some(dot) => Some(format!("{}_{}{}", &thumb_path[..dot], size, &thumb_path[dot..])),
        None => Some(format!("{}_{}", thumb_path, size)),
    }
}

// ── S3 read/delete helpers ────────────────────────────────────────────────────

/// Valid attachment categories.
pub const VALID_CATEGORIES: &[&str] = &["xray", "document", "photo", "other"];

/// Presigned GET URL expiry: 1 hour.
const GET_EXPIRY_SECS: u64 = 3600;

/// Generate a presigned GET URL for downloading a protected file from S3.
pub async fn presigned_get_url(
    s3_client: &aws_sdk_s3::Client,
    bucket: &str,
    key: &str,
) -> Result<String, AppError> {
    let config = aws_sdk_s3::presigning::PresigningConfig::builder()
        .expires_in(std::time::Duration::from_secs(GET_EXPIRY_SECS))
        .build()
        .map_err(|e| AppError::Internal(format!("Presign config error: {}", e)))?;

    let presigned = s3_client
        .get_object()
        .bucket(bucket)
        .key(key)
        .presigned(config)
        .await
        .map_err(|e| {
            tracing::error!("S3 presign GET error: {:?}", e);
            AppError::Internal("Failed to generate download URL".into())
        })?;

    Ok(presigned.uri().to_string())
}

/// Delete an S3 object. Best-effort — logs errors but never propagates them.
pub async fn delete_s3_object(
    s3_client: &aws_sdk_s3::Client,
    bucket: &str,
    key: &str,
) {
    if let Err(e) = s3_client
        .delete_object()
        .bucket(bucket)
        .key(key)
        .send()
        .await
    {
        tracing::warn!("Best-effort S3 delete failed for key {}: {:?}", key, e);
    }
}

// ── GraphQL types (generic upload) ────────────────────────────────────────────

/// Response from `initiateUpload` — contains presigned URL(s) for the client
/// to upload directly to S3.
#[derive(SimpleObject, Debug)]
pub struct UploadSession {
    /// S3 object key (opaque to the client — passed back on completion).
    pub key: String,
    /// Presigned PUT URL for single-part uploads (≤ 5 MB). Null for multipart.
    pub url: Option<String>,
    /// Presigned URLs per part for multipart uploads (> 5 MB). Empty for single-part.
    pub part_urls: Vec<String>,
    /// S3 multipart upload ID. Null for single-part.
    pub upload_id: Option<String>,
    /// Number of parts (1 for single-part).
    pub part_count: i32,
}

/// Input for initiating a file upload.
#[derive(InputObject)]
pub struct InitiateUploadInput {
    /// Upload purpose: "attachment", "avatar" (staff), or "patient-avatar".
    pub purpose: String,
    /// Original file name.
    pub file_name: String,
    /// File size in bytes.
    pub file_size: i64,
    /// MIME content type (e.g. "image/jpeg", "application/pdf").
    pub content_type: String,
    /// Target entity ID: patient_id for attachments, user_id for avatars.
    /// Defaults to the authenticated user's ID if omitted.
    pub target_id: Option<Uuid>,
}

/// Input for completing a multipart upload.
#[derive(InputObject)]
pub struct CompleteMultipartInput {
    /// S3 object key returned by `initiateUpload`.
    pub key: String,
    /// S3 multipart upload ID returned by `initiateUpload`.
    pub upload_id: String,
    /// Completed parts with their ETags.
    pub parts: Vec<CompletedPartInput>,
}

/// A single completed part of a multipart upload.
#[derive(InputObject)]
pub struct CompletedPartInput {
    /// Part number (1-indexed).
    pub part_number: i32,
    /// ETag returned by S3 after uploading the part.
    pub etag: String,
}

// ── GraphQL types (patient attachments) ───────────────────────────────────────

/// Database row for the `patient_attachments` table.
#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct PatientAttachmentRow {
    pub id:            Uuid,
    pub patient_id:    Uuid,
    pub s3_key:        String,
    pub file_name:     String,
    pub content_type:  String,
    pub file_size:     i64,
    pub category:      String,
    pub description:   Option<String>,
    pub uploaded_by:   Option<Uuid>,
    // Joined from users table
    pub uploader_name: Option<String>,
    pub created_at:    DateTime<Utc>,
}

/// GraphQL output type for a patient attachment.
#[derive(SimpleObject, Debug)]
pub struct PatientAttachment {
    pub id:               Uuid,
    pub patient_id:       Uuid,
    pub file_name:        String,
    pub content_type:     String,
    pub file_size:        i64,
    pub category:         String,
    pub description:      Option<String>,
    pub uploaded_by:      Option<Uuid>,
    pub uploaded_by_name: Option<String>,
    /// Presigned GET URL for downloading the file (protected, 1-hour expiry).
    pub url:              String,
    pub created_at:       DateTime<Utc>,
}

/// Input for adding a patient attachment after a successful upload.
#[derive(InputObject)]
pub struct AddPatientAttachmentInput {
    pub patient_id:   Uuid,
    /// S3 object key returned by `initiateUpload` / `completeMultipartUpload`.
    pub key:          String,
    pub file_name:    String,
    pub content_type: String,
    pub file_size:    i64,
    /// Category: "xray", "document", "photo", or "other".
    pub category:     String,
    pub description:  Option<String>,
}

/// Filter for querying patient attachments.
#[derive(InputObject)]
pub struct PatientAttachmentFilter {
    /// Required — which patient's attachments to list.
    pub patient_id: Uuid,
    /// Optional category filter (exact match).
    pub category:   Option<String>,
    /// Optional search string (matches file_name, case-insensitive).
    pub search:     Option<String>,
}

// ── GraphQL types (avatar) ────────────────────────────────────────────────────

/// Input for setting a user's avatar.
#[derive(InputObject)]
pub struct SetAvatarInput {
    /// S3 object key from a completed upload.
    pub key: String,
    /// Target user ID. Omit to set own avatar.
    pub user_id: Option<Uuid>,
}
