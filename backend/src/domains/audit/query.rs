use std::sync::Arc;

use async_graphql::{Context, Object};
use sqlx::PgPool;

use super::model::{AuditAction, AuditLogPage, AuditLogRow};
use crate::config::Config;
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct AuditQuery;

#[Object]
impl AuditQuery {
    /// Paginated audit log — admin/owner only.
    async fn audit_logs(
        &self,
        ctx: &Context<'_>,
        action: Option<AuditAction>,
        resource_type: Option<String>,
        search: Option<String>,
        page: Option<i32>,
        page_size: Option<i32>,
    ) -> AppResult<AuditLogPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool      = ctx.data_unchecked::<PgPool>();
        let config    = ctx.data_unchecked::<Arc<Config>>();
        let page      = page.unwrap_or(1).max(1);
        let page_size = page_size.unwrap_or(20).clamp(1, 100);
        let offset    = ((page - 1) * page_size) as i64;
        let search    = search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        let rows = sqlx::query_as!(
            AuditLogRow,
            r#"SELECT a.id, a.user_id AS "_user_id: _", a.user_name, a.action AS "action: _",
                      a.resource_type, a.resource_id, a.resource_name, a.details,
                      u.avatar_key AS user_avatar_key,
                      a.ip_address, a.user_agent,
                      a.created_at
               FROM audit_logs a
               LEFT JOIN users u ON u.id = a.user_id
               WHERE
                 ($1::audit_action IS NULL OR a.action = $1)
                 AND ($2::text IS NULL OR a.resource_type = $2)
                 AND ($3::text IS NULL OR
                      LOWER(COALESCE(a.user_name,'')) LIKE $3 OR
                      LOWER(COALESCE(a.resource_name,'')) LIKE $3 OR
                      LOWER(COALESCE(a.details,'')) LIKE $3)
               ORDER BY a.created_at DESC
               LIMIT $4 OFFSET $5"#,
            action as Option<AuditAction>,
            resource_type,
            search.clone() as Option<String>,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM audit_logs
               WHERE
                 ($1::audit_action IS NULL OR action = $1)
                 AND ($2::text IS NULL OR resource_type = $2)
                 AND ($3::text IS NULL OR
                      LOWER(COALESCE(user_name,'')) LIKE $3 OR
                      LOWER(COALESCE(resource_name,'')) LIKE $3 OR
                      LOWER(COALESCE(details,'')) LIKE $3)"#,
            action as Option<AuditAction>,
            resource_type,
            search as Option<String>,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let cdn = &config.s3.cdn_domain;
        Ok(AuditLogPage {
            items: rows.into_iter().map(|r| r.into_log(cdn)).collect(),
            total,
            page,
            page_size,
        })
    }
}
