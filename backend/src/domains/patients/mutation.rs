use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{CreatePatientInput, Gender, CivilStatus, Patient, PatientRow, PatientStatus, UpdatePatientInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct PatientMutation;

/// Detect duplicate patients after inserting a new patient.
/// Creates candidate entries in patient_duplicate_candidates and marks the
/// patient as suspected_duplicate if matches are found.
/// This is non-blocking — it never prevents patient creation.
async fn detect_duplicates_post_insert(
    pool: &PgPool,
    patient_id: Uuid,
    norm_first: &str,
    _norm_middle: &str,
    norm_last: &str,
    dob: Option<chrono::NaiveDate>,
    phone: Option<&str>,
    email: Option<&str>,
) {
    // Clean phone for comparison
    let phone_clean: Option<String> = phone
        .map(|p: &str| p.replace(' ', ""))
        .filter(|p| p.len() >= 6);

    let email_lower: Option<String> = email.map(|e| e.to_lowercase());

    // Find potential matches (excluding self, archived, and already-merged patients)
    let match_result = sqlx::query!(
        r#"SELECT id, first_name, last_name, date_of_birth, phone, email
           FROM patients
           WHERE id != $1
             AND status != 'archived'::patient_status
             AND status != 'merged'::patient_status
             AND (
               -- Exact normalized name match
               (normalized_first_name = $2 AND normalized_last_name = $3)
               -- Same DOB + last name
               OR ($4::date IS NOT NULL AND date_of_birth = $4 AND normalized_last_name = $3)
               -- Same phone number
               OR ($5::text IS NOT NULL AND REPLACE(COALESCE(phone, ''), ' ', '') = $5)
               -- Same email
               OR ($6::text IS NOT NULL AND LOWER(COALESCE(email, '')) = $6)
             )
           LIMIT 10"#,
        patient_id,
        norm_first,
        norm_last,
        dob,
        phone_clean.as_deref(),
        email_lower.as_deref(),
    )
    .fetch_all(pool)
    .await;

    let matched_rows = match match_result {
        Ok(m) => m,
        Err(_) => return, // Non-fatal — don't block patient creation
    };

    if matched_rows.is_empty() {
        return;
    }

    let mut has_candidates = false;

    for m in &matched_rows {
        // Check if this pair is already excluded
        let (low, high) = if patient_id < m.id {
            (patient_id, m.id)
        } else {
            (m.id, patient_id)
        };

        let excluded = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patient_duplicate_exclusions WHERE patient_id_low = $1 AND patient_id_high = $2)",
            low, high,
        )
        .fetch_one(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(false);

        if excluded {
            continue;
        }

        // Check if a pending candidate already exists for this pair
        let existing = sqlx::query_scalar!(
            r#"SELECT EXISTS(
                SELECT 1 FROM patient_duplicate_candidates
                WHERE status = 'pending'::duplicate_candidate_status
                  AND (
                    (source_patient_id = $1 AND matched_patient_id = $2)
                    OR (source_patient_id = $2 AND matched_patient_id = $1)
                  )
            )"#,
            patient_id, m.id,
        )
        .fetch_one(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(false);

        if existing {
            continue;
        }

        // Calculate confidence score and match reason
        let m_first = m.first_name.trim().to_lowercase();
        let m_last = m.last_name.trim().to_lowercase();
        let m_phone_clean: String = m.phone.as_deref()
            .map(|p: &str| p.replace(' ', ""))
            .unwrap_or_default();

        let mut score: f64 = 0.0;
        let mut reasons: Vec<&str> = Vec::new();

        if norm_first == m_first && norm_last == m_last {
            score += 40.0;
            reasons.push("name_match");
        } else if norm_last == m_last {
            score += 20.0;
            reasons.push("last_name_match");
        }

        if let Some(d) = dob {
            if m.date_of_birth == d {
                score += 30.0;
                reasons.push("dob_match");
            }
        }

        if let Some(ref pc) = phone_clean {
            if !pc.is_empty() && !m_phone_clean.is_empty() && *pc == m_phone_clean {
                score += 20.0;
                reasons.push("phone_match");
            }
        }

        if let Some(ref el) = email_lower {
            if let Some(ref me) = m.email {
                if !el.is_empty() && *el == me.to_lowercase() {
                    score += 10.0;
                    reasons.push("email_match");
                }
            }
        }

        if score < 20.0 {
            continue; // Too low confidence
        }

        let reason = reasons.join(", ");

        // Cast $4 as NUMERIC explicitly for the DECIMAL column
        let _ = sqlx::query(
            r#"INSERT INTO patient_duplicate_candidates
               (id, source_patient_id, matched_patient_id, confidence_score, match_reason, status)
               VALUES ($1, $2, $3, $4::NUMERIC, $5, 'pending'::duplicate_candidate_status)
               ON CONFLICT DO NOTHING"#,
        )
        .bind(Uuid::new_v4())
        .bind(patient_id)
        .bind(m.id)
        .bind(score)
        .bind(&reason)
        .execute(pool)
        .await;

        has_candidates = true;

        // Also mark the matched patient as suspected_duplicate
        let _ = sqlx::query!(
            "UPDATE patients SET suspected_duplicate = TRUE WHERE id = $1 AND suspected_duplicate = FALSE",
            m.id,
        )
        .execute(pool)
        .await;
    }

    // Mark the new patient as suspected_duplicate if any candidates were created
    if has_candidates {
        let _ = sqlx::query!(
            "UPDATE patients SET suspected_duplicate = TRUE WHERE id = $1",
            patient_id,
        )
        .execute(pool)
        .await;
    }
}

#[Object]
impl PatientMutation {
    async fn create_patient(
        &self,
        ctx: &Context<'_>,
        input: CreatePatientInput,
    ) -> AppResult<Patient> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        if input.date_of_birth.is_none() {
            return Err(AppError::BadRequest("Date of birth is required.".into()).extend());
        }
        if input.gender.is_none() {
            return Err(AppError::BadRequest("Sex is required.".into()).extend());
        }

        // Normalize name fields for duplicate detection
        let norm_first = input.first_name.trim().to_lowercase();
        let norm_middle = input.middle_name.as_deref()
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_default();
        let norm_last = input.last_name.trim().to_lowercase();

        let patient_id = Uuid::new_v4();

        let row = sqlx::query_as!(
            PatientRow,
            r#"INSERT INTO patients (
                 id,
                 first_name, middle_name, last_name, suffix, nickname,
                 date_of_birth, gender, civil_status, religion, nationality,
                 address, phone, email,
                 emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
                 school, company, occupation, office_phone,
                 referred_by_name, referred_by_phone,
                 normalized_first_name, normalized_middle_name, normalized_last_name
               ) VALUES (
                 $1,
                 $2,  $3,  $4,  $5,  $6,
                 $7,  $8,  $9,  $10, $11,
                 $12, $13, $14,
                 $15, $16, $17,
                 $18, $19, $20, $21,
                 $22, $23,
                 $24, $25, $26
               )
               RETURNING
                 id,
                 first_name, middle_name, last_name, suffix, nickname,
                 date_of_birth, gender AS "gender: _", civil_status AS "civil_status: _",
                 religion, nationality,
                 address, phone, email,
                 emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
                 school, company, occupation, office_phone,
                 referred_by_name, referred_by_phone,
                 photo_key,
                 status AS "status: _", created_at, updated_at"#,
            patient_id,
            input.first_name,
            input.middle_name,
            input.last_name,
            input.suffix,
            input.nickname,
            input.date_of_birth,
            input.gender       as Option<Gender>,
            input.civil_status as Option<CivilStatus>,
            input.religion,
            input.nationality,
            input.address,
            input.phone,
            input.email,
            input.emergency_contact_name,
            input.emergency_contact_relationship,
            input.emergency_contact_phone,
            input.school,
            input.company,
            input.occupation,
            input.office_phone,
            input.referred_by_name,
            input.referred_by_phone,
            norm_first.clone(),
            norm_middle.clone(),
            norm_last.clone(),
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let patient: Patient = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = format!("{} {}", patient.first_name, patient.last_name);
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "patient",
            Some(&patient.id.to_string()),
            Some(&patient_name),
            None, app_ctx).await;

        // Post-insert duplicate detection — non-blocking, non-fatal
        detect_duplicates_post_insert(
            pool,
            patient.id,
            &norm_first,
            &norm_middle,
            &norm_last,
            patient.date_of_birth,
            patient.phone.as_deref(),
            patient.email.as_deref(),
        ).await;

        Ok(patient)
    }

    async fn update_patient(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdatePatientInput,
    ) -> AppResult<Patient> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            PatientRow,
            r#"UPDATE patients SET
                 first_name                        = COALESCE($1,  first_name),
                 middle_name                       = COALESCE($2,  middle_name),
                 last_name                         = COALESCE($3,  last_name),
                 suffix                            = COALESCE($4,  suffix),
                 nickname                          = COALESCE($5,  nickname),
                 date_of_birth                     = COALESCE($6,  date_of_birth),
                 gender                            = COALESCE($7,  gender),
                 civil_status                      = COALESCE($8,  civil_status),
                 religion                          = COALESCE($9,  religion),
                 nationality                       = COALESCE($10, nationality),
                 address                           = COALESCE($11, address),
                 phone                             = COALESCE($12, phone),
                 email                             = COALESCE($13, email),
                 emergency_contact_name            = COALESCE($14, emergency_contact_name),
                 emergency_contact_relationship    = COALESCE($15, emergency_contact_relationship),
                 emergency_contact_phone           = COALESCE($16, emergency_contact_phone),
                 school                            = COALESCE($17, school),
                 company                           = COALESCE($18, company),
                 occupation                        = COALESCE($19, occupation),
                 office_phone                      = COALESCE($20, office_phone),
                 referred_by_name                  = COALESCE($21, referred_by_name),
                 referred_by_phone                 = COALESCE($22, referred_by_phone),
                 status                            = COALESCE($23, status),
                 normalized_first_name             = COALESCE($25, normalized_first_name),
                 normalized_middle_name            = COALESCE($26, normalized_middle_name),
                 normalized_last_name              = COALESCE($27, normalized_last_name),
                 updated_at                        = NOW()
               WHERE id = $24
               RETURNING
                 id,
                 first_name, middle_name, last_name, suffix, nickname,
                 date_of_birth, gender AS "gender: _", civil_status AS "civil_status: _",
                 religion, nationality,
                 address, phone, email,
                 emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
                 school, company, occupation, office_phone,
                 referred_by_name, referred_by_phone,
                 photo_key,
                 status AS "status: _", created_at, updated_at"#,
            input.first_name,
            input.middle_name,
            input.last_name,
            input.suffix,
            input.nickname,
            input.date_of_birth,
            input.gender       as Option<Gender>,
            input.civil_status as Option<CivilStatus>,
            input.religion,
            input.nationality,
            input.address,
            input.phone,
            input.email,
            input.emergency_contact_name,
            input.emergency_contact_relationship,
            input.emergency_contact_phone,
            input.school,
            input.company,
            input.occupation,
            input.office_phone,
            input.referred_by_name,
            input.referred_by_phone,
            input.status as Option<PatientStatus>,
            id,
            input.first_name.as_ref().map(|s| s.trim().to_lowercase()),
            input.middle_name.as_ref().map(|s| s.trim().to_lowercase()),
            input.last_name.as_ref().map(|s| s.trim().to_lowercase()),
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Patient {} not found", id)).extend())?;

        let patient: Patient = row.into();

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = format!("{} {}", patient.first_name, patient.last_name);
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "patient",
            Some(&patient.id.to_string()),
            Some(&patient_name),
            None, app_ctx).await;

        Ok(patient)
    }

    /// Soft-delete: sets status to Archived rather than deleting the row.
    async fn archive_patient(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let result = sqlx::query!(
            "UPDATE patients SET status = 'archived', updated_at = NOW() WHERE id = $1",
            id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(format!("Patient {} not found", id)).extend());
        }

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "deleted", "patient",
            Some(&id.to_string()),
            patient_name.as_deref(),
            Some("Archived"), app_ctx).await;

        Ok(true)
    }

    /// Set or replace the patient's photo.
    /// The key must start with "patient-avatars/" (patient-files bucket).
    /// Deletes the previous photo from S3 (best-effort).
    async fn set_patient_photo(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
        key: String,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Validate key prefix — must be a patient-avatar upload
        if !key.starts_with("patient-avatars/") {
            return Err(AppError::BadRequest("Invalid photo key".into()).extend());
        }

        // Fetch current photo_key for cleanup
        let old_key: Option<String> = sqlx::query_scalar(
            "SELECT photo_key FROM patients WHERE id = $1"
        )
        .bind(patient_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Patient {} not found", patient_id)).extend())?;

        // Update photo_key
        sqlx::query(
            "UPDATE patients SET photo_key = $1, updated_at = NOW() WHERE id = $2"
        )
        .bind(&key)
        .bind(patient_id)
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Delete old photo from S3 (best-effort, patient-files bucket)
        if let Some(old) = old_key {
            if !old.is_empty() {
                if let Some(s3_client) = ctx.data_opt::<aws_sdk_s3::Client>() {
                    let config = ctx.data_unchecked::<std::sync::Arc<crate::config::Config>>();
                    crate::domains::uploads::model::delete_s3_object(
                        s3_client, &config.s3.patient_files_bucket, &old
                    ).await;
                }
            }
        }

        // Audit — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            user_id,
            Some(&claims.name),
            "updated", "patient",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Patient photo updated"), app_ctx).await;

        Ok(true)
    }

    /// Remove the patient's photo.
    /// Clears `photo_key` in the database and deletes the S3 object (best-effort).
    /// Returns true even if no photo existed (idempotent).
    async fn remove_patient_photo(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Fetch current photo_key (also validates patient exists)
        let old_key: Option<String> = sqlx::query_scalar(
            "SELECT photo_key FROM patients WHERE id = $1"
        )
        .bind(patient_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Patient {} not found", patient_id)).extend())?;

        // Clear photo_key in DB
        sqlx::query(
            "UPDATE patients SET photo_key = NULL, updated_at = NOW() WHERE id = $1"
        )
        .bind(patient_id)
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Delete old photo from S3 (best-effort, patient-files bucket)
        if let Some(old) = old_key {
            if !old.is_empty() {
                if let Some(s3_client) = ctx.data_opt::<aws_sdk_s3::Client>() {
                    let config = ctx.data_unchecked::<std::sync::Arc<crate::config::Config>>();
                    crate::domains::uploads::model::delete_s3_object(
                        s3_client, &config.s3.patient_files_bucket, &old
                    ).await;
                }
            }
        }

        // Audit — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten();
        let _ = audit(pool,
            user_id,
            Some(&claims.name),
            "deleted", "patient_photo",
            Some(&patient_id.to_string()),
            patient_name.as_deref(),
            Some("Patient photo removed"), app_ctx).await;

        Ok(true)
    }
}
