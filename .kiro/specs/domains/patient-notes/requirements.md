# Requirements — Patient Notes

## Introduction

Free-text notes attached to a patient record, displayed as a new tab in the patient edit view. Notes are plain-text, quick-entry clinical or administrative annotations — no rich text, no pinning, no priority. The feature follows the same PHI access, audit logging, and soft-delete patterns established by patient attachments.

## Glossary

- **Notes_Tab**: The "Notes" tab in the patient edit view, appearing after the Attachments tab as the last sidebar item
- **Patient_Note**: A single free-text note record linked to a patient, with audit fields tracking creation and last edit
- **Note_Creator**: The authenticated user who originally created a specific patient note
- **System**: The GC Dental System backend (Rust + async-graphql + PostgreSQL)
- **Frontend**: The GC Dental System frontend (Vue 3.5 + Pinia + Tabler 1.4.0)
- **Authenticated_User**: Any user with a valid, non-revoked JWT token
- **Admin_Or_Owner**: A user whose role is `admin` or `owner`

## Requirements

### Requirement 1: Create Patient Note

**User Story:** As a staff member, I want to add a free-text note to a patient's record, so that I can document observations, reminders, or follow-up items.

#### Acceptance Criteria

1. WHEN `createPatientNote` is called with a valid patient ID and note content, THE System SHALL create a new patient note record linked to that patient
2. WHEN `createPatientNote` is called, THE System SHALL use `require_auth_checked` to validate the caller's authentication and revocation status
3. WHEN `createPatientNote` is called, THE System SHALL set `created_by` and `updated_by` to the authenticated user's ID, and `created_at` and `updated_at` to the current timestamp
4. WHEN `createPatientNote` is called with content exceeding 5,000 characters, THE System SHALL return BadRequest
5. WHEN `createPatientNote` is called with empty or whitespace-only content, THE System SHALL return BadRequest
6. WHEN `createPatientNote` is called for a patient that does not exist, THE System SHALL return NotFound
7. WHEN `createPatientNote` is called for a patient with status `archived`, THE System SHALL return BadRequest
8. WHEN `createPatientNote` succeeds, THE System SHALL write an audit log entry with action `created` and resource type `patient_note`
9. WHEN `createPatientNote` succeeds, THE System SHALL return the full note object including resolved creator and updater names

### Requirement 2: Update Patient Note

**User Story:** As a staff member, I want to edit an existing note on a patient's record, so that I can correct or add information.

#### Acceptance Criteria

1. WHEN `updatePatientNote` is called with a valid note ID and new content, THE System SHALL update the note's content, `updated_by`, and `updated_at` fields
2. WHEN `updatePatientNote` is called, THE System SHALL use `require_auth_checked` to validate the caller's authentication and revocation status
3. WHEN `updatePatientNote` is called, THE System SHALL set `updated_by` to the authenticated user's ID and `updated_at` to the current timestamp
4. THE System SHALL preserve the original `created_by` and `created_at` values when a note is updated
5. WHEN `updatePatientNote` is called with content exceeding 5,000 characters, THE System SHALL return BadRequest
6. WHEN `updatePatientNote` is called with empty or whitespace-only content, THE System SHALL return BadRequest
7. WHEN `updatePatientNote` is called with a non-existent or soft-deleted note ID, THE System SHALL return NotFound
8. WHEN `updatePatientNote` succeeds, THE System SHALL write an audit log entry with action `updated` and resource type `patient_note`
9. WHEN `updatePatientNote` succeeds, THE System SHALL return the full updated note object including resolved creator and updater names

### Requirement 3: Delete Patient Note

**User Story:** As a staff member, I want to delete a note I created, so that I can remove entries that are no longer relevant.

#### Acceptance Criteria

1. WHEN `deletePatientNote` is called by the Note_Creator, THE System SHALL soft-delete the note by setting `deleted_at` to the current timestamp
2. WHEN `deletePatientNote` is called by an Admin_Or_Owner, THE System SHALL soft-delete the note regardless of who created it
3. WHEN `deletePatientNote` is called by a user who is neither the Note_Creator nor an Admin_Or_Owner, THE System SHALL return Forbidden
4. WHEN `deletePatientNote` is called, THE System SHALL use `require_auth_checked` to validate the caller's authentication and revocation status
5. WHEN `deletePatientNote` is called with a non-existent or already soft-deleted note ID, THE System SHALL return NotFound
6. WHEN `deletePatientNote` succeeds, THE System SHALL write an audit log entry with action `deleted` and resource type `patient_note`
7. THE System SHALL retain soft-deleted note records in the database for audit purposes

### Requirement 4: List Patient Notes

**User Story:** As a staff member, I want to view all notes for a patient, so that I can review the history of observations and annotations.

#### Acceptance Criteria

1. WHEN `patientNotes` is queried with a patient ID, THE System SHALL return all non-deleted notes for that patient ordered by `created_at` descending (newest first)
2. WHEN `patientNotes` is queried, THE System SHALL use `require_auth_checked` to validate the caller's authentication and revocation status
3. WHEN `patientNotes` is queried, THE System SHALL write an audit log entry with action `accessed` and resource type `patient_note`
4. THE System SHALL return each note with resolved `created_by_name` and `updated_by_name` from the users table
5. WHEN `patientNotes` is queried for a patient with no notes, THE System SHALL return an empty list

### Requirement 5: Notes Tab in Patient Edit View

**User Story:** As a staff member, I want to see a Notes tab in the patient edit view, so that I can quickly access and manage patient notes.

#### Acceptance Criteria

1. THE Frontend SHALL display a "Notes" tab in the patient edit sidebar after the "Attachments" tab, as the last tab in the list
2. THE Frontend SHALL display a count badge next to the "Notes" tab label showing the number of non-deleted notes for the patient, using the same badge pattern as Treatment Records and Attachments
3. WHEN the count is zero, THE Frontend SHALL hide the count badge
4. THE Frontend SHALL use the `ti-notes` icon for the Notes tab

### Requirement 6: Notes Tab Content — Display

**User Story:** As a staff member, I want to see all notes for a patient in a clear layout, so that I can quickly scan the history.

#### Acceptance Criteria

1. THE Frontend SHALL display notes in a card-based layout, with each note showing: content, creator name, creation date, last editor name (if different from creator), and last edit date
2. WHEN notes are loading, THE Frontend SHALL display a loading spinner with the text "Loading notes…"
3. WHEN the patient has no notes, THE Frontend SHALL display an empty state with the text "No notes yet."
4. THE Frontend SHALL display notes ordered by creation date descending (newest first)

### Requirement 7: Notes Tab Content — Create

**User Story:** As a staff member, I want to add a new note directly from the Notes tab, so that I can quickly document information.

#### Acceptance Criteria

1. THE Frontend SHALL provide an "Add Note" button that reveals an inline text area for entering a new note
2. THE Frontend SHALL enforce a 5,000-character limit on the note input with a visible character counter
3. THE Frontend SHALL disable the save button when the text area is empty or contains only whitespace
4. WHEN the user saves a new note, THE Frontend SHALL call `createPatientNote` and prepend the new note to the list on success
5. WHEN the save fails, THE Frontend SHALL display the error message in a dismissible alert

### Requirement 8: Notes Tab Content — Edit

**User Story:** As a staff member, I want to edit an existing note inline, so that I can correct or update information without leaving the context.

#### Acceptance Criteria

1. THE Frontend SHALL provide an edit action on each note that switches the note content to an editable text area (inline editing)
2. THE Frontend SHALL enforce the same 5,000-character limit and character counter during editing
3. THE Frontend SHALL disable the save button when the edited content is empty or contains only whitespace
4. THE Frontend SHALL provide a cancel action that discards changes and returns to the read-only view
5. WHEN the user saves an edit, THE Frontend SHALL call `updatePatientNote` and update the note in the list on success

### Requirement 9: Notes Tab Content — Delete

**User Story:** As a staff member, I want to delete a note with a confirmation step, so that I do not accidentally remove information.

#### Acceptance Criteria

1. THE Frontend SHALL provide a delete action on each note
2. WHEN the user clicks delete, THE Frontend SHALL display a confirmation modal using `AppModal` with the text "Are you sure you want to delete this note?"
3. WHEN the user confirms deletion, THE Frontend SHALL call `deletePatientNote` and remove the note from the list on success
4. THE Frontend SHALL show the delete action only to the Note_Creator and Admin_Or_Owner users
5. IF `deletePatientNote` returns Forbidden, THEN THE Frontend SHALL display an error message in a dismissible alert

### Requirement 10: Notes Tab — Not in Add Wizard

**User Story:** As a product owner, I want notes to be available only after a patient is created, so that the add wizard stays focused on onboarding data.

#### Acceptance Criteria

1. THE Frontend SHALL exclude the Notes tab from the patient add wizard
2. THE Frontend SHALL display the Notes tab only in the patient edit view

