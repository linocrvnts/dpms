use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{ClinicSettings, ClinicSettingsRow, UpdateClinicSettingsInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct ClinicMutation;

#[Object]
impl ClinicMutation {
    /// Update clinic settings — admin only.
    async fn update_clinic_settings(
        &self,
        ctx: &Context<'_>,
        input: UpdateClinicSettingsInput,
    ) -> AppResult<ClinicSettings> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        // Validate appointment_interval_minutes if provided
        if let Some(interval) = input.appointment_interval_minutes {
            if ![15, 30, 60].contains(&interval) {
                return Err(AppError::BadRequest(
                    "Appointment interval must be 15, 30, or 60 minutes".into(),
                ).extend());
            }
        }

        // Validate minor_consent_age if provided
        if let Some(age) = input.minor_consent_age {
            if age < 1 || age > 21 {
                return Err(AppError::BadRequest(
                    "Minor consent age must be between 1 and 21".into(),
                ).extend());
            }
        }

        let row = sqlx::query_as_unchecked!(
            ClinicSettingsRow,
            r#"UPDATE clinic_settings SET
                 name    = COALESCE($1, name),
                 email   = $2,
                 phone   = $3,
                 website = $4,
                 about   = $5,
                 appointment_interval_minutes = COALESCE($6, appointment_interval_minutes),
                 npc_registration_number = COALESCE($7, npc_registration_number),
                 npc_registration_date   = COALESCE($8, npc_registration_date),
                 dpo_name  = COALESCE($9, dpo_name),
                 dpo_email = COALESCE($10, dpo_email),
                 minor_consent_age = COALESCE($11, minor_consent_age)
               WHERE id = 1
               RETURNING name, email, phone, website, about, appointment_interval_minutes,
                         npc_registration_number, npc_registration_date, dpo_name, dpo_email,
                         minor_consent_age, updated_at"#,
            input.name,
            input.email,
            input.phone,
            input.website,
            input.about,
            input.appointment_interval_minutes,
            input.npc_registration_number,
            input.npc_registration_date,
            input.dpo_name,
            input.dpo_email,
            input.minor_consent_age,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let settings: ClinicSettings = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "clinic",
            Some("1"),
            Some(&settings.name),
            Some("Clinic settings updated"), app_ctx).await;

        Ok(settings)
    }
}
