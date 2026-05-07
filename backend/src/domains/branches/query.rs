use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Branch, BranchRow};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct BranchQuery;

#[Object]
impl BranchQuery {
    async fn branch(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<Branch> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            BranchRow,
            "SELECT id, name, address, phone, email, is_active, created_at, updated_at
             FROM branches WHERE id = $1",
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Branch {} not found", id)).extend())?;

        Ok(row.into())
    }

    /// List all branches. Pass active_only: false to include inactive ones.
    async fn branches(&self, ctx: &Context<'_>, active_only: Option<bool>) -> AppResult<Vec<Branch>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let active_only = active_only.unwrap_or(true);

        let rows = sqlx::query_as!(
            BranchRow,
            "SELECT id, name, address, phone, email, is_active, created_at, updated_at
             FROM branches
             WHERE ($1 = false OR is_active = true)
             ORDER BY name",
            active_only
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
