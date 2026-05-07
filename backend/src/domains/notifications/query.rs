use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Notification, NotificationRow};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct NotificationQuery;

#[Object]
impl NotificationQuery {
    /// Returns unread notifications for the authenticated user.
    /// Also includes broadcast notifications (user_id IS NULL) visible to all.
    async fn notifications(&self, ctx: &Context<'_>) -> AppResult<Vec<Notification>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| async_graphql::Error::new("Invalid token"))?;

        let rows = sqlx::query_as!(
            NotificationRow,
            r#"SELECT id, user_id AS "_user_id", type AS "type: _", title, body,
                      color, is_urgent, is_read, created_at
               FROM notifications
               WHERE is_read = false
                 AND (user_id = $1 OR user_id IS NULL)
               ORDER BY is_urgent DESC, created_at DESC
               LIMIT 20"#,
            user_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
