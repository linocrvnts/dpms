use std::sync::Arc;

use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{StaffMember, StaffRow};
use crate::config::Config;
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct StaffQuery;

#[Object]
impl StaffQuery {
    async fn staff_member(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<StaffMember> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let config = ctx.data_unchecked::<Arc<Config>>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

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
               WHERE u.id = $1 AND u.role IN ('owner', 'admin', 'dentist', 'staff')"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Staff member {} not found", id)).extend())?;

        Ok(row.into_member(&config.s3.cdn_domain))
    }

    /// List all staff. Pass active_only: false to include inactive members.
    /// Pass search to filter by name (case-insensitive substring match).
    async fn staff(&self, ctx: &Context<'_>, active_only: Option<bool>, search: Option<String>) -> AppResult<Vec<StaffMember>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let config = ctx.data_unchecked::<Arc<Config>>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let active_only = active_only.unwrap_or(true);
        let search_pattern = search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        let rows = sqlx::query_as_unchecked!(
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
               WHERE u.role IN ('owner', 'admin', 'dentist', 'staff')
                 AND ($1 = false OR u.is_active = true)
                 AND ($2::text IS NULL OR LOWER(u.first_name || ' ' || u.last_name) LIKE $2)
               ORDER BY u.last_name, u.first_name"#,
            active_only,
            search_pattern as Option<String>,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let cdn = &config.s3.cdn_domain;
        Ok(rows.into_iter().map(|r| r.into_member(cdn)).collect())
    }
}
