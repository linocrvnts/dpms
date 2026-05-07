use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{DentalHistory, DentalHistoryRow};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct DentalHistoryQuery;

#[Object]
impl DentalHistoryQuery {
    /// Fetch the dental history for a patient.
    /// Returns null if no dental history has been recorded yet.
    /// HIPAA §164.312(b): access is logged.
    async fn patient_dental_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Option<DentalHistory>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            DentalHistoryRow,
            r#"SELECT
                 patient_id,
                 previous_dentist, last_visit,
                 consultation_reason, toothpaste_brand, brushing_frequency,
                 received_fluorides, first_dental_visit, had_bad_experience,
                 difficulty_brushing_child, family_member_tooth_decay,
                 dental_visit_frequency AS "dental_visit_frequency: _",
                 snacking_frequency     AS "snacking_frequency: _",
                 meals_snacks_consist_of, habits,
                 remarks, updated_at
               FROM patient_dental_history
               WHERE patient_id = $1"#,
            patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Audit PHI access — non-fatal
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed", "dental_history",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Viewed dental history"), app_ctx).await;

        Ok(row.map(Into::into))
    }
}
