# Tasks — Patient Management

## Database

- [x] 1. Create `patients` table with 25+ columns, status enum, gender enum, civil_status enum, indexes on status/name/email/phone — _Req: 1, 4, 5_
- [x] 2. Create `patient_medical_history` table (1:1 FK→patients) with 30+ fields, conditions JSONB, trigger — _Req: 10, 13_
- [x] 3. Create `patient_dental_history` table (1:1 FK→patients) with enums, habits JSONB, trigger — _Req: 14, 17_
- [x] 4. Create `patient_dental_chart` table (1:1 FK→patients) with chart_data JSONB, notes, trigger — _Req: 25, 28_
- [x] 5. Create consent tables: `consent_templates`, `consent_statements`, `patient_consent_signatures` (immutable, UNIQUE constraint) — _Req: 18, 20, 21_
- [x] 6. Seed PDA Informed Consent template v1.0 with 12 statements (10 initials + 1 preamble + 1 closing) — _Req: 18_

## Backend — Patient CRUD

- [x] 7. Implement `createPatient` mutation: auth required, firstName/lastName required, status defaults to active, audit logged — _Req: 1_
- [x] 8. Implement `updatePatient` mutation: COALESCE semantics, NotFound on miss, audit logged — _Req: 2, 3_
- [x] 9. Implement `archivePatient` mutation: admin required, soft delete (status='archived'), audit logged — _Req: 4_
- [x] 10. Implement `patients` query: paginated, searchable (name/nickname/email/phone), filterable by status, auth_checked, audit logged — _Req: 5, 6, 7, 8, 9_
- [x] 11. Implement `patient(id)` query: auth_checked, audit logged, NotFound on miss — _Req: 8_

## Backend — Sub-domains

- [x] 12. Implement `upsertMedicalHistory` / `patientMedicalHistory`: ON CONFLICT upsert with COALESCE, conditions replaced wholesale, auth_checked on query, audit logged — _Req: 10, 11, 12, 13_
- [x] 13. Implement `upsertDentalHistory` / `patientDentalHistory`: ON CONFLICT upsert with COALESCE, habits replaced wholesale, auth_checked on query, audit logged — _Req: 14, 15, 16, 17_
- [x] 14. Implement `upsertDentalChart` / `patientDentalChart`: JSON parse validation, ON CONFLICT upsert, auth_checked on query, audit logged — _Req: 25, 26, 27_
- [x] 15. Implement consent queries: `activeConsentTemplate` (branch preference), `consentTemplates` (admin), `patientConsentSignatures` — _Req: 18_
- [x] 16. Implement `createConsentTemplate` mutation: admin, optional deactivation of previous, transaction — _Req: 24_
- [x] 17. Implement `signConsent` mutation: validate statement IDs, reject duplicates (Conflict), denormalize version+body, immutable insert, audit logged — _Req: 19, 20, 21, 22, 23_

## Database & Backend — Patient Attachments

> Backend resolvers for attachments live in the shared `domains/uploads/` module (see `.kiro/specs/shared/s3-upload/`). The tasks below cover the domain-specific schema and the integration points owned by this spec.

- [ ] 36. Add `patient_attachments` table to migration: id UUID PK, patient_id FK, file_key TEXT, file_name, content_type, file_size BIGINT, category TEXT DEFAULT 'other', description, uploaded_by FK, deleted_at, created_at, updated_at; partial indexes on (patient_id) and (category) WHERE deleted_at IS NULL; updated_at trigger — _Req: 59, 60, 61, 63_

## Frontend — Add Wizard

- [x] 18. Implement 6-step wizard with step indicator, navigation (back/next/skip to summary), content-based completion tracking — _Req: 34, 35, 37, 38_
- [x] 19. Implement Step 6 (Summary): review checklist, atomic commit (createPatient → upsertMH → upsertDH → signConsent → upsertChart), success state with navigation links — _Req: 36, 39_

## Frontend — Edit View

- [x] 20. Implement tabbed edit view with sidebar nav, completion indicators (check/clock), tab switch reloads from server — _Req: 40, 41, 42, 43_
- [x] 21. Implement Treatment Records tab: table with date/procedures/dentists/charged/invoice status, badge count, create/edit modal integration — _Req: 44_

## Frontend — Patient Attachments

- [ ] 34. Create `PatientAttachments` component: card with table listing attachments (file name with type icon, category badge, size, date, uploader), filter bar (category select + search), upload area with drag-and-drop + file input + category/description form + progress, view/download/delete actions via `TableDropdown`, delete confirmation via `AppModal`, loading/empty states. Uses shared `useFileUpload` composable for upload lifecycle. — _Req: 68, 69, 70_
- [ ] 35. Add "Attachments" tab to `PatientEditView.vue` between "Dental Chart" and "Treatment Records" tabs (icon: `paperclip`); render `PatientAttachments` component with `patientId` prop — _Req: 71_

## Frontend — Components

- [x] 22. Implement PatientInfoFields component: personal info, contact, emergency contact, others, referral sections — _Req: 1_
- [x] 23. Implement MedicalHistoryFields component: physician, 7 health questions with conditional follow-ups, allergies checklist, vitals, women-specific, conditions checklist — _Req: 10_
- [x] 24. Implement DentalHistoryFields component: previous dentist, habits, frequency selects, diet, habits checklist — _Req: 14_
- [x] 25. Implement DentalChartFields + ToothSvg: FDI four-quadrant layout, 11 color-coded conditions, tooth vs surface scope, eraser tool, condition picker — _Req: 28–33, 45–48_
- [x] 26. Implement InformedConsentFields: template loading, initials input per statement, SignaturePad for closing (patient + dentist), submit + self-reload, immutability display — _Req: 18–23_
- [x] 27. Implement usePatientForm composable: shared state for form/mh/dh/chart, phone inputs, load/save/validate, tab completion tracking — _Req: 40, 41_

## Security & Validation

- [x] 28. Verify all patient queries use `require_auth_checked` (async revocation check) and audit log PHI access — _Req: 8, 9, 11, 15, 26_
- [x] 29. Verify consent signatures are immutable: no UPDATE/DELETE on `patient_consent_signatures`, Conflict on duplicate — _Req: 20_

## Property-Based Tests

- [ ] 30. Write PBT: patient search completeness (P1), upsert idempotence (P2), consent immutability (P3), chart JSON round-trip (P4), archive soft delete (P5)

## Notes

- Tasks 1–29 are complete (retrospective)
- Task 30 is pending — property-based tests not yet written
- Tasks 31–33 are new — consent signing bugfix for informational statement handling
- Wizard atomic commit is sequential mutations, not a server-side transaction — partial failure possible

## Consent Signing Bugfix — Informational Statement Handling

> The `signConsent` mutation rejects valid signing requests because it counts all template statements (including informational ones that require no input) and compares against the submitted signatures count. The frontend correctly excludes informational statements from the payload, but the backend expects an entry for every statement.

### Task 31: Backend — Fix `signConsent` validation to exclude informational statements
- [x] Complete

**Purpose:** Fix the count mismatch by validating only against signable statements.

**Scope — `backend/src/domains/consent/mutation.rs`, `sign_consent`:**
- Fetch all statements for the template (current behavior)
- Partition into **signable** (`requires_initials = true OR is_closing = true`) and **informational** (`requires_initials = false AND is_closing = false`)
- Validate that every submitted `statement_id` is in the signable set — if any maps to an informational statement, return `BadRequest("Statement {id} does not require a signature")`
- Validate that every signable statement has at least one corresponding signature entry — if any signable statement is missing, return `BadRequest("Missing signature for required statement {id}")`
- Remove the blunt `statement_rows.len() != input.signatures.len()` check
- Existing behavior for duplicate detection (Conflict) and denormalization remains unchanged

**Dependencies:** None.

**Acceptance criteria:**
- `cargo check` passes
- Template with 10 initials + 1 informational + 1 closing (the seed template): signing 10 initials + 2 closing entries (patient + dentist) succeeds
- Submitting a signature for the informational statement → `BadRequest`
- Submitting without all signable statements → `BadRequest`
- Existing consent tests still pass
- Duplicate signature detection still works (Conflict)

**Backend impact:** `consent/mutation.rs`.
**Frontend impact:** None.

_Reqs: 26, 27, 28_

---

### Task 32: Backend — Add validation for initials_text and signature_data
- [x] Complete

**Purpose:** Enforce that initials statements have `initials_text` and closing statements have `signature_data`.

**Scope — `backend/src/domains/consent/mutation.rs`, `sign_consent`:**
- For each signature entry, after matching to its statement:
  - If `requires_initials = true` and `initials_text` is None or empty → `BadRequest("Initials required for statement {id}")`
  - If `is_closing = true` and `signature_data` is None or empty → `BadRequest("Signature required for closing statement {id}")`

**Dependencies:** Task 31.

**Acceptance criteria:**
- `cargo check` passes
- Initials statement with empty `initials_text` → `BadRequest`
- Closing statement with empty `signature_data` → `BadRequest`
- Valid signing still succeeds

**Backend impact:** `consent/mutation.rs`.
**Frontend impact:** None.

_Reqs: 29, 30_

---

### Task 33: Add tests for consent statement categories
- [x] Complete

**Purpose:** Cover the gap in test coverage for mixed statement types.

**Scope — `backend/tests/consent_test.rs`:**
- Create a test template with all three statement types: initials, informational, closing
- Test: sign only signable statements → success
- Test: include informational statement in signatures → `BadRequest`
- Test: omit a signable statement → `BadRequest`
- Test: initials statement without `initials_text` → `BadRequest`
- Test: closing statement without `signature_data` → `BadRequest`
- Test: sign the seed template (12 statements, 10 initials + 1 informational + 1 closing) with correct 12 entries (10 patient initials + 1 patient signature + 1 dentist signature) → success
- Verify existing consent tests still pass

**Dependencies:** Tasks 31, 32.

**Acceptance criteria:**
- `cargo test` passes with all new and existing tests green

**Backend impact:** Test file only.
**Frontend impact:** None.

_Reqs: 25, 26, 27, 28, 29, 30_
