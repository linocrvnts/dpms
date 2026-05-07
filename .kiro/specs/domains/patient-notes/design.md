# Design — Patient Notes

## Overview

Free-text notes attached to patient records, providing a lightweight annotation layer for clinical and administrative observations. Notes live in a dedicated `patient_notes` table with soft delete, audit logging, and PHI-level auth — following the same patterns established by patient attachments. The frontend adds a "Notes" tab as the last item in the patient edit sidebar, with inline create/edit, delete confirmation via `AppModal`, and a count badge.

**Scope:**
- **In scope:** CRUD for patient notes (create, read, update, soft-delete), authorization (creator or admin/owner for delete), content validation, audit logging, Notes tab in patient edit view with count badge.
- **Out of scope:** Rich text, pinning, priority, search/filter within notes, notes in the patient add wizard.

## Architecture

### Backend

New domain module following the standard 4-file pattern:

```
backend/src/domains/patient_notes/
├── mod.rs        — re-exports PatientNoteMutation + PatientNoteQuery
├── model.rs      — PatientNoteRow, PatientNote, input/filter types
├── query.rs      — patientNotes query resolver
└── mutation.rs   — createPatientNote, updatePatientNote, deletePatientNote
```

Registration:
- Add `pub mod patient_notes;` to `domains/mod.rs`
- Wire `PatientNoteQuery` into `QueryRoot` and `PatientNoteMutation` into `MutationRoot` in `schema.rs`

### Frontend

New component:
- `frontend/src/components/patients/PatientNotes.vue` — self-contained notes tab (query, create, edit, delete)

Integration:
- Add `{ id: 'notes', label: 'Notes', icon: 'notes' }` as the last tab in `PatientEditView.vue`
- Add count badge using the same pattern as Treatment Records and Attachments
- Render `<PatientNotes>` component when `activeTab === 'notes'`
- Excluded from the patient add wizard (`PatientAddView.vue`)

```mermaid
graph TD
    A[PatientEditView.vue] -->|activeTab === 'notes'| B[PatientNotes.vue]
    B -->|GraphQL| C[patientNotes query]
    B -->|GraphQL| D[createPatientNote]
    B -->|GraphQL| E[updatePatientNote]
    B -->|GraphQL| F[deletePatientNote]
    C --> G[(patient_notes table)]
    D --> G
    E --> G
    F --> G
```

## Components and Interfaces

### GraphQL API

| Operation | Type | Auth | Description |
|---|---|---|---|
| `patientNotes(patientId: UUID!)` | Query | `require_auth_checked` | Returns all non-deleted notes for a patient, newest first. Audit logged. |
| `createPatientNote(input: CreatePatientNoteInput!)` | Mutation | `require_auth_checked` | Creates a note. Validates content and patient. Audit logged. |
| `updatePatientNote(id: UUID!, input: UpdatePatientNoteInput!)` | Mutation | `require_auth_checked` | Updates content. Preserves `created_by`/`created_at`. Audit logged. |
| `deletePatientNote(id: UUID!)` | Mutation | `require_auth_checked` | Soft-deletes. Creator or admin/owner only. Audit logged. |

### Input Types

```graphql
input CreatePatientNoteInput {
  patientId: UUID!
  content: String!
}

input UpdatePatientNoteInput {
  content: String!
}
```

### Output Type

```graphql
type PatientNote {
  id: UUID!
  patientId: UUID!
  content: String!
  createdBy: UUID
  createdByName: String
  updatedBy: UUID
  updatedByName: String
  createdAt: DateTime!
  updatedAt: DateTime!
}
```

### Backend Types (Rust)

**PatientNoteRow** (database row, `FromRow`):
- `id: Uuid`, `patient_id: Uuid`, `content: String`
- `created_by: Option<Uuid>`, `updated_by: Option<Uuid>`
- `deleted_at: Option<DateTime<Utc>>`
- `created_at: DateTime<Utc>`, `updated_at: DateTime<Utc>`
- `creator_name: Option<String>`, `updater_name: Option<String>` (joined from users)

**PatientNote** (GraphQL `SimpleObject`):
- Same fields as row, minus `deleted_at`, with `created_by_name` and `updated_by_name` resolved from the JOIN.

### Frontend Component: `PatientNotes.vue`

**Props:** `patientId: String` (required)

**State:**
- `notes: ref([])` — loaded notes array
- `loading: ref(false)` — initial load spinner
- `showAddForm: ref(false)` — toggles inline create textarea
- `newContent: ref('')` — create form content
- `saving: ref(false)` — create/edit save in progress
- `saveError: ref('')` — dismissible error alert
- `editingNoteId: ref(null)` — which note is in inline edit mode
- `editContent: ref('')` — edit form content
- `showDeleteModal: ref(false)` — delete confirmation modal
- `deletingNote: ref(null)` — note being deleted
- `deleting: ref(false)` — delete in progress

**Behavior:**
- On mount: fetch notes via `patientNotes` query
- Add Note button reveals inline textarea at top; Save calls `createPatientNote`, prepends result to list
- Edit action on a note card switches that card to textarea mode; Save calls `updatePatientNote`, updates in-place
- Delete action shows `AppModal` confirmation; confirm calls `deletePatientNote`, removes from list
- Delete button visible only when `note.createdBy === currentUser.id` or user role is `admin`/`owner`
- Character counter shown when content length > 4,500 (approaching 5,000 limit)
- Save button disabled when content is empty/whitespace-only

## Data Models

### `patient_notes` Table

```sql
CREATE TABLE patient_notes (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id  UUID        NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    content     TEXT        NOT NULL,
    created_by  UUID        REFERENCES users (id) ON DELETE SET NULL,
    updated_by  UUID        REFERENCES users (id) ON DELETE SET NULL,
    deleted_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Non-deleted notes for a patient, ordered by creation date
CREATE INDEX idx_patient_notes_patient
    ON patient_notes (patient_id)
    WHERE deleted_at IS NULL;

-- Newest-first ordering index
CREATE INDEX idx_patient_notes_created
    ON patient_notes (created_at DESC)
    WHERE deleted_at IS NULL;

-- Reuse existing trigger
CREATE TRIGGER trg_patient_notes_updated_at
    BEFORE UPDATE ON patient_notes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
```

**Design decisions:**
- `ON DELETE CASCADE` on `patient_id`: if a patient is hard-deleted (not currently possible — patients are archived), notes go with them. Matches the attachment pattern.
- `ON DELETE SET NULL` on `created_by`/`updated_by`: if a user is deleted, notes remain but lose the author reference. Matches the attachment `uploaded_by` pattern.
- Partial indexes on `deleted_at IS NULL`: soft-deleted notes are excluded from normal queries without extra WHERE clauses in the index scan.
- `set_updated_at()` trigger: reuses the existing function, same as all other tables.

### Query Pattern

The `patientNotes` query uses a LEFT JOIN to resolve creator and updater names:

```sql
SELECT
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
ORDER BY pn.created_at DESC
```


## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system — essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: Create note round-trip

*For any* valid patient ID and any valid content string (non-empty, trimmed, ≤ 5,000 characters), calling `createPatientNote` SHALL return a note where `patient_id` matches the input, `content` matches the input, and both `created_by` and `updated_by` equal the authenticated user's ID.

**Validates: Requirements 1.1, 1.3, 1.9**

### Property 2: Content validation rejects oversized input

*For any* string with length greater than 5,000 characters, both `createPatientNote` and `updatePatientNote` SHALL return a BadRequest error, and no note record SHALL be created or modified.

**Validates: Requirements 1.4, 2.5**

### Property 3: Content validation rejects whitespace-only input

*For any* string composed entirely of whitespace characters (spaces, tabs, newlines, or empty), both `createPatientNote` and `updatePatientNote` SHALL return a BadRequest error, and no note record SHALL be created or modified.

**Validates: Requirements 1.5, 2.6**

### Property 4: Update preserves creation metadata while changing content

*For any* existing note and any valid new content string, calling `updatePatientNote` SHALL update `content` to the new value and set `updated_by` to the caller's ID, while preserving the original `created_by` and `created_at` values unchanged.

**Validates: Requirements 2.1, 2.3, 2.4**

### Property 5: Delete authorization — creator or admin/owner only

*For any* note and any authenticated user, `deletePatientNote` SHALL succeed if and only if the caller is the note's original creator OR the caller's role is `admin` or `owner`. All other callers SHALL receive a Forbidden error.

**Validates: Requirements 3.1, 3.2, 3.3**

### Property 6: Soft-delete exclusion and retention

*For any* soft-deleted note, the `patientNotes` query SHALL exclude it from results, but the note record SHALL still exist in the database with a non-null `deleted_at` timestamp.

**Validates: Requirements 3.7, 4.1**

### Property 7: Query returns notes in descending creation order

*For any* patient with multiple non-deleted notes, the `patientNotes` query SHALL return them ordered by `created_at` descending (newest first), and the list SHALL contain exactly the non-deleted notes for that patient.

**Validates: Requirements 4.1, 4.5**

## Error Handling

| Error | Code | Trigger |
|---|---|---|
| NotFound | `NOT_FOUND` | Patient UUID does not exist (on create) |
| BadRequest | `BAD_REQUEST` | Content is empty or whitespace-only |
| BadRequest | `BAD_REQUEST` | Content exceeds 5,000 characters |
| BadRequest | `BAD_REQUEST` | Patient is archived (on create) |
| NotFound | `NOT_FOUND` | Note UUID does not exist or is already soft-deleted (on update/delete) |
| Forbidden | `FORBIDDEN` | Delete attempted by non-creator, non-admin/owner user |
| Unauthorized | `UNAUTHORIZED` | Missing or invalid JWT, or token revoked by password change |

All errors follow the existing `AppError` → `ErrorExtensions` pattern, returning a `code` extension field for frontend pattern matching.

## Testing Strategy

### Property-Based Tests

**Library:** [proptest](https://crates.io/crates/proptest) (Rust)

Each correctness property maps to a single property-based test with a minimum of 100 iterations. Tests target the validation and authorization logic layers directly (pure functions), not the full GraphQL resolver stack.

**Testable validation functions to extract:**
- `validate_note_content(content: &str) -> Result<String, AppError>` — trims, checks empty, checks length. This pure function is the primary PBT target.
- `can_delete_note(caller_id: Uuid, caller_role: &str, note_created_by: Option<Uuid>) -> bool` — authorization check. Pure function, ideal for PBT.

| Property | Test Tag | Iterations |
|---|---|---|
| P1: Create round-trip | `Feature: patient-notes, Property 1: Create note round-trip` | 100 |
| P2: Oversized content rejected | `Feature: patient-notes, Property 2: Content validation rejects oversized input` | 100 |
| P3: Whitespace content rejected | `Feature: patient-notes, Property 3: Content validation rejects whitespace-only input` | 100 |
| P4: Update preserves creation metadata | `Feature: patient-notes, Property 4: Update preserves creation metadata` | 100 |
| P5: Delete authorization | `Feature: patient-notes, Property 5: Delete authorization` | 100 |
| P6: Soft-delete exclusion | `Feature: patient-notes, Property 6: Soft-delete exclusion and retention` | 100 |
| P7: Descending order | `Feature: patient-notes, Property 7: Query returns notes in descending creation order` | 100 |

### Unit Tests (Example-Based)

- Create note for non-existent patient → NotFound
- Create note for archived patient → BadRequest
- Update non-existent note → NotFound
- Update soft-deleted note → NotFound
- Delete non-existent note → NotFound
- Delete already-deleted note → NotFound
- Query for patient with no notes → empty list
- Auth checks: all four resolvers reject unauthenticated requests

### Integration Tests

- Audit log entries written for create, update, delete, and access operations
- Name resolution via LEFT JOIN returns correct `created_by_name` and `updated_by_name`
- `set_updated_at()` trigger fires on UPDATE

### Frontend Tests

- Notes tab appears as last tab in edit view, not in add wizard
- Count badge shows correct count, hidden when zero
- Delete button visibility matches creator/admin/owner authorization
- Character counter appears near 5,000 limit
- Save button disabled for empty/whitespace content
- Inline edit cancel restores original content
- Delete confirmation modal uses AppModal with correct text
