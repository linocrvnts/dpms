use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct NotificationMutation;

#[Object]
impl NotificationMutation {
    /// Mark a single notification as read (dismiss it).
    async fn dismiss_notification(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        // Only allow dismissing own notifications or broadcast ones
        sqlx::query!(
            "UPDATE notifications SET is_read = true
             WHERE id = $1 AND (user_id = $2 OR user_id IS NULL)",
            id,
            user_id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(true)
    }

    /// Mark all unread notifications as read for the current user.
    async fn dismiss_all_notifications(&self, ctx: &Context<'_>) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        sqlx::query!(
            "UPDATE notifications SET is_read = true
             WHERE is_read = false AND (user_id = $1 OR user_id IS NULL)",
            user_id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(true)
    }
}
