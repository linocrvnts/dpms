use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{CreateTreatmentInput, Treatment, TreatmentRow, UpdateTreatmentInput};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct TreatmentMutation;

#[Object]
impl TreatmentMutation {
    async fn create_treatment(
        &self,
        ctx: &Context<'_>,
        input: CreateTreatmentInput,
    ) -> AppResult<Treatment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as!(
            TreatmentRow,
            r#"INSERT INTO treatments (id, name, category, description, duration_minutes,
                                       base_price_cents, insurance_coverage,
                                       is_multi_session, default_sessions, default_payment_mode)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
               RETURNING id, name, category, description, duration_minutes,
                         base_price_cents, insurance_coverage AS "insurance_coverage: _",
                         is_active, is_multi_session, default_sessions, default_payment_mode,
                         created_at, updated_at"#,
            Uuid::new_v4(),
            input.name,
            input.category,
            input.description,
            input.duration_minutes,
            input.base_price_cents,
            input.insurance_coverage as crate::domains::treatments::model::InsuranceCoverage,
            input.is_multi_session.unwrap_or(false),
            input.default_sessions,
            input.default_payment_mode,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.into())
    }

    async fn update_treatment(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateTreatmentInput,
    ) -> AppResult<Treatment> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as!(
            TreatmentRow,
            r#"UPDATE treatments SET
                 name               = COALESCE($1, name),
                 category           = COALESCE($2, category),
                 description        = COALESCE($3, description),
                 duration_minutes   = COALESCE($4, duration_minutes),
                 base_price_cents   = COALESCE($5, base_price_cents),
                 insurance_coverage = COALESCE($6, insurance_coverage),
                 is_active          = COALESCE($7, is_active),
                 is_multi_session   = COALESCE($8, is_multi_session),
                 default_sessions   = COALESCE($9, default_sessions),
                 default_payment_mode = COALESCE($10, default_payment_mode),
                 updated_at         = NOW()
               WHERE id = $11
               RETURNING id, name, category, description, duration_minutes,
                         base_price_cents, insurance_coverage AS "insurance_coverage: _",
                         is_active, is_multi_session, default_sessions, default_payment_mode,
                         created_at, updated_at"#,
            input.name,
            input.category,
            input.description,
            input.duration_minutes,
            input.base_price_cents,
            input.insurance_coverage as Option<crate::domains::treatments::model::InsuranceCoverage>,
            input.is_active,
            input.is_multi_session,
            input.default_sessions,
            input.default_payment_mode,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Treatment {} not found", id)).extend())?;

        Ok(row.into())
    }
}
