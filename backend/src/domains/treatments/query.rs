use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Treatment, TreatmentRow};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct TreatmentQuery;

#[Object]
impl TreatmentQuery {
    async fn treatment(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<Treatment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            TreatmentRow,
            r#"SELECT id, name, category, description, duration_minutes,
                      base_price_cents, insurance_coverage AS "insurance_coverage: _",
                      is_active, is_multi_session, default_sessions, default_payment_mode,
                      created_at, updated_at
               FROM treatments WHERE id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Treatment {} not found", id)).extend())?;

        Ok(row.into())
    }

    async fn treatments(&self, ctx: &Context<'_>, active_only: Option<bool>) -> AppResult<Vec<Treatment>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let active_only = active_only.unwrap_or(true);

        let rows = sqlx::query_as!(
            TreatmentRow,
            r#"SELECT id, name, category, description, duration_minutes,
                      base_price_cents, insurance_coverage AS "insurance_coverage: _",
                      is_active, is_multi_session, default_sessions, default_payment_mode,
                      created_at, updated_at
               FROM treatments
               WHERE ($1 = false OR is_active = true)
               ORDER BY category, name"#,
            active_only
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
