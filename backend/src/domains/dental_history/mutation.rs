use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{DentalHistory, DentalHistoryRow, DentalVisitFrequency, SnackingFrequency, UpsertDentalHistoryInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct DentalHistoryMutation;

#[Object]
impl DentalHistoryMutation {
    /// Create or update the dental history for a patient (upsert).
    /// Any field left as null is preserved if a record already exists.
    async fn upsert_dental_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
        input: UpsertDentalHistoryInput,
    ) -> AppResult<DentalHistory> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let habits_json = serde_json::to_value(
            input.habits.unwrap_or_default()
        ).unwrap_or(serde_json::json!([]));

        let row = sqlx::query_as!(
            DentalHistoryRow,
            r#"INSERT INTO patient_dental_history (
                 patient_id,
                 previous_dentist, last_visit,
                 consultation_reason, toothpaste_brand, brushing_frequency,
                 received_fluorides, first_dental_visit, had_bad_experience,
                 difficulty_brushing_child, family_member_tooth_decay,
                 dental_visit_frequency, snacking_frequency,
                 meals_snacks_consist_of, habits,
                 remarks
               ) VALUES (
                 $1,
                 $2,  $3,
                 $4,  $5,  $6,
                 $7,  $8,  $9,
                 $10, $11,
                 $12, $13,
                 $14, $15,
                 $16
               )
               ON CONFLICT (patient_id) DO UPDATE SET
                 previous_dentist          = COALESCE($2,  patient_dental_history.previous_dentist),
                 last_visit                = COALESCE($3,  patient_dental_history.last_visit),
                 consultation_reason       = COALESCE($4,  patient_dental_history.consultation_reason),
                 toothpaste_brand          = COALESCE($5,  patient_dental_history.toothpaste_brand),
                 brushing_frequency        = COALESCE($6,  patient_dental_history.brushing_frequency),
                 received_fluorides        = COALESCE($7,  patient_dental_history.received_fluorides),
                 first_dental_visit        = COALESCE($8,  patient_dental_history.first_dental_visit),
                 had_bad_experience        = COALESCE($9,  patient_dental_history.had_bad_experience),
                 difficulty_brushing_child = COALESCE($10, patient_dental_history.difficulty_brushing_child),
                 family_member_tooth_decay = COALESCE($11, patient_dental_history.family_member_tooth_decay),
                 dental_visit_frequency    = COALESCE($12, patient_dental_history.dental_visit_frequency),
                 snacking_frequency        = COALESCE($13, patient_dental_history.snacking_frequency),
                 meals_snacks_consist_of   = COALESCE($14, patient_dental_history.meals_snacks_consist_of),
                 habits                    = $15,
                 remarks                   = COALESCE($16, patient_dental_history.remarks),
                 updated_at                = NOW()
               RETURNING
                 patient_id,
                 previous_dentist, last_visit,
                 consultation_reason, toothpaste_brand, brushing_frequency,
                 received_fluorides, first_dental_visit, had_bad_experience,
                 difficulty_brushing_child, family_member_tooth_decay,
                 dental_visit_frequency AS "dental_visit_frequency: _",
                 snacking_frequency     AS "snacking_frequency: _",
                 meals_snacks_consist_of, habits,
                 remarks, updated_at"#,
            patient_id,
            input.previous_dentist,
            input.last_visit,
            input.consultation_reason,
            input.toothpaste_brand,
            input.brushing_frequency,
            input.received_fluorides,
            input.first_dental_visit,
            input.had_bad_experience,
            input.difficulty_brushing_child,
            input.family_member_tooth_decay,
            input.dental_visit_frequency as Option<DentalVisitFrequency>,
            input.snacking_frequency     as Option<SnackingFrequency>,
            input.meals_snacks_consist_of,
            habits_json,
            input.remarks,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let history: DentalHistory = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "dental_history",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Dental history updated"), app_ctx).await;

        Ok(history)
    }
}
