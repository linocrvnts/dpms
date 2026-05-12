use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{MedicalHistory, MedicalHistoryCompletionStatus, MedicalHistoryRow};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct MedicalHistoryQuery;

#[Object]
impl MedicalHistoryQuery {
    /// Fetch the medical history for a patient.
    /// Returns null if no medical history has been recorded yet.
    /// HIPAA §164.312(b): access is logged.
    async fn patient_medical_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Option<MedicalHistory>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        // PHI — use revocation-checked auth
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            MedicalHistoryRow,
            r#"SELECT
                 patient_id,
                 physician_name, physician_specialty, physician_address, physician_contact,
                 in_good_health, health_condition,
                 under_medical_treatment, treatment_condition,
                 has_serious_illness, illness_details,
                 has_been_hospitalized, hospitalization_details,
                 taking_medications, medications_list,
                 uses_tobacco, uses_drugs_alcohol,
                 allergic_local_anesthetic, allergic_penicillin, allergic_antibiotics,
                 allergic_sulfa_drugs, allergic_aspirin, allergic_latex, allergies_other,
                 bleeding_time, blood_type, blood_pressure,
                 is_pregnant, is_nursing, on_birth_control,
                 conditions, conditions_other,
                 signature_data,
                 completion_status, completed_at, completed_by,
                 missing_fields, import_metadata,
                 updated_at
               FROM patient_medical_history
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
            "accessed", "medical_history",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Viewed medical history"), app_ctx).await;

        Ok(row.map(Into::into))
    }

    /// Check the completion status of a patient's medical history.
    /// Returns the status and list of missing required fields.
    /// Does not require the full medical history to be loaded.
    async fn medical_history_completion_status(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<MedicalHistoryCompletionStatus> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Check if medical history exists at all
        let row = sqlx::query!(
            r#"SELECT completion_status, missing_fields
               FROM patient_medical_history
               WHERE patient_id = $1"#,
            patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        match row {
            Some(r) => {
                let missing: Vec<String> = r.missing_fields
                    .as_ref()
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let is_complete = r.completion_status == "complete";
                Ok(MedicalHistoryCompletionStatus {
                    patient_id,
                    completion_status: r.completion_status,
                    missing_fields: missing,
                    is_complete,
                })
            }
            None => {
                // No medical history at all — all fields are missing
                Ok(MedicalHistoryCompletionStatus {
                    patient_id,
                    completion_status: "incomplete".to_string(),
                    missing_fields: super::model::REQUIRED_QUESTION_FIELDS
                        .iter().map(|s| s.to_string()).collect(),
                    is_complete: false,
                })
            }
        }
    }
}
