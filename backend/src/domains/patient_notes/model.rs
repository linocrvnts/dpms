use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::AppError;

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct PatientNoteRow {
    pub id:           Uuid,
    pub patient_id:   Uuid,
    pub content:      String,
    pub created_by:   Option<Uuid>,
    pub updated_by:   Option<Uuid>,
    pub deleted_at:   Option<DateTime<Utc>>,
    pub created_at:   DateTime<Utc>,
    pub updated_at:   DateTime<Utc>,
    pub creator_name: Option<String>,
    pub updater_name: Option<String>,
}

// ── GraphQL output type ───────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct PatientNote {
    pub id:              Uuid,
    pub patient_id:      Uuid,
    pub content:         String,
    pub created_by:      Option<Uuid>,
    pub updated_by:      Option<Uuid>,
    pub created_by_name: Option<String>,
    pub updated_by_name: Option<String>,
    pub created_at:      DateTime<Utc>,
    pub updated_at:      DateTime<Utc>,
}

impl From<PatientNoteRow> for PatientNote {
    fn from(r: PatientNoteRow) -> Self {
        PatientNote {
            id:              r.id,
            patient_id:      r.patient_id,
            content:         r.content,
            created_by:      r.created_by,
            updated_by:      r.updated_by,
            created_by_name: r.creator_name,
            updated_by_name: r.updater_name,
            created_at:      r.created_at,
            updated_at:      r.updated_at,
        }
    }
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreatePatientNoteInput {
    pub patient_id: Uuid,
    pub content:    String,
}

#[derive(InputObject)]
pub struct UpdatePatientNoteInput {
    pub content: String,
}

// ── Validation helpers ────────────────────────────────────────────────────────

const MAX_NOTE_LENGTH: usize = 5_000;

/// Validate and normalise note content.
///
/// - Trims leading/trailing whitespace
/// - Rejects empty or whitespace-only content (BadRequest)
/// - Rejects content exceeding 5,000 characters (BadRequest)
/// - Returns the trimmed content on success
pub fn validate_note_content(content: &str) -> Result<String, AppError> {
    let trimmed = content.trim().to_string();

    if trimmed.is_empty() {
        return Err(AppError::BadRequest(
            "Note content cannot be empty".into(),
        ));
    }

    if trimmed.len() > MAX_NOTE_LENGTH {
        return Err(AppError::BadRequest(
            format!("Note content must be {} characters or fewer", MAX_NOTE_LENGTH),
        ));
    }

    Ok(trimmed)
}

/// Check whether the caller is authorised to delete a note.
///
/// Returns `true` if the caller is the note's original creator **or** the
/// caller's role is `admin` or `owner`.
pub fn can_delete_note(
    caller_id: Uuid,
    caller_role: &str,
    note_created_by: Option<Uuid>,
) -> bool {
    if caller_role == "admin" || caller_role == "owner" {
        return true;
    }

    match note_created_by {
        Some(creator_id) => creator_id == caller_id,
        None => false,
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── validate_note_content ─────────────────────────────────────────────

    #[test]
    fn valid_content_is_trimmed_and_returned() {
        let result = validate_note_content("  hello world  ");
        assert_eq!(result.unwrap(), "hello world");
    }

    #[test]
    fn empty_string_is_rejected() {
        let result = validate_note_content("");
        assert!(result.is_err());
    }

    #[test]
    fn whitespace_only_is_rejected() {
        let result = validate_note_content("   \t\n  ");
        assert!(result.is_err());
    }

    #[test]
    fn content_at_limit_is_accepted() {
        let content = "a".repeat(5_000);
        let result = validate_note_content(&content);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().len(), 5_000);
    }

    #[test]
    fn content_over_limit_is_rejected() {
        let content = "a".repeat(5_001);
        let result = validate_note_content(&content);
        assert!(result.is_err());
    }

    // ── can_delete_note ───────────────────────────────────────────────────

    #[test]
    fn creator_can_delete_own_note() {
        let user_id = Uuid::new_v4();
        assert!(can_delete_note(user_id, "staff", Some(user_id)));
    }

    #[test]
    fn non_creator_staff_cannot_delete() {
        let caller = Uuid::new_v4();
        let creator = Uuid::new_v4();
        assert!(!can_delete_note(caller, "staff", Some(creator)));
    }

    #[test]
    fn admin_can_delete_any_note() {
        let caller = Uuid::new_v4();
        let creator = Uuid::new_v4();
        assert!(can_delete_note(caller, "admin", Some(creator)));
    }

    #[test]
    fn owner_can_delete_any_note() {
        let caller = Uuid::new_v4();
        let creator = Uuid::new_v4();
        assert!(can_delete_note(caller, "owner", Some(creator)));
    }

    #[test]
    fn staff_cannot_delete_note_with_no_creator() {
        let caller = Uuid::new_v4();
        assert!(!can_delete_note(caller, "staff", None));
    }

    #[test]
    fn admin_can_delete_note_with_no_creator() {
        let caller = Uuid::new_v4();
        assert!(can_delete_note(caller, "admin", None));
    }
}
