# Implementation Plan: Patient Notes

## Overview

Add a free-text notes feature to patient records. This involves a new `patient_notes` database table, a backend domain module (`patient_notes`) with CRUD resolvers following the standard 4-file pattern, and a frontend `PatientNotes.vue` component integrated as the last tab in the patient edit view. The implementation follows the same PHI auth, audit logging, and soft-delete patterns established by patient attachments.

## Tasks

- [x] 1. Database migration — create `patient_notes` table
  - Add the `patient_notes` table to `backend/migrations/20240419000001_initial_schema.sql`
  - Columns: `id UUID PK`, `patient_id UUID NOT NULL REFERENCES patients(id) ON DELETE CASCADE`, `content TEXT NOT NULL`, `created_by UUID REFERENCES users(id) ON DELETE SET NULL`, `updated_by UUID REFERENCES users(id) ON DELETE SET NULL`, `deleted_at TIMESTAMPTZ`, `created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`, `updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`
  - Create partial index `idx_patient_notes_patient` on `(patient_id) WHERE deleted_at IS NULL`
  - Create partial index `idx_patient_notes_created` on `(created_at DESC) WHERE deleted_at IS NULL`
  - Create trigger `trg_patient_notes_updated_at` reusing `set_updated_at()` function
  - Run `./migrate.sh` to apply
  - _Requirements: 1.1, 1.3, 3.1, 3.7_

- [x] 2. Backend domain module — model, query, and mutation resolvers
  - [x] 2.1 Create `backend/src/domains/patient_notes/model.rs` with types and validation
    - Define `PatientNoteRow` (`FromRow`): `id`, `patient_id`, `content`, `created_by`, `updated_by`, `deleted_at`, `created_at`, `updated_at`, `creator_name`, `updater_name`
    - Define `PatientNote` (`SimpleObject`): same fields minus `deleted_at`, with `created_by_name` and `updated_by_name`
    - Implement `From<PatientNoteRow> for PatientNote` conversion
    - Define `CreatePatientNoteInput` (`InputObject`): `patient_id: Uuid`, `content: String`
    - Define `UpdatePatientNoteInput` (`InputObject`): `content: String`
    - Implement `validate_note_content(content: &str) -> Result<String, AppError>` — trims whitespace, rejects empty/whitespace-only (BadRequest), rejects > 5,000 chars (BadRequest), returns trimmed content
    - Implement `can_delete_note(caller_id: Uuid, caller_role: &str, note_created_by: Option<Uuid>) -> bool` — returns true if caller is creator OR role is admin/owner
    - _Requirements: 1.1, 1.4, 1.5, 1.9, 2.1, 2.5, 2.6, 3.1, 3.2, 3.3_

  - [x] 2.2 Create `backend/src/domains/patient_notes/query.rs` with `patientNotes` resolver
    - Implement `PatientNoteQuery` struct with `#[Object]` impl
    - `patient_notes(ctx, patient_id: Uuid) -> AppResult<Vec<PatientNote>>` resolver
    - Use `require_auth_checked(pool)` for PHI auth
    - LEFT JOIN `users` twice (creator, updater) to resolve names
    - Filter `deleted_at IS NULL`, order by `created_at DESC`
    - Write audit log with action `accessed`, resource type `patient_note`
    - Return empty vec for patients with no notes
    - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.5_

  - [x] 2.3 Create `backend/src/domains/patient_notes/mutation.rs` with create, update, delete resolvers
    - Implement `PatientNoteMutation` struct with `#[Object]` impl
    - `create_patient_note(ctx, input: CreatePatientNoteInput) -> AppResult<PatientNote>`:
      - `require_auth_checked(pool)`, validate content via `validate_note_content`, verify patient exists and is not archived, INSERT with `created_by`/`updated_by` set to caller, re-fetch with JOIN for names, audit log action `created`
    - `update_patient_note(ctx, id: Uuid, input: UpdatePatientNoteInput) -> AppResult<PatientNote>`:
      - `require_auth_checked(pool)`, validate content, UPDATE only `content`, `updated_by`, `updated_at` (preserving `created_by`/`created_at`), verify note exists and is not soft-deleted (NotFound), re-fetch with JOIN, audit log action `updated`
    - `delete_patient_note(ctx, id: Uuid) -> AppResult<bool>`:
      - `require_auth_checked(pool)`, fetch note to check `created_by`, use `can_delete_note` for authorization (Forbidden if denied), SET `deleted_at = NOW()` (soft-delete), verify note exists and is not already deleted (NotFound), audit log action `deleted`
    - _Requirements: 1.1–1.9, 2.1–2.9, 3.1–3.7_

  - [x] 2.4 Create `backend/src/domains/patient_notes/mod.rs` with re-exports
    - Declare `pub mod model;`, `mod query;`, `mod mutation;`
    - Re-export `pub use mutation::PatientNoteMutation;` and `pub use query::PatientNoteQuery;`
    - Follow the same pattern as `domains/uploads/mod.rs`
    - _Requirements: 1.1, 2.1, 3.1, 4.1_

- [x] 3. Backend wiring — register domain in schema
  - [x] 3.1 Add `pub mod patient_notes;` to `backend/src/domains/mod.rs`
    - Insert alphabetically among existing domain modules
    - _Requirements: 1.1_

  - [x] 3.2 Wire `PatientNoteQuery` and `PatientNoteMutation` into `backend/src/schema.rs`
    - Add `patient_notes::{PatientNoteMutation, PatientNoteQuery}` to the imports
    - Add `PatientNoteQuery` to the `QueryRoot` merged object tuple
    - Add `PatientNoteMutation` to the `MutationRoot` merged object tuple
    - _Requirements: 1.1, 2.1, 3.1, 4.1_

- [x] 4. Checkpoint — backend verification
  - Run `cargo check` in `backend/` to verify the backend compiles without errors
  - Ensure all tests pass, ask the user if questions arise.

- [x] 5. Frontend — PatientNotes.vue component
  - Create `frontend/src/components/patients/PatientNotes.vue`
  - Props: `patientId: String` (required)
  - Card layout with header "Notes" and "Add Note" button
  - GraphQL queries: `patientNotes(patientId)`, `createPatientNote`, `updatePatientNote`, `deletePatientNote`
  - Loading state: spinner with "Loading notes…"
  - Empty state: "No notes yet."
  - Notes displayed as cards: content, creator name, creation date, last editor name + date (if different from creator)
  - Ordered by creation date descending (newest first)
  - Inline create: "Add Note" button reveals textarea at top, Save calls `createPatientNote`, prepends to list
  - Inline edit: edit action switches note card to textarea, Save calls `updatePatientNote`, cancel restores original
  - Character counter visible when content > 4,500 chars (approaching 5,000 limit)
  - Save button disabled when content is empty/whitespace-only
  - Delete: shows `AppModal` confirmation "Are you sure you want to delete this note?", calls `deletePatientNote`, removes from list
  - Delete action visible only to note creator or admin/owner (compare `note.createdBy` with current user ID from auth store, check role)
  - Error handling: dismissible alert for save/delete failures, Forbidden error message for unauthorized delete
  - Use `<script setup>` Composition API, plain JavaScript, Tabler 1.4.0 classes
  - Use `AppModal` for delete confirmation, `TableDropdown` or inline action buttons for edit/delete
  - _Requirements: 5.1, 5.4, 6.1–6.4, 7.1–7.5, 8.1–8.5, 9.1–9.5_

- [x] 6. Frontend integration — PatientEditView.vue
  - [x] 6.1 Add Notes tab to the sidebar tab list
    - Add `{ id: 'notes', label: 'Notes', icon: 'notes' }` as the last item in the `tabs` array (after `attachments`)
    - _Requirements: 5.1, 5.4, 10.2_

  - [x] 6.2 Add count badge for Notes tab
    - Add `noteCount` ref, `loadNoteCount()` function (query `patientNotes` and count results)
    - Add `NOTES_COUNT_QUERY` GraphQL query
    - Display count badge next to "Notes" tab label using the same pattern as attachments: `<span v-if="noteCount > 0" class="badge badge-sm bg-primary-lt ms-auto">{{ noteCount }}</span>`
    - Call `loadNoteCount()` on mount and when switching to the notes tab
    - _Requirements: 5.2, 5.3_

  - [x] 6.3 Render PatientNotes component in tab content area
    - Import `PatientNotes` component
    - Add `<PatientNotes v-else-if="activeTab === 'notes'" :patient-id="route.params.id" />` in the tab content section, after the attachments block
    - _Requirements: 5.1, 10.2_

  - [x] 6.4 Verify Notes tab is NOT in the patient add wizard
    - Confirm `PatientAddView.vue` does not include a Notes tab or step — no changes needed if it doesn't
    - _Requirements: 10.1_

- [x] 7. Final checkpoint — full verification
  - Run `cargo check` in `backend/` to verify backend compiles
  - Run `npm run build` in `frontend/` to verify frontend builds
  - Ensure all tests pass, ask the user if questions arise.

## Notes

- Tasks marked with `*` are optional and can be skipped for faster MVP
- Each task references specific requirements for traceability
- Checkpoints ensure incremental validation
- The backend follows the same 4-file domain pattern as `uploads` (attachments)
- The frontend follows the same tab integration pattern as Treatment Records and Attachments in `PatientEditView.vue`
- All resolvers use `require_auth_checked` (PHI) and write audit logs
- Content validation (trim, empty check, length check) is extracted as a pure function for testability
- Delete authorization (creator or admin/owner) is extracted as a pure function for testability
