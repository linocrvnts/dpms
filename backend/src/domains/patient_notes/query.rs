use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{PatientNote, PatientNoteRow};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct PatientNoteQuery;

#[Object]
impl PatientNoteQuery {
    /// List all non-deleted notes for a patient, newest first.
    ///
    /// PHI — requires revocation-checked auth and writes an audit log.
    /// Returns an empty list when the patient has no notes.
    async fn patient_notes(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Vec<PatientNote>> {
        // 1. PHI auth
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx
            .require_auth_checked(pool)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // 2. Query notes with creator/updater names via LEFT JOIN
        let rows = sqlx::query_as_unchecked!(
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
               WHERE pn.patient_id = $1
                 AND pn.deleted_at IS NULL
               ORDER BY pn.created_at DESC"#,
            patient_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let notes: Vec<PatientNote> = rows.into_iter().map(Into::into).collect();

        // 3. Audit log — non-fatal
        let user_id = Uuid::parse_str(&claims.sub).ok();
        let patient_name = sqlx::query_scalar!(
            "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
            patient_id
        ).fetch_optional(pool).await.ok().flatten().flatten()
         .unwrap_or_else(|| patient_id.to_string());
        let detail = format!("Listed {} notes", notes.len());
        let _ = audit(
            pool,
            user_id,
            Some(&claims.name),
            "accessed",
            "patient_note",
            Some(&patient_id.to_string()),
            Some(&patient_name),
            Some(&detail),
            app_ctx,
        )
        .await;

        Ok(notes)
    }
}
