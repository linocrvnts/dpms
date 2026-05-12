# Design — Patient Management

## Overview

Core clinical data domain: patient identity, medical history, dental history, informed consent, dental chart, and file attachments. Six backend domain modules, a shared composable, and two frontend views (add wizard + tabbed edit).

## Scope

**In scope:** Patient CRUD, medical/dental history upsert, consent template + signature management, dental chart upsert, patient attachments (CRUD, categories, PHI access), add wizard, edit view, treatment records tab (read-only listing — CRUD in billing spec).

**Out of scope:** Appointments, billing, treatment record mutations, inventory, file upload infrastructure (see `.kiro/specs/shared/s3-upload/`).

## Architecture

- Backend: 5 domain modules
  - `patients/` — CRUD + archive + paginated search
  - `medical_history/` — upsert + query (1:1 with patients)
  - `dental_history/` — upsert + query (1:1 with patients)
  - `consent/` — template CRUD + immutable signature recording
  - `dental_chart/` — upsert + query (1:1 with patients, JSONB)
- Frontend:
  - `views/patients/PatientAddView.vue` — 6-step wizard
  - `views/patients/PatientEditView.vue` — tabbed editor
  - `composables/usePatientForm.js` — shared state, validation, API calls
  - `components/patients/` — field components (PatientInfoFields, MedicalHistoryFields, DentalHistoryFields, InformedConsentFields, DentalChartFields, ToothSvg)
  - `stores/patients.js` — Pinia store for patient list CRUD

## Data Model

### `patients`
- UUID PK, first_name/last_name NOT NULL, 20+ optional fields (contact, emergency, referral, etc.)
- `status` enum: active / inactive / archived
- `gender` enum: male / female / other
- `civil_status` enum: single / married / widowed / separated / divorced / annulled
- Indexed: status, (last_name, first_name), email, phone

### `patient_medical_history`
- `patient_id` UUID PK FK→patients (1:1)
- 30+ fields: physician info, health questions (boolean + text), allergies (6 named booleans + other), vitals, women-specific
- `conditions` JSONB array of string keys (e.g. `["diabetes","asthma"]`)

### `patient_dental_history`
- `patient_id` UUID PK FK→patients (1:1)
- Previous dentist, habits, frequency enums, family history
- `habits` JSONB array of string keys (e.g. `["nail_biting","teeth_grinding"]`)

### `patient_dental_chart`
- `patient_id` UUID PK FK→patients (1:1)
- `chart_data` JSONB: `{ "11": { "O": "decay", "M": "filled", ... }, ... }`
- `notes` TEXT nullable

### `patient_attachments`
- `id` UUID PK
- `patient_id` UUID FK→patients (1:many)
- `file_key` TEXT NOT NULL — opaque key referencing the stored file (managed by upload infrastructure)
- `file_name` TEXT NOT NULL — original file name
- `content_type` TEXT NOT NULL — MIME type
- `file_size` BIGINT NOT NULL — size in bytes
- `category` TEXT NOT NULL DEFAULT 'other' — one of: xray, document, photo, other
- `description` TEXT nullable
- `uploaded_by` UUID FK→users — who uploaded it
- `deleted_at` TIMESTAMPTZ nullable — soft delete
- Indexed: (patient_id) WHERE deleted_at IS NULL, (category) WHERE deleted_at IS NULL

### Consent tables
- `consent_templates`: UUID PK, branch_id nullable, version (UNIQUE per branch), title, is_active
- `consent_statements`: UUID PK, FK→template, sort_order, title, body, requires_initials, is_closing
- `patient_consent_signatures`: UUID PK, FK→patient + statement + template
  - Denormalized: template_version, statement_body (legal permanence)
  - initials_text OR signature_data (base64 PNG, max 100 KB)
  - Signature data is stored inline in the database — does not use the shared upload capability
  - signer_role: 'patient' | 'dentist'
  - UNIQUE (patient_id, statement_id, signer_role)
  - **Immutable** — no updated_at, no trigger, no UPDATE allowed. Corrections or re-signing must create a new consent record/version.

## API Design

### Patient
| Operation | Auth | Notes |
|---|---|---|
| `patients(filter)` | auth_checked | Paginated, searchable, filterable by status |
| `patient(id)` | auth_checked | Audit logged |
| `createPatient(input)` | auth | firstName + lastName required |
| `updatePatient(id, input)` | auth | COALESCE semantics |
| `archivePatient(id)` | admin | Soft delete → status='archived' |

### Medical / Dental History
| Operation | Auth | Notes |
|---|---|---|
| `patientMedicalHistory(patientId)` | auth_checked | Returns null if no row |
| `upsertMedicalHistory(patientId, input)` | auth | ON CONFLICT upsert; conditions replaced wholesale |
| `patientDentalHistory(patientId)` | auth_checked | Returns null if no row |
| `upsertDentalHistory(patientId, input)` | auth | ON CONFLICT upsert; habits replaced wholesale |

### Consent
| Operation | Auth | Notes |
|---|---|---|
| `activeConsentTemplate(branchId)` | auth | Branch-specific > clinic-wide |
| `consentTemplates` | admin | List all |
| `createConsentTemplate(input, deactivatePrevious)` | admin | Optionally deactivates previous |
| `signConsent(input)` | auth | Immutable; Conflict on duplicate |
| `patientConsentSignatures(patientId)` | auth | Returns all signatures |

### Dental Chart
| Operation | Auth | Notes |
|---|---|---|
| `patientDentalChart(patientId)` | auth_checked | Returns null if no row |
| `upsertDentalChart(patientId, input)` | auth | chart_data as JSON string; BadRequest on invalid JSON |

### Patient Attachments

> Upload lifecycle (initiating uploads, presigned URLs, multipart) is handled by the shared upload infrastructure. These operations manage the domain record after a file has been uploaded.

| Operation | Auth | Notes |
|---|---|---|
| `patientAttachments(filter)` | auth_checked | Filter by patient_id (required), category, search. Returns download URLs. Audit logged. |
| `addPatientAttachment(input)` | auth_checked | Links a completed upload to a patient. Validates patient exists + not archived, category valid. Audit logged. |
| `deletePatientAttachment(id)` | auth_checked | Soft delete (sets deleted_at). Underlying file removed best-effort. Audit logged. |

## Validation Rules

- Patient: firstName and lastName required (NOT NULL); all other fields optional
- Medical/dental history: all fields optional; COALESCE preserves existing on upsert
- Conditions/habits: JSONB arrays replaced wholesale (not merged)
- Chart data: must be valid JSON; backend does not validate tooth numbers or condition values
- Consent signing:
  - Statement IDs must belong to the specified template
  - Only **signable** statements are included in the signing payload: `requires_initials = true` OR `is_closing = true`
  - **Informational** statements (`requires_initials = false AND is_closing = false`) are excluded from signing — submitting a signature for one is BadRequest
  - All signable statements must be present in the submission (no partial signing)
  - Duplicate signatures (same patient + statement + signer_role) are rejected as Conflict
  - Initials statements require non-empty `initials_text`
  - Closing statements require non-empty `signature_data`
  - `signature_data` must be a valid base64-encoded PNG data URL and must not exceed 100 KB
- Archive: soft delete only; no hard DELETE on patients table
- Attachments: patient must exist and not be archived; category must be one of xray/document/photo/other; file type and size validated at upload time (see shared upload spec); soft delete only

## Permissions / Authorization

- All patient queries use `require_auth_checked` (async, revocation-checked) — PHI access
- All patient mutations use `require_auth` (synchronous) — write operations
- `archivePatient` requires admin
- `createConsentTemplate` requires admin
- All PHI access is audit logged

## Error Handling

| Error | Trigger |
|---|---|
| NotFound | Patient UUID not found on query/update/archive |
| NotFound | Consent template UUID not found |
| BadRequest | Invalid chart_data JSON; empty consent signatures array |
| BadRequest | Statement ID does not belong to the specified template |
| BadRequest | Signature submitted for an informational statement (`requires_initials = false AND is_closing = false`) |
| BadRequest | Missing signable statements in submission (partial signing not allowed) |
| BadRequest | Initials statement signed without `initials_text` |
| BadRequest | Closing statement signed without `signature_data` |
| BadRequest | `signature_data` exceeds 100 KB or is not a valid base64-encoded PNG data URL |
| Conflict | Consent signature already exists for statement+role |
| Forbidden | Non-admin calling archivePatient or createConsentTemplate |
| NotFound | Attachment not found or already deleted |
| BadRequest | Invalid attachment category (must be xray/document/photo/other) |

## Testing Strategy

- Patient CRUD: create, update, archive, search, pagination
- Medical/dental history: upsert creates new, upsert updates existing, COALESCE preserves fields
- Consent: sign → immutable → reject duplicate; template deactivation
- Consent statement categories:
  - Template with mix of initials, closing, and informational statements → sign only signable ones → success
  - Submit signature for informational statement → BadRequest
  - Submit without all signable statements → BadRequest
  - Initials statement without `initials_text` → BadRequest
  - Closing statement without `signature_data` → BadRequest
  - Closing statement with `signature_data` exceeding 100 KB → BadRequest
- Chart: valid JSON accepted, invalid rejected; upsert creates and updates
- Attachments: add → query returns it with download URL; delete → soft-deleted, no longer in query results; invalid category → BadRequest; archived patient → rejected

### Correctness Properties

- **P1: Patient search completeness** — search by any of (name, nickname, email, phone) returns the matching patient
- **P2: Upsert idempotence** — calling upsertMedicalHistory twice with same input produces same result
- **P3: Consent immutability** — after signConsent succeeds, a second call with same (patient, statement, role) returns Conflict
- **P4: Chart JSON round-trip** — upsertDentalChart(patientId, { chartData: json }) followed by patientDentalChart(patientId) returns the same JSON structure
- **P5: Archive soft delete** — archivePatient sets status='archived'; patient still queryable; no row deleted

## Risks / Tradeoffs

- Backend does not validate chart_data structure — invalid tooth numbers or conditions are silently stored
- Consent template deactivation is optional (`deactivate_previous` defaults to true) — multiple active templates per branch scope are possible if explicitly set to false
- Medical history conditions and dental history habits are replaced wholesale on upsert — partial updates require the client to send the full array
- Wizard commits atomically at Step 6 — if the API call fails partway, some sub-records may be saved while others are not (no server-side transaction across multiple mutations)

## Open Questions

1. Should chart_data be validated server-side against FDI tooth numbers and known conditions?
2. Should archiving a patient cascade to prevent new appointments/treatment records?
3. Should the wizard use a single server-side transaction instead of sequential mutations?
4. Should consent template management be a separate spec?

## Future Considerations

- Signed consent PDF generation (for printing, export, or archival) may be added as a derived artifact. PDF generation and storage are not part of the current scope.
