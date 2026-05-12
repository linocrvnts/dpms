use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{DentalChart, DentalChartRow, UpsertDentalChartInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct DentalChartMutation;

#[Object]
impl DentalChartMutation {
    /// Create or update the dental chart for a patient (upsert).
    async fn upsert_dental_chart(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
        input: UpsertDentalChartInput,
    ) -> AppResult<DentalChart> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Parse the JSON string into a Value for storage
        let chart_json: serde_json::Value = serde_json::from_str(&input.chart_data)
            .map_err(|e| AppError::BadRequest(
                format!("Invalid chart_data JSON: {}", e)
            ))
            .gql()?;

        let row = sqlx::query_as!(
            DentalChartRow,
            r#"INSERT INTO patient_dental_chart (patient_id, chart_data, notes)
               VALUES ($1, $2, $3)
               ON CONFLICT (patient_id) DO UPDATE SET
                 chart_data = $2,
                 notes      = COALESCE($3, patient_dental_chart.notes),
                 updated_at = NOW()
               RETURNING patient_id, chart_data, notes, updated_at"#,
            patient_id,
            chart_json,
            input.notes,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let chart: DentalChart = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "dental_chart",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Dental chart updated"), app_ctx).await;

        Ok(chart)
    }
}
