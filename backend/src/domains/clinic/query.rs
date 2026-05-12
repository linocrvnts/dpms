use async_graphql::{Context, Object};
use sqlx::PgPool;

use super::model::{ClinicSettings, ClinicSettingsRow};
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct ClinicQuery;

#[Object]
impl ClinicQuery {
    /// Returns the clinic's settings. No auth required — used on public pages too.
    async fn clinic_settings(&self, ctx: &Context<'_>) -> AppResult<ClinicSettings> {
        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as_unchecked!(
            ClinicSettingsRow,
            r#"SELECT name, email, phone, website, about, appointment_interval_minutes,
                      npc_registration_number, npc_registration_date, dpo_name, dpo_email,
                      minor_consent_age, updated_at
             FROM clinic_settings WHERE id = 1"#
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.into())
    }
}
