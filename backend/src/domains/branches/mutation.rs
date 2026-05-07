use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Branch, BranchRow, CreateBranchInput, UpdateBranchInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct BranchMutation;

#[Object]
impl BranchMutation {
    /// Create a new branch — admin only.
    async fn create_branch(&self, ctx: &Context<'_>, input: CreateBranchInput) -> AppResult<Branch> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as!(
            BranchRow,
            r#"INSERT INTO branches (id, name, address, phone, email)
               VALUES ($1, $2, $3, $4, $5)
               RETURNING id, name, address, phone, email, is_active, created_at, updated_at"#,
            Uuid::new_v4(),
            input.name,
            input.address,
            input.phone,
            input.email,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let branch: Branch = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "branch",
            Some(&branch.id.to_string()),
            Some(&branch.name),
            None, app_ctx).await;

        Ok(branch)
    }

    /// Update a branch — admin only.
    async fn update_branch(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateBranchInput,
    ) -> AppResult<Branch> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as!(
            BranchRow,
            r#"UPDATE branches SET
                 name      = COALESCE($1, name),
                 address   = $2,
                 phone     = $3,
                 email     = $4,
                 is_active = COALESCE($5, is_active),
                 updated_at = NOW()
               WHERE id = $6
               RETURNING id, name, address, phone, email, is_active, created_at, updated_at"#,
            input.name,
            input.address,
            input.phone,
            input.email,
            input.is_active,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Branch {} not found", id)).extend())?;

        let branch: Branch = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "branch",
            Some(&branch.id.to_string()),
            Some(&branch.name),
            None, app_ctx).await;

        Ok(branch)
    }
}
