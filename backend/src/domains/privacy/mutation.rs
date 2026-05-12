use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::*;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PrivacyMutation;

#[Object]
impl PrivacyMutation {
    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 1: PRIVACY NOTICE
    // ══════════════════════════════════════════════════════════════════════════

    /// Create a new privacy notice version (admin only). Does not activate it.
    async fn create_privacy_notice(
        &self,
        ctx: &Context<'_>,
        input: CreatePrivacyNoticeInput,
    ) -> AppResult<PrivacyNotice> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let title = input.title.unwrap_or_else(|| "Privacy Notice".into());

        let audience = input.audience.unwrap_or_else(|| "patient".into());
        if !["patient", "staff"].contains(&audience.as_str()) {
            return Err(AppError::BadRequest(
                "Audience must be 'patient' or 'staff'".into()
            ).extend());
        }

        let row = sqlx::query_as!(
            PrivacyNoticeRow,
            r#"INSERT INTO privacy_notices (version, title, body, change_summary, audience, created_by)
               VALUES ($1, $2, $3, $4, $5, $6)
               RETURNING id, version, title, body, change_summary, is_active,
                         published_at, created_by, created_at, updated_at"#,
            input.version,
            title,
            input.body,
            input.change_summary,
            audience,
            user_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "created", "privacy_notice",
            Some(&row.id.to_string()), Some(&row.version), None, app_ctx).await;

        Ok(row.into())
    }

    /// Publish a privacy notice, deactivating the previous active version.
    async fn publish_privacy_notice(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
    ) -> AppResult<PrivacyNotice> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Get the audience of the notice being published
        let notice_audience = sqlx::query_scalar!(
            "SELECT audience FROM privacy_notices WHERE id = $1",
            id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Privacy notice not found".into()).extend())?;

        // Deactivate current active notice of the same audience
        sqlx::query!(
            "UPDATE privacy_notices SET is_active = FALSE WHERE is_active = TRUE AND audience = $1",
            notice_audience
        )
        .execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // Activate the specified notice
        let row = sqlx::query_as!(
            PrivacyNoticeRow,
            r#"UPDATE privacy_notices
               SET is_active = TRUE, published_at = NOW()
               WHERE id = $1
               RETURNING id, version, title, body, change_summary, is_active,
                         published_at, created_by, created_at, updated_at"#,
            id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Privacy notice not found".into()).extend())?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "updated", "privacy_notice",
            Some(&row.id.to_string()), Some(&row.version),
            Some("Published"), app_ctx).await;

        Ok(row.into())
    }

    /// Record a patient's acknowledgement of a privacy notice.
    async fn acknowledge_privacy_notice(
        &self,
        ctx: &Context<'_>,
        input: AcknowledgePrivacyNoticeInput,
    ) -> AppResult<PrivacyNoticeAcknowledgement> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Verify the notice exists and is active
        let notice = sqlx::query!(
            "SELECT version FROM privacy_notices WHERE id = $1 AND is_active = TRUE AND audience = 'patient'",
            input.privacy_notice_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::BadRequest(
            "Privacy notice not found or not active".into()
        ).extend())?;

        let row = sqlx::query_as!(
            PrivacyNoticeAcknowledgementRow,
            r#"INSERT INTO privacy_notice_acknowledgements
               (privacy_notice_id, patient_id, acknowledged_by_user_id, ip_address, user_agent)
               VALUES ($1, $2, $3, $4, $5)
               ON CONFLICT (patient_id, privacy_notice_id) DO NOTHING
               RETURNING id, privacy_notice_id, patient_id, acknowledged_by_user_id,
                         ip_address, user_agent, acknowledged_at"#,
            input.privacy_notice_id,
            input.patient_id,
            user_id,
            input.ip_address,
            input.user_agent,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // If ON CONFLICT DO NOTHING triggered, fetch existing
        let ack = match row {
            Some(r) => r,
            None => {
                sqlx::query_as!(
                    PrivacyNoticeAcknowledgementRow,
                    r#"SELECT id, privacy_notice_id, patient_id, acknowledged_by_user_id,
                              ip_address, user_agent, acknowledged_at
                       FROM privacy_notice_acknowledgements
                       WHERE patient_id = $1 AND privacy_notice_id = $2"#,
                    input.patient_id,
                    input.privacy_notice_id,
                )
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)
                .gql()?
            }
        };

        let _ = audit(pool, user_id, Some(&claims.name),
            "created", "privacy_acknowledgement",
            Some(&input.patient_id.to_string()), None,
            Some(&format!("Notice v{}", notice.version)), app_ctx).await;

        Ok(PrivacyNoticeAcknowledgement {
            id: ack.id,
            privacy_notice_id: ack.privacy_notice_id,
            privacy_notice_version: Some(notice.version),
            patient_id: ack.patient_id,
            acknowledged_by_user_id: ack.acknowledged_by_user_id,
            ip_address: ack.ip_address,
            acknowledged_at: ack.acknowledged_at,
        })
    }

    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 1: PROCESSING PURPOSES
    // ══════════════════════════════════════════════════════════════════════════

    /// Create a new processing purpose (admin only).
    async fn create_processing_purpose(
        &self,
        ctx: &Context<'_>,
        input: CreateProcessingPurposeInput,
    ) -> AppResult<ProcessingPurpose> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let sharing = input.sharing_recipients.unwrap_or_default();

        let row = sqlx::query_as!(
            ProcessingPurposeRow,
            r#"INSERT INTO processing_purposes
               (code, name, description, data_categories, lawful_basis,
                consent_required, withdrawal_allowed, retention_days,
                sharing_recipients, sort_order)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
               RETURNING id, code, name, description, data_categories,
                         lawful_basis AS "lawful_basis: _", consent_required,
                         withdrawal_allowed, retention_days, sharing_recipients,
                         is_active, sort_order, created_at, updated_at"#,
            input.code,
            input.name,
            input.description,
            &input.data_categories,
            input.lawful_basis as LawfulBasis,
            input.consent_required.unwrap_or(false),
            input.withdrawal_allowed.unwrap_or(false),
            input.retention_days,
            &sharing,
            input.sort_order.unwrap_or(0),
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "created", "processing_purpose",
            Some(&row.id.to_string()), Some(&row.name), None, app_ctx).await;

        Ok(row.into())
    }

    /// Update a processing purpose (admin only).
    async fn update_processing_purpose(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateProcessingPurposeInput,
    ) -> AppResult<ProcessingPurpose> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let row = sqlx::query_as!(
            ProcessingPurposeRow,
            r#"UPDATE processing_purposes SET
                 name = COALESCE($1, name),
                 description = COALESCE($2, description),
                 data_categories = COALESCE($3, data_categories),
                 lawful_basis = COALESCE($4, lawful_basis),
                 consent_required = COALESCE($5, consent_required),
                 withdrawal_allowed = COALESCE($6, withdrawal_allowed),
                 retention_days = COALESCE($7, retention_days),
                 sharing_recipients = COALESCE($8, sharing_recipients),
                 is_active = COALESCE($9, is_active),
                 sort_order = COALESCE($10, sort_order)
               WHERE id = $11
               RETURNING id, code, name, description, data_categories,
                         lawful_basis AS "lawful_basis: _", consent_required,
                         withdrawal_allowed, retention_days, sharing_recipients,
                         is_active, sort_order, created_at, updated_at"#,
            input.name,
            input.description,
            input.data_categories.as_deref(),
            input.lawful_basis as Option<LawfulBasis>,
            input.consent_required,
            input.withdrawal_allowed,
            input.retention_days,
            input.sharing_recipients.as_deref(),
            input.is_active,
            input.sort_order,
            id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Processing purpose not found".into()).extend())?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "updated", "processing_purpose",
            Some(&row.id.to_string()), Some(&row.name), None, app_ctx).await;

        Ok(row.into())
    }

    // ══════════════════════════════════════════════════════════════════════════
    // RETENTION ENFORCEMENT
    // ══════════════════════════════════════════════════════════════════════════

    /// Trigger a retention enforcement job (admin/DPO only).
    /// Scans records against retention periods and applies appropriate actions.
    /// Use `dryRun: true` to preview without making changes.
    async fn trigger_retention_job(
        &self,
        ctx: &Context<'_>,
        dry_run: Option<bool>,
    ) -> AppResult<RetentionJobResult> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let dry_run = dry_run.unwrap_or(false);
        let triggered_by = format!("admin:{}", claims.name);

        let report = super::retention::run_retention_job(pool, dry_run, &triggered_by).await;

        Ok(RetentionJobResult {
            job_id: report.job_id,
            started_at: report.started_at,
            completed_at: report.completed_at,
            dry_run: report.dry_run,
            records_scanned: report.records_scanned,
            records_anonymized: report.records_anonymized,
            records_archived: report.records_archived,
            records_restricted: report.records_restricted,
            records_skipped: report.records_skipped,
            errors: report.errors,
            error_details: if report.error_details.is_empty() { None } else { Some(report.error_details.join("\n")) },
        })
    }
}
