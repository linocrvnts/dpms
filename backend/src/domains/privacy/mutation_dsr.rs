use async_graphql::{Context, Object};
use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::*;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PrivacyDsrMutation;

#[Object]
impl PrivacyDsrMutation {
    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 4: DATA SUBJECT RIGHTS REQUESTS
    // ══════════════════════════════════════════════════════════════════════════

    /// Submit a data subject rights request.
    async fn create_data_subject_request(
        &self,
        ctx: &Context<'_>,
        input: CreateDataSubjectRequestInput,
    ) -> AppResult<DataSubjectRequest> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Default SLA: 10 working days for correction, 30 days for others
        let sla_days = match input.request_type {
            DsrRequestType::Correction => 10,
            _ => 30,
        };
        let due_date = (Utc::now() + Duration::days(sla_days)).date_naive();

        let row = sqlx::query_as!(
            DataSubjectRequestRow,
            r#"INSERT INTO data_subject_requests
               (request_type, patient_id, requester_name, requester_email,
                requester_phone, requester_relationship, description, due_date)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
               RETURNING id, request_type AS "request_type: _", patient_id,
                         requester_name, requester_email, requester_phone,
                         requester_relationship, status AS "status: _",
                         assigned_to, due_date, decision_reason, decision_by,
                         decision_at, fulfilled_at, fulfilled_by, description,
                         export_key, created_at, updated_at"#,
            input.request_type as DsrRequestType,
            input.patient_id,
            input.requester_name,
            input.requester_email,
            input.requester_phone,
            input.requester_relationship,
            input.description,
            due_date,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Audit
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            input.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();

        let _ = audit(pool, user_id, Some(&claims.name),
            "dsr_submitted", "data_subject_request",
            Some(&row.id.to_string()),
            patient_name.as_deref(),
            Some(&format!("Type: {:?}", row.request_type)), app_ctx).await;

        Ok(DataSubjectRequest {
            id: row.id,
            request_type: row.request_type,
            patient_id: row.patient_id,
            patient_name,
            requester_name: row.requester_name,
            requester_email: row.requester_email,
            requester_phone: row.requester_phone,
            requester_relationship: row.requester_relationship,
            status: row.status,
            assigned_to: row.assigned_to,
            assigned_to_name: None,
            due_date: row.due_date,
            decision_reason: row.decision_reason,
            decision_at: row.decision_at,
            fulfilled_at: row.fulfilled_at,
            description: row.description,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    /// Update a data subject request (DPO/admin only).
    async fn update_data_subject_request(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateDataSubjectRequestInput,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Get current status for timeline
        let current = sqlx::query!(
            r#"SELECT status AS "status: DsrRequestStatus" FROM data_subject_requests WHERE id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Request not found".into()).extend())?;

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Handle status transitions
        let new_status = input.status;
        let now = Utc::now();

        if let Some(status) = new_status {
            let decision_at = match status {
                DsrRequestStatus::Approved | DsrRequestStatus::Rejected => Some(now),
                _ => None,
            };
            let fulfilled_at = match status {
                DsrRequestStatus::Fulfilled => Some(now),
                _ => None,
            };

            sqlx::query!(
                r#"UPDATE data_subject_requests SET
                     status = $1,
                     decision_at = COALESCE($2, decision_at),
                     decision_by = CASE WHEN $2 IS NOT NULL THEN $4 ELSE decision_by END,
                     fulfilled_at = COALESCE($3, fulfilled_at),
                     fulfilled_by = CASE WHEN $3 IS NOT NULL THEN $4 ELSE fulfilled_by END
                   WHERE id = $5"#,
                status as DsrRequestStatus,
                decision_at,
                fulfilled_at,
                user_id,
                id,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            // Add timeline note for status change
            sqlx::query!(
                r#"INSERT INTO data_subject_request_notes
                   (request_id, user_id, user_name, note, old_status, new_status)
                   VALUES ($1, $2, $3, $4, $5, $6)"#,
                id,
                user_id,
                claims.name,
                format!("Status changed from {:?} to {:?}", current.status, status),
                current.status as DsrRequestStatus,
                status as DsrRequestStatus,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        if let Some(assigned) = input.assigned_to {
            sqlx::query!(
                "UPDATE data_subject_requests SET assigned_to = $1 WHERE id = $2",
                assigned, id
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        if let Some(due) = input.due_date {
            sqlx::query!(
                "UPDATE data_subject_requests SET due_date = $1 WHERE id = $2",
                due, id
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        if let Some(reason) = &input.decision_reason {
            sqlx::query!(
                "UPDATE data_subject_requests SET decision_reason = $1 WHERE id = $2",
                reason, id
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "updated", "data_subject_request",
            Some(&id.to_string()), None, None, app_ctx).await;

        Ok(true)
    }

    /// Add a note to a data subject request (DPO/admin only).
    async fn add_data_subject_request_note(
        &self,
        ctx: &Context<'_>,
        input: AddDsrNoteInput,
    ) -> AppResult<DsrNote> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Verify request exists
        let exists = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM data_subject_requests WHERE id = $1)",
            input.request_id
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?
        .unwrap_or(false);

        if !exists {
            return Err(AppError::NotFound("Request not found".into()).extend());
        }

        let row = sqlx::query_as!(
            DsrNoteRow,
            r#"INSERT INTO data_subject_request_notes (request_id, user_id, user_name, note)
               VALUES ($1, $2, $3, $4)
               RETURNING id, request_id, user_id, user_name, note,
                         old_status AS "old_status: _", new_status AS "new_status: _",
                         created_at"#,
            input.request_id,
            user_id,
            claims.name,
            input.note,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.into())
    }

    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 5: DATA EXPORT
    // ══════════════════════════════════════════════════════════════════════════

    /// Request a data export for a patient (admin/DPO only).
    /// Creates the export record. Call `generateDataExport` to trigger generation.
    async fn request_data_export(
        &self,
        ctx: &Context<'_>,
        input: RequestDataExportInput,
    ) -> AppResult<DataExport> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid token".into()).extend())?;

        let format = input.format.unwrap_or_else(|| "json".into());
        let sections = input.sections.unwrap_or_else(|| vec![
            "profile".into(), "medical_history".into(), "dental_history".into(),
            "dental_chart".into(), "appointments".into(),
            "treatment_records".into(), "billing".into(), "consent_records".into(),
        ]);

        let row = sqlx::query_as!(
            DataExportRow,
            r#"INSERT INTO data_exports (patient_id, requested_by, request_id, format, included_sections, status)
               VALUES ($1, $2, $3, $4, $5, 'pending')
               RETURNING id, patient_id, requested_by, request_id, format, s3_key, status,
                         included_sections, file_size_bytes, checksum_sha256,
                         generated_by, expires_at, completed_at, created_at"#,
            input.patient_id,
            user_id,
            input.request_id,
            format,
            &sections,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Audit
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            input.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();

        let _ = audit(pool, Some(user_id), Some(&claims.name),
            "created", "data_export",
            Some(&row.id.to_string()),
            patient_name.as_deref(),
            Some(&format!("Format: {}, Sections: {}", row.format, sections.join(", "))), app_ctx).await;

        Ok(DataExport {
            id: row.id,
            patient_id: row.patient_id,
            patient_name,
            request_id: row.request_id,
            format: row.format,
            status: row.status,
            included_sections: row.included_sections,
            file_size_bytes: row.file_size_bytes,
            checksum_sha256: row.checksum_sha256,
            generated_by: row.generated_by,
            download_url: None,
            expires_at: row.expires_at,
            completed_at: row.completed_at,
            created_at: row.created_at,
        })
    }

    /// Generate (execute) a pending data export.
    /// Collects all patient data, serializes to JSON, uploads to encrypted S3,
    /// and marks the export (and linked DSR) as fulfilled.
    /// Admin/DPO only.
    async fn generate_data_export(
        &self,
        ctx: &Context<'_>,
        input: GenerateDataExportInput,
    ) -> AppResult<DataExport> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let s3_client = ctx.data_opt::<aws_sdk_s3::Client>()
            .ok_or_else(|| AppError::Internal("S3 not configured".into()).extend())?;
        let config = ctx.data_unchecked::<std::sync::Arc<crate::config::Config>>();
        let bucket = &config.s3.patient_files_bucket;

        if bucket.is_empty() {
            return Err(AppError::Internal("Patient files bucket not configured".into()).extend());
        }

        // Execute the export generation
        let _s3_key = crate::domains::privacy::export::generate_export(
            pool, s3_client, bucket, input.export_id, user_id, &claims.name, app_ctx,
        )
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Re-fetch the updated export record
        let row = sqlx::query_as!(
            DataExportRow,
            r#"SELECT id, patient_id, requested_by, request_id, format, s3_key, status,
                      included_sections, file_size_bytes, checksum_sha256,
                      generated_by, expires_at, completed_at, created_at
               FROM data_exports WHERE id = $1"#,
            input.export_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            row.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();

        Ok(DataExport {
            id: row.id,
            patient_id: row.patient_id,
            patient_name,
            request_id: row.request_id,
            format: row.format,
            status: row.status,
            included_sections: row.included_sections,
            file_size_bytes: row.file_size_bytes,
            checksum_sha256: row.checksum_sha256,
            generated_by: row.generated_by,
            download_url: None,
            expires_at: row.expires_at,
            completed_at: row.completed_at,
            created_at: row.created_at,
        })
    }

    /// Get a short-lived presigned download URL for a completed data export.
    /// Admin/DPO only. Every download is audit-logged.
    async fn download_data_export(
        &self,
        ctx: &Context<'_>,
        export_id: Uuid,
    ) -> AppResult<DataExport> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let row = sqlx::query_as!(
            DataExportRow,
            r#"SELECT id, patient_id, requested_by, request_id, format, s3_key, status,
                      included_sections, file_size_bytes, checksum_sha256,
                      generated_by, expires_at, completed_at, created_at
               FROM data_exports WHERE id = $1"#,
            export_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Data export not found".into()).extend())?;

        if row.status != "completed" {
            return Err(AppError::BadRequest(
                "Export is not yet completed. Generate it first.".into()
            ).extend());
        }

        // Check expiry
        if let Some(expires) = row.expires_at {
            if chrono::Utc::now() > expires {
                return Err(AppError::BadRequest(
                    "This export has expired. Request a new export.".into()
                ).extend());
            }
        }

        let s3_key = row.s3_key.as_deref()
            .ok_or_else(|| AppError::Internal("Export has no S3 key".into()).extend())?;

        let s3_client = ctx.data_opt::<aws_sdk_s3::Client>()
            .ok_or_else(|| AppError::Internal("S3 not configured".into()).extend())?;
        let config = ctx.data_unchecked::<std::sync::Arc<crate::config::Config>>();
        let bucket = &config.s3.patient_files_bucket;

        // Generate presigned URL (1-hour expiry)
        let download_url = crate::domains::uploads::model::presigned_get_url(
            s3_client, bucket, s3_key,
        )
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Audit the download
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            row.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();

        let _ = audit(pool, user_id, Some(&claims.name),
            "accessed", "data_export",
            Some(&export_id.to_string()),
            patient_name.as_deref(),
            Some("Download URL generated"), app_ctx).await;

        Ok(DataExport {
            id: row.id,
            patient_id: row.patient_id,
            patient_name,
            request_id: row.request_id,
            format: row.format,
            status: row.status,
            included_sections: row.included_sections,
            file_size_bytes: row.file_size_bytes,
            checksum_sha256: row.checksum_sha256,
            generated_by: row.generated_by,
            download_url: Some(download_url),
            expires_at: row.expires_at,
            completed_at: row.completed_at,
            created_at: row.created_at,
        })
    }

    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 6: DPO ROLE
    // ══════════════════════════════════════════════════════════════════════════

    /// Set or remove DPO designation for a user (owner only).
    async fn set_user_dpo(
        &self,
        ctx: &Context<'_>,
        user_id: Uuid,
        is_dpo: bool,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_owner().gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let actor_id = Uuid::parse_str(&claims.sub).ok();

        let result = sqlx::query!(
            "UPDATE users SET is_dpo = $1 WHERE id = $2 AND role IN ('admin', 'owner')",
            is_dpo, user_id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if result.rows_affected() == 0 {
            return Err(AppError::BadRequest(
                "User not found or not an admin/owner. DPO can only be assigned to admin or owner users.".into()
            ).extend());
        }

        let _ = audit(pool, actor_id, Some(&claims.name),
            "updated", "user_dpo",
            Some(&user_id.to_string()), None,
            Some(&format!("DPO designation: {}", is_dpo)), app_ctx).await;

        Ok(true)
    }
}
