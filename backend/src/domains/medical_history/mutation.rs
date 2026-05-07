use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{MedicalHistory, MedicalHistoryRow, UpsertMedicalHistoryInput, compute_completion};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct MedicalHistoryMutation;

// ── Core upsert logic (shared by both resolvers) ─────────────────────────────

async fn upsert_inner(
    app_ctx: &AppContext,
    pool: &PgPool,
    patient_id: Uuid,
    input: UpsertMedicalHistoryInput,
) -> AppResult<MedicalHistory> {
    // Serialize conditions Vec<String> → JSONB
    let conditions_json = serde_json::to_value(
        input.conditions.unwrap_or_default()
    ).unwrap_or(serde_json::json!([]));

    // For upsert, we need to know the effective values after COALESCE
    // to compute completion_status. Fetch existing row if any.
    #[derive(sqlx::FromRow)]
    struct ExistingQuestions {
        in_good_health: Option<bool>,
        under_medical_treatment: Option<bool>,
        has_serious_illness: Option<bool>,
        has_been_hospitalized: Option<bool>,
        taking_medications: Option<bool>,
        uses_tobacco: Option<bool>,
        uses_drugs_alcohol: Option<bool>,
        completion_status: String,
        completed_at: Option<chrono::DateTime<chrono::Utc>>,
        completed_by: Option<Uuid>,
        import_metadata: Option<serde_json::Value>,
    }

    let existing = sqlx::query_as_unchecked!(
        ExistingQuestions,
        r#"SELECT in_good_health, under_medical_treatment, has_serious_illness,
                  has_been_hospitalized, taking_medications, uses_tobacco, uses_drugs_alcohol,
                  completion_status, completed_at, completed_by, import_metadata
           FROM patient_medical_history WHERE patient_id = $1"#,
        patient_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    // Compute effective values (input overrides existing via COALESCE)
    let eff_in_good_health = input.in_good_health.or(existing.as_ref().and_then(|e| e.in_good_health));
    let eff_under_medical_treatment = input.under_medical_treatment.or(existing.as_ref().and_then(|e| e.under_medical_treatment));
    let eff_has_serious_illness = input.has_serious_illness.or(existing.as_ref().and_then(|e| e.has_serious_illness));
    let eff_has_been_hospitalized = input.has_been_hospitalized.or(existing.as_ref().and_then(|e| e.has_been_hospitalized));
    let eff_taking_medications = input.taking_medications.or(existing.as_ref().and_then(|e| e.taking_medications));
    let eff_uses_tobacco = input.uses_tobacco.or(existing.as_ref().and_then(|e| e.uses_tobacco));
    let eff_uses_drugs_alcohol = input.uses_drugs_alcohol.or(existing.as_ref().and_then(|e| e.uses_drugs_alcohol));

    let (completion_status, missing) = compute_completion(
        eff_in_good_health,
        eff_under_medical_treatment,
        eff_has_serious_illness,
        eff_has_been_hospitalized,
        eff_taking_medications,
        eff_uses_tobacco,
        eff_uses_drugs_alcohol,
    );

    let missing_json = serde_json::to_value(&missing).unwrap_or(serde_json::json!([]));

    // Determine completed_at and completed_by
    let was_complete = existing.as_ref().map(|e| e.completion_status == "complete").unwrap_or(false);
    let now_complete = completion_status == "complete";

    // Get current user ID for completed_by tracking
    let claims = app_ctx.require_auth_checked(pool).await.ok();
    let current_user_id = claims.as_ref().and_then(|c| Uuid::parse_str(&c.sub).ok());

    // If transitioning to complete, set completed_at/completed_by
    let completed_at = if now_complete && !was_complete {
        Some(chrono::Utc::now())
    } else if was_complete {
        existing.as_ref().and_then(|e| e.completed_at)
    } else {
        None
    };

    let completed_by = if now_complete && !was_complete {
        current_user_id
    } else if was_complete {
        existing.as_ref().and_then(|e| e.completed_by)
    } else {
        None
    };

    let import_metadata_json = input.import_metadata.or(
        existing.and_then(|e| e.import_metadata)
    );

    let row = sqlx::query_as!(
        MedicalHistoryRow,
        r#"INSERT INTO patient_medical_history (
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
             missing_fields, import_metadata
           ) VALUES (
             $1,
             $2,  $3,  $4,  $5,
             $6,  $7,
             $8,  $9,
             $10, $11,
             $12, $13,
             $14, $15,
             $16, $17,
             $18, $19, $20, $21, $22, $23, $24,
             $25, $26, $27,
             $28, $29, $30,
             $31, $32,
             $33,
             $34, $35, $36,
             $37, $38
           )
           ON CONFLICT (patient_id) DO UPDATE SET
             physician_name            = COALESCE($2,  patient_medical_history.physician_name),
             physician_specialty       = COALESCE($3,  patient_medical_history.physician_specialty),
             physician_address         = COALESCE($4,  patient_medical_history.physician_address),
             physician_contact         = COALESCE($5,  patient_medical_history.physician_contact),
             in_good_health            = COALESCE($6,  patient_medical_history.in_good_health),
             health_condition          = COALESCE($7,  patient_medical_history.health_condition),
             under_medical_treatment   = COALESCE($8,  patient_medical_history.under_medical_treatment),
             treatment_condition       = COALESCE($9,  patient_medical_history.treatment_condition),
             has_serious_illness       = COALESCE($10, patient_medical_history.has_serious_illness),
             illness_details           = COALESCE($11, patient_medical_history.illness_details),
             has_been_hospitalized     = COALESCE($12, patient_medical_history.has_been_hospitalized),
             hospitalization_details   = COALESCE($13, patient_medical_history.hospitalization_details),
             taking_medications        = COALESCE($14, patient_medical_history.taking_medications),
             medications_list          = COALESCE($15, patient_medical_history.medications_list),
             uses_tobacco              = COALESCE($16, patient_medical_history.uses_tobacco),
             uses_drugs_alcohol        = COALESCE($17, patient_medical_history.uses_drugs_alcohol),
             allergic_local_anesthetic = COALESCE($18, patient_medical_history.allergic_local_anesthetic),
             allergic_penicillin       = COALESCE($19, patient_medical_history.allergic_penicillin),
             allergic_antibiotics      = COALESCE($20, patient_medical_history.allergic_antibiotics),
             allergic_sulfa_drugs      = COALESCE($21, patient_medical_history.allergic_sulfa_drugs),
             allergic_aspirin          = COALESCE($22, patient_medical_history.allergic_aspirin),
             allergic_latex            = COALESCE($23, patient_medical_history.allergic_latex),
             allergies_other           = COALESCE($24, patient_medical_history.allergies_other),
             bleeding_time             = COALESCE($25, patient_medical_history.bleeding_time),
             blood_type                = COALESCE($26, patient_medical_history.blood_type),
             blood_pressure            = COALESCE($27, patient_medical_history.blood_pressure),
             is_pregnant               = COALESCE($28, patient_medical_history.is_pregnant),
             is_nursing                = COALESCE($29, patient_medical_history.is_nursing),
             on_birth_control          = COALESCE($30, patient_medical_history.on_birth_control),
             conditions                = $31,
             conditions_other          = COALESCE($32, patient_medical_history.conditions_other),
             signature_data            = COALESCE($33, patient_medical_history.signature_data),
             completion_status         = $34,
             completed_at              = $35,
             completed_by              = $36,
             missing_fields            = $37,
             import_metadata           = COALESCE($38, patient_medical_history.import_metadata),
             updated_at                = NOW()
           RETURNING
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
             updated_at"#,
        patient_id,
        input.physician_name,
        input.physician_specialty,
        input.physician_address,
        input.physician_contact,
        input.in_good_health,
        input.health_condition,
        input.under_medical_treatment,
        input.treatment_condition,
        input.has_serious_illness,
        input.illness_details,
        input.has_been_hospitalized,
        input.hospitalization_details,
        input.taking_medications,
        input.medications_list,
        input.uses_tobacco,
        input.uses_drugs_alcohol,
        input.allergic_local_anesthetic,
        input.allergic_penicillin,
        input.allergic_antibiotics,
        input.allergic_sulfa_drugs,
        input.allergic_aspirin,
        input.allergic_latex,
        input.allergies_other,
        input.bleeding_time,
        input.blood_type,
        input.blood_pressure,
        input.is_pregnant,
        input.is_nursing,
        input.on_birth_control,
        conditions_json,
        input.conditions_other,
        input.signature_data,
        completion_status,
        completed_at,
        completed_by,
        missing_json,
        import_metadata_json,
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    let history: MedicalHistory = row.into();

    // Audit — non-fatal
    let patient_name = sqlx::query_scalar!(
        "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
        patient_id
    ).fetch_optional(pool).await.ok().flatten().flatten();
    let _ = audit(pool,
        current_user_id,
        claims.as_ref().map(|c| c.name.as_str()),
        "updated", "medical_history",
        Some(&patient_id.to_string()),
        patient_name.as_deref(),
        Some(&format!("Medical history updated (status: {})", history.completion_status)), app_ctx).await;

    Ok(history)
}

// ── GraphQL resolvers ─────────────────────────────────────────────────────────

#[Object]
impl MedicalHistoryMutation {
    /// Create or update the medical history for a patient (upsert).
    /// Accepts partial data — questions 1–7 may be NULL (for imports/seeder).
    /// Completion status is computed automatically based on which required
    /// questions have been answered.
    async fn upsert_medical_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
        input: UpsertMedicalHistoryInput,
    ) -> AppResult<MedicalHistory> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        upsert_inner(app_ctx, pool, patient_id, input).await
    }

    /// Complete a patient's medical history by providing the missing required fields.
    /// Alias for upsert — the completion_status is recomputed automatically.
    /// Use this endpoint when explicitly completing previously incomplete records.
    async fn complete_medical_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
        input: UpsertMedicalHistoryInput,
    ) -> AppResult<MedicalHistory> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        upsert_inner(app_ctx, pool, patient_id, input).await
    }
}
