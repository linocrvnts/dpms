use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::*;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PrivacyDsaMutation;

#[Object]
impl PrivacyDsaMutation {
    // ══════════════════════════════════════════════════════════════════════════
    // DATA SHARING AGREEMENTS (§20(d))
    // ══════════════════════════════════════════════════════════════════════════

    /// Create a new data sharing agreement (admin/DPO only).
    async fn create_data_sharing_agreement(
        &self,
        ctx: &Context<'_>,
        input: CreateDataSharingAgreementInput,
    ) -> AppResult<DataSharingAgreement> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let party_type = input.party_type.unwrap_or_else(|| "processor".into());
        let purpose_ids = input.purpose_ids.unwrap_or_default();
        let status = input.status.unwrap_or(DsaStatus::Draft);

        let row = sqlx::query_as!(
            DataSharingAgreementRow,
            r#"INSERT INTO data_sharing_agreements
               (party_name, party_type, purpose_ids, data_categories, lawful_basis,
                status, signed_date, effective_date, expiry_date,
                document_reference, notes, created_by)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
               RETURNING id, party_name, party_type, purpose_ids, data_categories,
                         lawful_basis AS "lawful_basis: _", status AS "status: _",
                         signed_date, effective_date, expiry_date,
                         document_reference, notes, created_by, created_at, updated_at"#,
            input.party_name,
            party_type,
            &purpose_ids,
            &input.data_categories,
            input.lawful_basis as LawfulBasis,
            status as DsaStatus,
            input.signed_date,
            input.effective_date,
            input.expiry_date,
            input.document_reference,
            input.notes,
            user_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "created", "data_sharing_agreement",
            Some(&row.id.to_string()), Some(&row.party_name), None, app_ctx).await;

        Ok(row.into())
    }

    /// Update a data sharing agreement (admin/DPO only).
    async fn update_data_sharing_agreement(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateDataSharingAgreementInput,
    ) -> AppResult<DataSharingAgreement> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let row = sqlx::query_as!(
            DataSharingAgreementRow,
            r#"UPDATE data_sharing_agreements SET
                 party_name = COALESCE($1, party_name),
                 party_type = COALESCE($2, party_type),
                 purpose_ids = COALESCE($3, purpose_ids),
                 data_categories = COALESCE($4, data_categories),
                 lawful_basis = COALESCE($5, lawful_basis),
                 status = COALESCE($6, status),
                 signed_date = COALESCE($7, signed_date),
                 effective_date = COALESCE($8, effective_date),
                 expiry_date = COALESCE($9, expiry_date),
                 document_reference = COALESCE($10, document_reference),
                 notes = COALESCE($11, notes)
               WHERE id = $12
               RETURNING id, party_name, party_type, purpose_ids, data_categories,
                         lawful_basis AS "lawful_basis: _", status AS "status: _",
                         signed_date, effective_date, expiry_date,
                         document_reference, notes, created_by, created_at, updated_at"#,
            input.party_name,
            input.party_type,
            input.purpose_ids.as_deref(),
            input.data_categories.as_deref(),
            input.lawful_basis as Option<LawfulBasis>,
            input.status as Option<DsaStatus>,
            input.signed_date,
            input.effective_date,
            input.expiry_date,
            input.document_reference,
            input.notes,
            id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Data sharing agreement not found".into()).extend())?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "updated", "data_sharing_agreement",
            Some(&row.id.to_string()), Some(&row.party_name), None, app_ctx).await;

        Ok(row.into())
    }

    /// Delete a data sharing agreement (admin/DPO only).
    async fn delete_data_sharing_agreement(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let name = sqlx::query_scalar!(
            "SELECT party_name FROM data_sharing_agreements WHERE id = $1",
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let result = sqlx::query!("DELETE FROM data_sharing_agreements WHERE id = $1", id)
            .execute(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

        if result.rows_affected() > 0 {
            let _ = audit(pool, user_id, Some(&claims.name),
                "deleted", "data_sharing_agreement",
                Some(&id.to_string()), name.as_deref(), None, app_ctx).await;
        }

        Ok(result.rows_affected() > 0)
    }

    // ══════════════════════════════════════════════════════════════════════════
    // STAFF PRIVACY NOTICE ACKNOWLEDGEMENT
    // ══════════════════════════════════════════════════════════════════════════

    /// Acknowledge the active staff privacy notice (any authenticated user).
    async fn acknowledge_staff_privacy_notice(
        &self,
        ctx: &Context<'_>,
        input: AcknowledgeStaffPrivacyNoticeInput,
    ) -> AppResult<StaffPrivacyAcknowledgement> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid user ID".into()).extend())?;

        // Verify the notice exists, is active, and is for staff
        let notice = sqlx::query!(
            "SELECT version FROM privacy_notices WHERE id = $1 AND is_active = TRUE AND audience = 'staff'",
            input.privacy_notice_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::BadRequest(
            "Staff privacy notice not found or not active".into()
        ).extend())?;

        let row = sqlx::query_as!(
            StaffPrivacyAcknowledgementRow,
            r#"INSERT INTO staff_privacy_acknowledgements
               (privacy_notice_id, user_id, ip_address, user_agent)
               VALUES ($1, $2, $3, $4)
               ON CONFLICT (user_id, privacy_notice_id) DO NOTHING
               RETURNING id, privacy_notice_id, user_id, ip_address, user_agent, acknowledged_at"#,
            input.privacy_notice_id,
            user_id,
            input.ip_address,
            input.user_agent,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let ack = match row {
            Some(r) => r,
            None => {
                // Already acknowledged — fetch existing
                sqlx::query_as!(
                    StaffPrivacyAcknowledgementRow,
                    r#"SELECT id, privacy_notice_id, user_id, ip_address, user_agent, acknowledged_at
                       FROM staff_privacy_acknowledgements
                       WHERE user_id = $1 AND privacy_notice_id = $2"#,
                    user_id,
                    input.privacy_notice_id,
                )
                .fetch_one(pool)
                .await
                .map_err(AppError::Database)
                .gql()?
            }
        };

        let _ = audit(pool, Some(user_id), Some(&claims.name),
            "created", "staff_privacy_acknowledgement",
            Some(&user_id.to_string()), None,
            Some(&format!("Staff notice v{}", notice.version)), app_ctx).await;

        Ok(StaffPrivacyAcknowledgement {
            id: ack.id,
            privacy_notice_id: ack.privacy_notice_id,
            privacy_notice_version: Some(notice.version),
            user_id: ack.user_id,
            ip_address: ack.ip_address,
            acknowledged_at: ack.acknowledged_at,
        })
    }
}
