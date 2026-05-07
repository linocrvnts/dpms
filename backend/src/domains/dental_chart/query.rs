use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{DentalChart, DentalChartRow};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct DentalChartQuery;

#[Object]
impl DentalChartQuery {
    /// Fetch the dental chart for a patient.
    /// Returns null if no chart has been recorded yet.
    /// HIPAA §164.312(b): access is logged.
    async fn patient_dental_chart(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Option<DentalChart>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            DentalChartRow,
            r#"SELECT patient_id, chart_data, notes, updated_at
               FROM patient_dental_chart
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
            "accessed", "dental_chart",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Viewed dental chart"), app_ctx).await;

        Ok(row.map(Into::into))
    }
}
