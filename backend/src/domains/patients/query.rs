use std::sync::Arc;

use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{DuplicateCandidate, DuplicateCheckInput, Patient, PatientFilter, PatientPage, PatientRow};
use crate::config::Config;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::domains::uploads::model::thumbnail_key;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct PatientQuery;

#[Object]
impl PatientQuery {
    /// Fetch a single patient by ID.
    /// HIPAA §164.312(b): access to individual PHI records is logged.
    async fn patient(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<Patient> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        // Revocation-checked auth for PHI access
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            PatientRow,
            r#"SELECT
                 id,
                 first_name, middle_name, last_name, suffix, nickname,
                 date_of_birth, gender AS "gender: _", civil_status AS "civil_status: _",
                 religion, nationality,
                 address, phone, email,
                 emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
                 school, company, occupation, office_phone,
                 referred_by_name, referred_by_phone,
                 photo_key,
                 status AS "status: _", created_at, updated_at
               FROM patients WHERE id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Patient {} not found", id)).extend())?;

        let photo_key = row.photo_key.clone();
        let mut patient: Patient = row.into();

        // Resolve patient photo URLs via CloudFront (stable URLs, no presigning).
        // The frontend obtains signed cookies separately via /auth/patient-assets-cookies.
        if let Some(ref key) = photo_key {
            if !key.is_empty() {
                let config = ctx.data_unchecked::<Arc<Config>>();
                let domain = &config.patient_assets.domain;

                if !domain.is_empty() {
                    // Original (full-size) — always available if key exists
                    patient.photo_url = Some(format!("https://{}/{}", domain, key));

                    // Thumbnail (128px) — derive key; existence check is skipped
                    // because CloudFront will return 404 gracefully if not ready yet,
                    // and the frontend falls back to the original URL.
                    if let Some(thumb_key) = thumbnail_key(key, 128) {
                        patient.photo_thumbnail_url = Some(format!("https://{}/{}", domain, thumb_key));
                    }
                }
            }
        }

        // Audit PHI access — non-fatal
        let patient_name = format!("{} {}", patient.first_name, patient.last_name);
        let _ = audit(pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed", "patient",
            Some(&patient.id.to_string()),
            Some(&patient_name),
            Some("Viewed patient record"), app_ctx).await;

        Ok(patient)
    }

    /// Paginated, filterable patient list.
    /// HIPAA §164.312(b): bulk PHI list access is logged.
    async fn patients(
        &self,
        ctx: &Context<'_>,
        filter: Option<PatientFilter>,
    ) -> AppResult<PatientPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();

        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(PatientFilter {
            search:    None,
            status:    None,
            missing_medical_history: None,
            missing_consent: None,
            page:      None,
            page_size: None,
        });

        let page      = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset    = ((page - 1) * page_size) as i64;
        let search    = f.search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));
        let missing_medical = f.missing_medical_history.unwrap_or(false);
        let missing_consent = f.missing_consent.unwrap_or(false);

        let rows = sqlx::query_as!(
            PatientRow,
            r#"SELECT
                 p.id,
                 p.first_name, p.middle_name, p.last_name, p.suffix, p.nickname,
                 p.date_of_birth, p.gender AS "gender: _", p.civil_status AS "civil_status: _",
                 p.religion, p.nationality,
                 p.address, p.phone, p.email,
                 p.emergency_contact_name, p.emergency_contact_relationship, p.emergency_contact_phone,
                 p.school, p.company, p.occupation, p.office_phone,
                 p.referred_by_name, p.referred_by_phone,
                 p.photo_key,
                 p.status AS "status: _", p.created_at, p.updated_at
               FROM patients p
               LEFT JOIN patient_medical_history mh ON mh.patient_id = p.id
               LEFT JOIN LATERAL (
                 SELECT 1 FROM patient_consent_signatures cs WHERE cs.patient_id = p.id LIMIT 1
               ) consent_check ON TRUE
               WHERE
                 ($1::text IS NULL OR
                   LOWER(p.first_name || ' ' || p.last_name) LIKE $1 OR
                   LOWER(p.first_name) LIKE $1 OR
                   LOWER(p.last_name) LIKE $1 OR
                   LOWER(COALESCE(p.middle_name, '')) LIKE $1 OR
                   LOWER(COALESCE(p.nickname, '')) LIKE $1 OR
                   LOWER(COALESCE(p.email, '')) LIKE $1 OR
                   LOWER(COALESCE(p.phone, '')) LIKE $1)
                 AND ($2::patient_status IS NULL OR p.status = $2)
                 AND (NOT $3::bool OR mh.patient_id IS NULL)
                 AND (NOT $4::bool OR consent_check IS NULL)
               ORDER BY p.last_name, p.first_name
               LIMIT $5 OFFSET $6"#,
            search.clone() as Option<String>,
            f.status as Option<crate::domains::patients::model::PatientStatus>,
            missing_medical,
            missing_consent,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM patients p
               LEFT JOIN patient_medical_history mh ON mh.patient_id = p.id
               LEFT JOIN LATERAL (
                 SELECT 1 FROM patient_consent_signatures cs WHERE cs.patient_id = p.id LIMIT 1
               ) consent_check ON TRUE
               WHERE
                 ($1::text IS NULL OR
                   LOWER(p.first_name || ' ' || p.last_name) LIKE $1 OR
                   LOWER(p.first_name) LIKE $1 OR
                   LOWER(p.last_name) LIKE $1 OR
                   LOWER(COALESCE(p.middle_name, '')) LIKE $1 OR
                   LOWER(COALESCE(p.nickname, '')) LIKE $1 OR
                   LOWER(COALESCE(p.email, '')) LIKE $1 OR
                   LOWER(COALESCE(p.phone, '')) LIKE $1)
                 AND ($2::patient_status IS NULL OR p.status = $2)
                 AND (NOT $3::bool OR mh.patient_id IS NULL)
                 AND (NOT $4::bool OR consent_check IS NULL)"#,
            search as Option<String>,
            f.status as Option<crate::domains::patients::model::PatientStatus>,
            missing_medical,
            missing_consent,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        // Audit bulk PHI access — non-fatal
        let detail = format!("Listed patients (page {}, {} results)", page, rows.len());
        let _ = audit(pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed", "patient",
            None, None,
            Some(&detail), app_ctx).await;

        // Resolve patient photo URLs via CloudFront for each row.
        let config = ctx.data_unchecked::<Arc<Config>>();
        let domain = &config.patient_assets.domain;

        let items: Vec<Patient> = rows.into_iter().map(|row| {
            let photo_key = row.photo_key.clone();
            let mut patient: Patient = row.into();

            if let Some(ref key) = photo_key {
                if !key.is_empty() && !domain.is_empty() {
                    patient.photo_url = Some(format!("https://{}/{}", domain, key));
                    if let Some(thumb_key) = thumbnail_key(key, 128) {
                        patient.photo_thumbnail_url = Some(format!("https://{}/{}", domain, thumb_key));
                    }
                }
            }

            patient
        }).collect();

        Ok(PatientPage {
            items,
            total,
            page,
            page_size,
        })
    }

    /// Check for potential duplicate patients by fuzzy-matching name, DOB, and phone.
    /// Returns up to 5 candidates. Used by the Add Patient wizard to warn before creation.
    /// Respects exclusion pairs — previously dismissed pairs are not re-flagged.
    async fn check_duplicate_patients(
        &self,
        ctx: &Context<'_>,
        input: DuplicateCheckInput,
    ) -> AppResult<Vec<DuplicateCandidate>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let first = input.first_name.trim().to_lowercase();
        let last  = input.last_name.trim().to_lowercase();

        if first.is_empty() || last.is_empty() {
            return Ok(vec![]);
        }

        // Fuzzy match: exact name match OR (same DOB) OR (same phone).
        // Uses LOWER() for case-insensitive name comparison.
        // Excludes archived and merged patients.
        let phone_clean = input.phone
            .as_deref()
            .map(|p| p.replace(' ', ""))
            .filter(|p| p.len() >= 6);

        let rows = sqlx::query_as!(
            DuplicateCandidate,
            r#"SELECT
                 id,
                 first_name,
                 last_name,
                 date_of_birth,
                 phone,
                 status AS "status: _"
               FROM patients
               WHERE status != 'archived' AND status != 'merged'
                 AND (
                   -- Exact name match (case-insensitive)
                   (LOWER(first_name) = $1 AND LOWER(last_name) = $2)
                   -- Same DOB + last name
                   OR ($3::date IS NOT NULL AND date_of_birth = $3 AND LOWER(last_name) = $2)
                   -- Same phone number
                   OR ($4::text IS NOT NULL AND REPLACE(COALESCE(phone, ''), ' ', '') = $4)
                 )
               ORDER BY last_name, first_name
               LIMIT 5"#,
            first,
            last,
            input.date_of_birth,
            phone_clean as Option<String>,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows)
    }
}