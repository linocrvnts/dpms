use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::*;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PrivacyConsentMutation;

#[Object]
impl PrivacyConsentMutation {
    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 2: DATA PROCESSING CONSENT
    // ══════════════════════════════════════════════════════════════════════════

    /// Grant data processing consent for one or more purposes.
    /// Creates append-only consent records — never mutates existing ones.
    /// Enforces guardian consent for minors (RA 10173 §12(b)).
    async fn grant_data_processing_consent(
        &self,
        ctx: &Context<'_>,
        input: GrantConsentInput,
    ) -> AppResult<Vec<DataProcessingConsent>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        if input.purpose_ids.is_empty() {
            return Err(AppError::BadRequest("At least one purpose_id is required".into()).extend());
        }

        // ── Minor consent age-gate (RA 10173 §12(b)) ────────────────────────
        // If the patient is under the configured minor_consent_age, guardian
        // information is required for consent to be valid.
        let patient = sqlx::query!(
            "SELECT date_of_birth FROM patients WHERE id = $1",
            input.patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Patient not found".into()).extend())?;

        let dob = patient.date_of_birth;
        let minor_consent_age: i32 = sqlx::query_scalar!(
            "SELECT minor_consent_age FROM clinic_settings WHERE id = 1"
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let today = chrono::Utc::now().date_naive();
        let age = today.years_since(dob).unwrap_or(0);

        if (age as i32) < minor_consent_age {
            // Patient is a minor — require guardian info
            let has_guardian = input.guardian_name.as_ref()
                .map(|n| !n.trim().is_empty())
                .unwrap_or(false);
            let has_relationship = input.guardian_relationship.as_ref()
                .map(|r| !r.trim().is_empty())
                .unwrap_or(false);

            if !has_guardian || !has_relationship {
                return Err(AppError::BadRequest(format!(
                    "Patient is under {} years old. Guardian name and relationship are required for consent (RA 10173 §12(b)).",
                    minor_consent_age
                )).extend());
            }
        }

        // Validate all purpose_ids exist and require consent
        let purposes = sqlx::query!(
            r#"SELECT id, code, name, consent_required
               FROM processing_purposes
               WHERE id = ANY($1) AND is_active = TRUE"#,
            &input.purpose_ids
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if purposes.len() != input.purpose_ids.len() {
            return Err(AppError::BadRequest(
                "One or more purpose IDs are invalid or inactive".into()
            ).extend());
        }

        let given_by = input.given_by.unwrap_or_else(|| "patient".into());
        let mut results = Vec::new();

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        for purpose in &purposes {
            let row = sqlx::query_as!(
                DataProcessingConsentRow,
                r#"INSERT INTO data_processing_consents
                   (patient_id, purpose_id, status, consent_version, consent_text,
                    given_by, guardian_name, guardian_relationship,
                    recorded_by_user_id, ip_address, user_agent)
                   VALUES ($1, $2, 'granted', $3, $4, $5, $6, $7, $8, $9, $10)
                   RETURNING id, patient_id, purpose_id, status AS "status: _",
                             consent_version, consent_text, given_by,
                             guardian_name, guardian_relationship,
                             recorded_by_user_id, ip_address, user_agent,
                             withdrawal_reason, consented_at"#,
                input.patient_id,
                purpose.id,
                input.consent_version,
                input.consent_text,
                given_by,
                input.guardian_name,
                input.guardian_relationship,
                user_id,
                input.ip_address,
                input.user_agent,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            let mut consent: DataProcessingConsent = row.into();
            consent.purpose_code = Some(purpose.code.clone());
            consent.purpose_name = Some(purpose.name.clone());
            results.push(consent);
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Audit
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            input.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();

        let purpose_names: Vec<&str> = purposes.iter().map(|p| p.name.as_str()).collect();
        let _ = audit(pool, user_id, Some(&claims.name),
            "consent_granted", "data_processing_consent",
            Some(&input.patient_id.to_string()),
            patient_name.as_deref(),
            Some(&format!("Purposes: {}", purpose_names.join(", "))), app_ctx).await;

        Ok(results)
    }

    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 3: CONSENT WITHDRAWAL
    // ══════════════════════════════════════════════════════════════════════════

    /// Withdraw consent for a specific processing purpose.
    /// Does NOT delete patient records — marks the purpose as withdrawn
    /// and blocks optional processing. Purposes with legal/contractual basis
    /// cannot be withdrawn.
    async fn withdraw_data_processing_consent(
        &self,
        ctx: &Context<'_>,
        input: WithdrawConsentInput,
    ) -> AppResult<DataProcessingConsent> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Verify the purpose allows withdrawal
        let purpose = sqlx::query!(
            r#"SELECT id, code, name, withdrawal_allowed, lawful_basis AS "lawful_basis: LawfulBasis"
               FROM processing_purposes WHERE id = $1"#,
            input.purpose_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Processing purpose not found".into()).extend())?;

        if !purpose.withdrawal_allowed {
            return Err(AppError::BadRequest(format!(
                "Consent withdrawal is not allowed for '{}'. Processing continues under lawful basis: {:?}.",
                purpose.name, purpose.lawful_basis
            )).extend());
        }

        // Verify there's an active consent to withdraw
        let current = sqlx::query_scalar!(
            r#"SELECT status AS "status: ConsentStatus"
               FROM data_processing_consents
               WHERE patient_id = $1 AND purpose_id = $2
               ORDER BY consented_at DESC LIMIT 1"#,
            input.patient_id,
            input.purpose_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if current != Some(ConsentStatus::Granted) {
            return Err(AppError::BadRequest(
                "No active consent found for this purpose to withdraw".into()
            ).extend());
        }

        // Create withdrawal event (append-only)
        let row = sqlx::query_as!(
            DataProcessingConsentRow,
            r#"INSERT INTO data_processing_consents
               (patient_id, purpose_id, status, given_by,
                recorded_by_user_id, withdrawal_reason)
               VALUES ($1, $2, 'withdrawn', 'patient', $3, $4)
               RETURNING id, patient_id, purpose_id, status AS "status: _",
                         consent_version, consent_text, given_by,
                         guardian_name, guardian_relationship,
                         recorded_by_user_id, ip_address, user_agent,
                         withdrawal_reason, consented_at"#,
            input.patient_id,
            input.purpose_id,
            user_id,
            input.reason,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Audit
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            input.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();

        let _ = audit(pool, user_id, Some(&claims.name),
            "consent_withdrawn", "data_processing_consent",
            Some(&input.patient_id.to_string()),
            patient_name.as_deref(),
            Some(&format!("Purpose: {}", purpose.name)), app_ctx).await;

        let mut consent: DataProcessingConsent = row.into();
        consent.purpose_code = Some(purpose.code);
        consent.purpose_name = Some(purpose.name);
        Ok(consent)
    }
}
