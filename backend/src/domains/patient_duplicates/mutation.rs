use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::MergePatientInput;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct PatientDuplicateMutation;

#[Object]
impl PatientDuplicateMutation {
    /// Mark a duplicate candidate as "not duplicate".
    /// Creates an exclusion pair so the same pair is never re-flagged.
    async fn mark_not_duplicate(
        &self,
        ctx: &Context<'_>,
        candidate_id: Uuid,
        reason: Option<String>,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_role_checked(pool, "admin").await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::BadRequest("Invalid user ID".into()).extend())?;

        // Fetch the candidate
        let candidate = sqlx::query!(
            r#"SELECT source_patient_id, matched_patient_id, status::text AS "status!"
               FROM patient_duplicate_candidates WHERE id = $1"#,
            candidate_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Candidate {} not found", candidate_id)).extend())?;

        if candidate.status != "pending" {
            return Err(AppError::BadRequest(
                format!("Candidate is already resolved (status: {})", candidate.status)
            ).extend());
        }

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Update candidate status
        sqlx::query!(
            r#"UPDATE patient_duplicate_candidates
               SET status = 'not_duplicate'::duplicate_candidate_status,
                   reviewed_by = $1, reviewed_at = NOW()
               WHERE id = $2"#,
            user_id,
            candidate_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Create exclusion pair (normalized order: low < high)
        let (low, high) = if candidate.source_patient_id < candidate.matched_patient_id {
            (candidate.source_patient_id, candidate.matched_patient_id)
        } else {
            (candidate.matched_patient_id, candidate.source_patient_id)
        };

        sqlx::query!(
            r#"INSERT INTO patient_duplicate_exclusions (id, patient_id_low, patient_id_high, reason, created_by)
               VALUES ($1, $2, $3, $4, $5)
               ON CONFLICT (patient_id_low, patient_id_high) DO NOTHING"#,
            Uuid::new_v4(),
            low,
            high,
            reason.as_deref(),
            user_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Clear suspected_duplicate flag if no more pending candidates
        for pid in [candidate.source_patient_id, candidate.matched_patient_id] {
            let pending_count: i64 = sqlx::query_scalar!(
                r#"SELECT COUNT(*) FROM patient_duplicate_candidates
                   WHERE (source_patient_id = $1 OR matched_patient_id = $1)
                     AND status = 'pending'::duplicate_candidate_status
                     AND id != $2"#,
                pid,
                candidate_id,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?
            .unwrap_or(0);

            if pending_count == 0 {
                sqlx::query!(
                    "UPDATE patients SET suspected_duplicate = FALSE WHERE id = $1",
                    pid,
                )
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)
                .gql()?;
            }
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Audit — non-fatal
        let _ = audit(
            pool, Some(user_id), Some(&claims.name),
            "updated", "patient_duplicate_candidate",
            Some(&candidate_id.to_string()), None,
            Some("Marked as not duplicate"),
        ).await;

        Ok(true)
    }

    /// Merge two patients: reassign all related records from source to target,
    /// mark source as merged, and record the merge history.
    /// Requires admin role. This is an irreversible operation.
    async fn merge_patients(
        &self,
        ctx: &Context<'_>,
        input: MergePatientInput,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_role_checked(pool, "admin").await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::BadRequest("Invalid user ID".into()).extend())?;

        // Validate: source and target must be different
        if input.source_patient_id == input.target_patient_id {
            return Err(AppError::BadRequest("Source and target patient must be different".into()).extend());
        }

        // Validate: candidate exists and is pending or confirmed_duplicate
        let candidate = sqlx::query!(
            r#"SELECT status::text AS "status!" FROM patient_duplicate_candidates WHERE id = $1"#,
            input.candidate_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Candidate {} not found", input.candidate_id)).extend())?;

        if candidate.status != "pending" && candidate.status != "confirmed_duplicate" {
            return Err(AppError::BadRequest(
                format!("Candidate cannot be merged (status: {})", candidate.status)
            ).extend());
        }

        // Validate: source patient exists and is not already merged
        let source = sqlx::query!(
            r#"SELECT id, first_name, last_name, status::text AS "status!",
                      middle_name, suffix, nickname, date_of_birth,
                      gender::text AS "gender_text", civil_status::text AS "civil_status_text",
                      religion, nationality, address, phone, email,
                      emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
                      school, company, occupation, office_phone,
                      referred_by_name, referred_by_phone, photo_key
               FROM patients WHERE id = $1"#,
            input.source_patient_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Source patient not found".into()).extend())?;

        if source.status == "merged" {
            return Err(AppError::BadRequest("Source patient is already merged".into()).extend());
        }

        // Validate: target patient exists and is not merged
        let target = sqlx::query!(
            r#"SELECT id, status::text AS "status!" FROM patients WHERE id = $1"#,
            input.target_patient_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Target patient not found".into()).extend())?;

        if target.status == "merged" {
            return Err(AppError::BadRequest("Target patient is already merged".into()).extend());
        }

        // Build snapshot of source patient before merge
        let snapshot = serde_json::json!({
            "id": source.id,
            "first_name": source.first_name,
            "last_name": source.last_name,
            "middle_name": source.middle_name,
            "suffix": source.suffix,
            "nickname": source.nickname,
            "date_of_birth": source.date_of_birth,
            "gender": source.gender_text,
            "civil_status": source.civil_status_text,
            "religion": source.religion,
            "nationality": source.nationality,
            "address": source.address,
            "phone": source.phone,
            "email": source.email,
            "emergency_contact_name": source.emergency_contact_name,
            "emergency_contact_relationship": source.emergency_contact_relationship,
            "emergency_contact_phone": source.emergency_contact_phone,
            "school": source.school,
            "company": source.company,
            "occupation": source.occupation,
            "office_phone": source.office_phone,
            "referred_by_name": source.referred_by_name,
            "referred_by_phone": source.referred_by_phone,
            "photo_key": source.photo_key,
            "status": source.status,
        });

        let src = input.source_patient_id;
        let tgt = input.target_patient_id;

        // ── Begin merge transaction ──────────────────────────────────────────
        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // 1. Reassign appointments
        sqlx::query!(
            "UPDATE appointments SET patient_id = $1 WHERE patient_id = $2",
            tgt, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 2. Reassign treatment records
        sqlx::query!(
            "UPDATE treatment_records SET patient_id = $1 WHERE patient_id = $2",
            tgt, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 3. Reassign invoices
        sqlx::query!(
            "UPDATE invoices SET patient_id = $1 WHERE patient_id = $2",
            tgt, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 4. Reassign patient attachments
        sqlx::query!(
            "UPDATE patient_attachments SET patient_id = $1 WHERE patient_id = $2",
            tgt, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 5. Reassign patient notes
        sqlx::query!(
            "UPDATE patient_notes SET patient_id = $1 WHERE patient_id = $2",
            tgt, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 6. Reassign consent signatures
        //    Use ON CONFLICT DO NOTHING to avoid unique constraint violations
        //    (target may already have signatures for the same statements)
        sqlx::query!(
            r#"UPDATE patient_consent_signatures SET patient_id = $1
               WHERE patient_id = $2
                 AND NOT EXISTS (
                   SELECT 1 FROM patient_consent_signatures pcs
                   WHERE pcs.patient_id = $1
                     AND pcs.statement_id = patient_consent_signatures.statement_id
                     AND pcs.signer_role = patient_consent_signatures.signer_role
                 )"#,
            tgt, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 7. Handle 1:1 clinical records — only move if target doesn't have one
        //    Medical history
        let target_has_mh: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patient_medical_history WHERE patient_id = $1)",
            tgt,
        ).fetch_one(&mut *tx).await.map_err(AppError::Database).gql()?.unwrap_or(false);

        if !target_has_mh {
            sqlx::query!(
                "UPDATE patient_medical_history SET patient_id = $1 WHERE patient_id = $2",
                tgt, src,
            ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        // If target already has medical history, source's is preserved in the snapshot

        //    Dental history
        let target_has_dh: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patient_dental_history WHERE patient_id = $1)",
            tgt,
        ).fetch_one(&mut *tx).await.map_err(AppError::Database).gql()?.unwrap_or(false);

        if !target_has_dh {
            sqlx::query!(
                "UPDATE patient_dental_history SET patient_id = $1 WHERE patient_id = $2",
                tgt, src,
            ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        //    Dental chart
        let target_has_dc: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patient_dental_chart WHERE patient_id = $1)",
            tgt,
        ).fetch_one(&mut *tx).await.map_err(AppError::Database).gql()?.unwrap_or(false);

        if !target_has_dc {
            sqlx::query!(
                "UPDATE patient_dental_chart SET patient_id = $1 WHERE patient_id = $2",
                tgt, src,
            ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        // 8. Mark source patient as merged
        sqlx::query!(
            r#"UPDATE patients SET
                 status = 'merged'::patient_status,
                 record_status = 'merged',
                 suspected_duplicate = FALSE,
                 merged_into_patient_id = $1,
                 merged_at = NOW(),
                 merged_by = $2
               WHERE id = $3"#,
            tgt, user_id, src,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 9. Write merge history
        sqlx::query!(
            r#"INSERT INTO patient_merge_history
               (id, source_patient_id, target_patient_id, merged_by, merge_reason, snapshot_before_merge)
               VALUES ($1, $2, $3, $4, $5, $6)"#,
            Uuid::new_v4(),
            src, tgt, user_id,
            input.merge_reason.as_deref(),
            snapshot,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 10. Update candidate status to merged
        sqlx::query!(
            r#"UPDATE patient_duplicate_candidates
               SET status = 'merged'::duplicate_candidate_status,
                   reviewed_by = $1, reviewed_at = NOW()
               WHERE id = $2"#,
            user_id,
            input.candidate_id,
        ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

        // 11. Clear suspected_duplicate on target if no more pending candidates
        let target_pending: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM patient_duplicate_candidates
               WHERE (source_patient_id = $1 OR matched_patient_id = $1)
                 AND status = 'pending'::duplicate_candidate_status"#,
            tgt,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        if target_pending == 0 {
            sqlx::query!(
                "UPDATE patients SET suspected_duplicate = FALSE WHERE id = $1",
                tgt,
            ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Audit — non-fatal
        let source_name = format!("{} {}", source.first_name, source.last_name);
        let detail = format!(
            "Merged patient {} ({}) into target {}",
            src, source_name, tgt
        );
        let _ = audit(
            pool, Some(user_id), Some(&claims.name),
            "updated", "patient_merge",
            Some(&src.to_string()), Some(&source_name),
            Some(&detail),
        ).await;

        Ok(true)
    }

    /// Ignore a duplicate candidate (dismiss without creating an exclusion pair).
    async fn ignore_duplicate_candidate(
        &self,
        ctx: &Context<'_>,
        candidate_id: Uuid,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_role_checked(pool, "admin").await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::BadRequest("Invalid user ID".into()).extend())?;

        let result = sqlx::query!(
            r#"UPDATE patient_duplicate_candidates
               SET status = 'ignored'::duplicate_candidate_status,
                   reviewed_by = $1, reviewed_at = NOW()
               WHERE id = $2 AND status = 'pending'::duplicate_candidate_status"#,
            user_id,
            candidate_id,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound(
                "Candidate not found or already resolved".into()
            ).extend());
        }

        // Audit — non-fatal
        let _ = audit(
            pool, Some(user_id), Some(&claims.name),
            "updated", "patient_duplicate_candidate",
            Some(&candidate_id.to_string()), None,
            Some("Ignored duplicate candidate"),
        ).await;

        Ok(true)
    }
}
