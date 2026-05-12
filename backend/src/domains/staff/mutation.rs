use std::sync::Arc;

use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{StaffMember, StaffRow, UpdateStaffInput};
use crate::config::Config;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct StaffMutation;

#[Object]
impl StaffMutation {
    /// Update clinic-specific profile fields for a staff member.
    async fn update_staff(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateStaffInput,
    ) -> AppResult<StaffMember> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();
        let config = ctx.data_unchecked::<Arc<Config>>();

        // Upsert the staff_profiles row
        sqlx::query!(
            r#"INSERT INTO staff_profiles (user_id, specialization, phone, bio, years_experience, branch_id)
               VALUES ($1, $2, $3, $4, $5, $6)
               ON CONFLICT (user_id) DO UPDATE SET
                 specialization   = $2,
                 phone            = $3,
                 bio              = $4,
                 years_experience = $5,
                 branch_id        = $6,
                 updated_at       = NOW()"#,
            id,
            input.specialization,
            input.phone,
            input.bio,
            input.years_experience,
            input.branch_id,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Optionally toggle is_active on the user row
        if let Some(active) = input.is_active {
            sqlx::query!(
                "UPDATE users SET is_active = $1, updated_at = NOW() WHERE id = $2",
                active,
                id
            )
            .execute(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        let row = sqlx::query_as_unchecked!(
            StaffRow,
            r#"SELECT u.id, u.first_name, u.last_name, u.email, u.role,
                      s.specialization, s.phone, s.bio, s.years_experience,
                      s.branch_id, b.name AS branch_name,
                      u.is_active, u.avatar_key,
                      (u.invite_token_hash IS NOT NULL AND u.invite_accepted_at IS NULL) AS has_pending_invite,
                      u.created_at, u.updated_at
               FROM users u
               LEFT JOIN staff_profiles s ON s.user_id = u.id
               LEFT JOIN branches b ON b.id = s.branch_id
               WHERE u.id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Staff member {} not found", id)).extend())?;

        let staff = row.into_member(&config.s3.cdn_domain);

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let staff_name = format!("{} {}", staff.first_name, staff.last_name);
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "user",
            Some(&staff.id.to_string()),
            Some(&staff_name),
            None, app_ctx).await;

        Ok(staff)
    }
}
