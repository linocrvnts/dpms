use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    can_delete_note, validate_note_content, CreatePatientNoteInput, PatientNote,
    PatientNoteRow, UpdatePatientNoteInput,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PatientNoteMutation;

#[Object]
impl PatientNoteMutation {
    /// Create a new note for a patient.
    ///
    /// PHI — requires revocation-checked auth and writes an audit log.
    async fn create_patient_note(
        &self,
        ctx: &Context<'_>,
        input: CreatePatientNoteInput,
    ) -> AppResult<PatientNote> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 2. Validate content
        let content = validate_note_content(&input.content).gql()?;

        // 3. Verify patient exists and is not archived
        let patient_exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1 AND status != 'archived')",
            input.patient_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(false);

        if !patient_exists {
            // Distinguish between not-found and archived
            let exists_at_all: bool = sqlx::query_scalar!(
                "SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1)",
                input.patient_id
            )
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .unwrap_or(false);

            if exists_at_all {
                return Err(AppError::BadRequest("Patient is archived".into()).extend());
            } else {
                return Err(AppError::NotFound("Patient not found".into()).extend());
            }
        }

        // 4. Insert note
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let note_id = Uuid::new_v4();

        sqlx::query!(
            r#"INSERT INTO patient_notes (id, patient_id, content, created_by, updated_by)
               VALUES ($1, $2, $3, $4, $5)"#,
            note_id,
            input.patient_id,
            content,
            user_id,
            user_id,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // 5. Re-fetch with JOINs for names
        let row = sqlx::query_as_unchecked!(
            PatientNoteRow,
            r#"SELECT
                 pn.id, pn.patient_id, pn.content,
                 pn.created_by, pn.updated_by,
                 pn.deleted_at, pn.created_at, pn.updated_at,
                 uc.first_name || ' ' || uc.last_name AS creator_name,
                 uu.first_name || ' ' || uu.last_name AS updater_name
               FROM patient_notes pn
               LEFT JOIN users uc ON pn.created_by = uc.id
               LEFT JOIN users uu ON pn.updated_by = uu.id
               WHERE pn.id = $1"#,
            note_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let note: PatientNote = row.into();

        // 6. Audit log — non-fatal
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            input.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten()
         .unwrap_or_else(|| input.patient_id.to_string());
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "created",
            "patient_note",
            Some(&note_id.to_string()),
            Some(&patient_name),
            Some("Note created"),
            app_ctx,
        )
        .await;

        Ok(note)
    }

    /// Update the content of an existing patient note.
    ///
    /// Preserves the original `created_by` and `created_at`.
    /// PHI — requires revocation-checked auth and writes an audit log.
    async fn update_patient_note(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdatePatientNoteInput,
    ) -> AppResult<PatientNote> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 2. Validate content
        let content = validate_note_content(&input.content).gql()?;

        // 3. Update note (only content, updated_by, updated_at)
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let rows_affected = sqlx::query!(
            r#"UPDATE patient_notes
               SET content = $1, updated_by = $2, updated_at = NOW()
               WHERE id = $3 AND deleted_at IS NULL"#,
            content,
            user_id,
            id,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .rows_affected();

        if rows_affected == 0 {
            return Err(AppError::NotFound("Note not found".into()).extend());
        }

        // 4. Re-fetch with JOINs for names
        let row = sqlx::query_as_unchecked!(
            PatientNoteRow,
            r#"SELECT
                 pn.id, pn.patient_id, pn.content,
                 pn.created_by, pn.updated_by,
                 pn.deleted_at, pn.created_at, pn.updated_at,
                 uc.first_name || ' ' || uc.last_name AS creator_name,
                 uu.first_name || ' ' || uu.last_name AS updater_name
               FROM patient_notes pn
               LEFT JOIN users uc ON pn.created_by = uc.id
               LEFT JOIN users uu ON pn.updated_by = uu.id
               WHERE pn.id = $1"#,
            id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let note: PatientNote = row.into();

        // 5. Audit log — non-fatal
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            note.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten()
         .unwrap_or_else(|| note.patient_id.to_string());
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "updated",
            "patient_note",
            Some(&id.to_string()),
            Some(&patient_name),
            Some("Note updated"),
            app_ctx,
        )
        .await;

        Ok(note)
    }

    /// Soft-delete a patient note.
    ///
    /// Only the note creator or an admin/owner can delete.
    /// PHI — requires revocation-checked auth and writes an audit log.
    async fn delete_patient_note(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
    ) -> AppResult<bool> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let caller_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid token subject".into()).extend())?;

        // 2. Fetch note to check created_by and existence
        let note_row = sqlx::query!(
            r#"SELECT created_by, patient_id
               FROM patient_notes
               WHERE id = $1 AND deleted_at IS NULL"#,
            id,
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let note_row = note_row
            .ok_or_else(|| AppError::NotFound("Note not found".into()).extend())?;

        // 3. Authorization check
        if !can_delete_note(caller_id, &claims.role, note_row.created_by) {
            return Err(AppError::Forbidden(
                "Only the note creator or an admin/owner can delete this note".into(),
            )
            .extend());
        }

        // 4. Soft-delete
        sqlx::query!(
            r#"UPDATE patient_notes
               SET deleted_at = NOW()
               WHERE id = $1 AND deleted_at IS NULL"#,
            id,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // 5. Audit log — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            note_row.patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten()
         .unwrap_or_else(|| note_row.patient_id.to_string());
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "deleted",
            "patient_note",
            Some(&id.to_string()),
            Some(&patient_name),
            Some("Note deleted"),
            app_ctx,
        )
        .await;

        Ok(true)
    }
}
