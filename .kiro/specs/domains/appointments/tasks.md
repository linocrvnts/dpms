# Tasks — Appointments

## Database

- [x] 1. Create `appointments` table with branch_id/patient_id NOT NULL, nullable dentist_id/treatment_id, date/start_time/duration, status enum, notes, timestamps — _Req: 1, 2, 7_

## Backend

- [x] 2. Implement `validate_working_hours`: check clinic_hours for day open/close, fail open if no row — _Req: 11, 12, 13, 14, 15_
- [x] 3. Implement `createAppointment` mutation: validate hours, insert with status=pending, fire dentist notification, audit log — _Req: 1, 2, 3_
- [x] 4. Implement `updateAppointment` mutation: COALESCE semantics, re-validate hours on date/time change, NotFound on miss, audit log — _Req: 4, 5_
- [x] 5. Implement `cancelAppointment` mutation: set status=cancelled, NotFound on miss, audit log — _Req: 6_
- [x] 6. Implement `appointments` query: paginated, filterable (branch/date/dateFrom/dateTo/patient/dentist/status), auth_checked, audit logged — _Req: 20, 21, 22_
- [x] 7. Implement `appointment(id)` query: auth_checked, audit logged, NotFound on miss — _Req: 22_
- [x] 8. Implement `appointmentConflicts` query: same branch/date, overlapping time window, exclude cancelled/no_show, accept excludeId — _Req: 16, 17, 18, 19_

## Frontend

- [x] 9. Implement appointments list with date-grouped section headers (Today first, future asc, past desc) — _Req: 26_
- [x] 10. Implement filter bar: date picker, status/dentist/branch selects (left), search input (right) — _Req: 27_
- [x] 11. Implement create/edit modal with branch/patient/date/time/duration/treatment/dentist/notes fields, fieldset disabled when completed — _Req: 10, 29_
- [x] 12. Implement conflict warning: debounced check on branch/date/time change, display overlapping appointments — _Req: 16, 19_
- [x] 13. Implement status actions in dropdown: Confirm (pending), Complete & Record (confirmed), No Show (confirmed), Cancel (non-terminal) — _Req: 29_
- [x] 14. Implement Complete & Record flow: open TreatmentRecordModal pre-filled from appointment, mark completed after save — _Req: 23, 24_
- [x] 15. Implement completed appointment view: read-only fields, link to view/edit treatment record — _Req: 10, 25_
- [x] 16. Implement Pinia store: fetchAppointments, createAppointment, updateAppointment, cancelAppointment — _Req: 1, 4, 6_

## Security & Validation

- [x] 17. Verify all appointment queries use `require_auth_checked` and audit log PHI access — _Req: 22_
- [x] 18. Verify working hours validation runs on both create and update (when date/time changes) — _Req: 11_

## Property-Based Tests

- [x] 19. Write PBT: working hours enforcement (P1), conflict detection completeness (P2), cancel idempotence (P3)

## Notes

- Tasks 1–18 are complete (retrospective)
- Task 19 is pending — property-based tests not yet written
- Tasks 20–29 are complete — unverified patient support fully implemented with toggle-based UX
- Tasks 30–33 are new — UX refinement to replace the unverified patient toggle with free-text fallback in RemoteSearchSelect
- Status transitions are not enforced server-side — frontend controls available actions
- Backend contract is unchanged by Phase 5 — same `patientId` / `unverifiedName` / `unverifiedPhone` fields

## Unverified patient / Unregistered Patient Support

### Phase 1 — Data Model & Type Foundation

> Establishes schema and Rust types. All subsequent tasks depend on this phase.
> **Blockers:** Task 20 blocks everything. Task 21 blocks all backend logic.
> **Risks:** Check constraint must be validated against seed data. sqlx compile-time checks mean query.rs/mutation.rs won't compile until SQL matches the new AppointmentRow struct — model and query changes land together in Task 21.

#### Task 20: Schema — enum, columns, constraint, index
- [x] Complete

**Purpose:** Establish the database foundation for unverified patient appointments.

**Scope:**
- Create `patient_resolution_status` enum type (`unresolved`, `linked`, `new_patient`)
- `ALTER TABLE appointments ALTER COLUMN patient_id DROP NOT NULL`
- `ALTER TABLE appointments ADD COLUMN unverified_name TEXT`
- `ALTER TABLE appointments ADD COLUMN unverified_phone TEXT`
- `ALTER TABLE appointments ADD COLUMN patient_resolution_status patient_resolution_status`
- Add check constraint `chk_patient_or_unverified` (three valid state combinations)
- Add partial index `idx_appointments_unresolved ON appointments (patient_resolution_status) WHERE patient_resolution_status = 'unresolved'`

**Dependencies:** None. First task.

**Acceptance criteria:**
- `./migrate.sh` completes without errors
- Existing seed appointments pass the constraint (patient_id NOT NULL, unverified_name NULL, resolution NULL)
- Manual INSERT with `patient_id = NULL, unverified_name = 'Test', patient_resolution_status = 'unresolved'` succeeds
- Manual INSERT with both patient_id and unverified_name set but `patient_resolution_status = NULL` is rejected

**Backend impact:** Migration file only (`20240419000001_initial_schema.sql`). No Rust changes.
**Frontend impact:** None.
**Migration impact:** Append to single migration file: enum creation, ALTER column, ADD columns ×3, ADD CONSTRAINT, CREATE INDEX.

_Reqs: 32, 39_

---

#### Task 21: Model + queries — Rust types and SQL alignment
- [x] Complete

**Purpose:** Update all Rust types and SQL queries in one pass so sqlx compile-time checks pass.

**Scope — `model.rs`:**
- Add `PatientResolutionStatus` enum with `sqlx::Type`, `Enum`, `Serialize`, `Deserialize`; `#[sqlx(type_name = "patient_resolution_status", rename_all = "snake_case")]`
- Add `ResolveUnverifiedInput` input object: `patient_id: Uuid`, `is_new_patient: Option<bool>`
- `AppointmentRow`: change `patient_id: Uuid` → `Option<Uuid>`; add `unverified_name: Option<String>`, `unverified_phone: Option<String>`, `patient_resolution_status: Option<PatientResolutionStatus>`
- `Appointment`: change `patient_id: Uuid` → `Option<Uuid>`; add same three fields
- `From<AppointmentRow>`: map new fields; fall back `patient_name` to `unverified_name` when patient join fields are both None
- `CreateAppointmentInput`: change `patient_id: Uuid` → `Option<Uuid>`; add `unverified_name: Option<String>`, `unverified_phone: Option<String>`
- `AppointmentFilter`: add `resolution_status: Option<PatientResolutionStatus>`, `unresolved_only: Option<bool>`

**Scope — `query.rs`:**
- Add `a.unverified_name`, `a.unverified_phone`, `a.patient_resolution_status AS "patient_resolution_status: _"` to SELECT in `appointment(id)`, `appointments(filter)`, `appointmentConflicts`
- Add filter clauses to `appointments` query + COUNT: `AND ($N::patient_resolution_status IS NULL OR a.patient_resolution_status = $N)` and `AND ($N::bool IS NULL OR $N = FALSE OR a.patient_resolution_status = 'unresolved')`
- Pass `f.resolution_status` and `f.unresolved_only` as bind params

**Dependencies:** Task 20 (schema must exist).

**Acceptance criteria:**
- `cargo check` passes with no warnings
- GraphQL schema exposes `unverifiedName`, `unverifiedPhone`, `patientResolutionStatus` on `Appointment`
- `CreateAppointmentInput` accepts optional `patientId`, `unverifiedName`, `unverifiedPhone`
- `appointments(filter: { resolutionStatus: UNRESOLVED })` returns only unverified patient appointments
- `appointments(filter: { unresolvedOnly: true })` returns only unresolved unverified patients
- Existing filters (branch, date, status, patient, dentist) still work unchanged
- Existing appointments return null for all three new fields

**Backend impact:** `model.rs` + `query.rs`.
**Frontend impact:** None.
**Migration impact:** None.

_Reqs: 2, 19, 32, 33, 38_

---

### Phase 2 — Backend Workflows

> Implements all mutation changes. Can be merged independently of frontend.
> **Blockers:** Task 22 blocks Tasks 23–24. Task 24 blocks Task 25.
> **Risks:** The `FOR UPDATE` in Task 24 needs manual testing against concurrent requests. Task 25 touches `treatment_records/mutation.rs` — a different domain module — coordinate with any parallel work there.

#### Task 22: Create mutation — unverified patient validation and INSERT
- [x] Complete

**Purpose:** Allow creating appointments with `unverifiedName` instead of `patientId`.

**Scope — `mutation.rs`, `createAppointment`:**
- Add validation before working hours check:
  - Both `patient_id` and `unverified_name` set → `BadRequest("Provide patientId or unverifiedName, not both")`
  - Neither set → `BadRequest("Provide either patientId or unverifiedName")`
- Derive `patient_resolution_status`: `unverified_name.as_ref().map(|_| PatientResolutionStatus::Unresolved)`
- Update INSERT SQL: add `unverified_name`, `unverified_phone`, `patient_resolution_status` columns + bind params
- Update CTE re-fetch SELECT: add `ins.unverified_name`, `ins.unverified_phone`, `ins.patient_resolution_status AS "patient_resolution_status: _"`
- Notification: use `unverified_name` as patient name when `patient_id` is None
- Audit: use `unverified_name` as patient name when `patient_id` is None

**Dependencies:** Task 21 (model types + query alignment).

**Acceptance criteria:**
- `cargo check` passes
- `createAppointment({ branchId, unverifiedName: "Juan", date, startTime, durationMinutes })` → `patientId: null`, `unverifiedName: "Juan"`, `patientResolutionStatus: "UNRESOLVED"`
- `createAppointment({ branchId, patientId: "<uuid>", ... })` → standard appointment, unverified patient fields null
- Both patientId + unverifiedName → BadRequest
- Neither → BadRequest
- Audit log written with unverified patient name

**Backend impact:** `mutation.rs` — `createAppointment`.
**Frontend impact:** None.
**Migration impact:** None.

_Reqs: 2, 32_

---

#### Task 23: Update mutation — unverified patient guard and column re-fetch
- [x] Complete

**Purpose:** Prevent `updateAppointment` from bypassing the resolution state machine.

**Scope — `mutation.rs`, `updateAppointment`:**
- After the existing `SELECT ... FROM appointments WHERE id = $1` (working hours check), also fetch `patient_resolution_status`
- If `patient_resolution_status IS NOT NULL` and `input.patient_id.is_some()`, set `input.patient_id = None` (silently ignore)
- Update COALESCE UPDATE CTE re-fetch SELECT: add `upd.unverified_name`, `upd.unverified_phone`, `upd.patient_resolution_status AS "patient_resolution_status: _"`

**Dependencies:** Task 22 (create must work so unverified patient appointments exist to test against).

**Acceptance criteria:**
- `cargo check` passes
- `updateAppointment(unverifiedId, { patientId: "<uuid>" })` → patient_id remains NULL, no error
- `updateAppointment(unverifiedId, { notes: "updated" })` → notes updated, unverified patient fields unchanged
- `updateAppointment(standardId, { patientId: "<other>" })` → patient_id updated (existing behavior)
- Response includes `unverifiedName`, `unverifiedPhone`, `patientResolutionStatus`

**Backend impact:** `mutation.rs` — `updateAppointment`.
**Frontend impact:** None.
**Migration impact:** None.

_Reqs: 4, 38_

---

#### Task 24: Resolve mutation — `resolveUnverifiedAppointment`
- [x] Complete

**Purpose:** Implement the core resolution workflow linking a unverified patient to a patient record.

**Scope — `mutation.rs`, new function in `AppointmentMutation` impl:**
- Signature: `resolve_unverified_appointment(id: Uuid, input: ResolveUnverifiedInput) -> AppResult<Appointment>`
- Logic:
  1. `require_auth().gql()?`
  2. `pool.begin()` → transaction
  3. `SELECT id, patient_id, patient_resolution_status FROM appointments WHERE id = $1 FOR UPDATE`
  4. Not found → NotFound
  5. `patient_resolution_status IS NULL` → BadRequest("Not a unverified patient appointment")
  6. Already resolved + same patient_id → return as-is (idempotent)
  7. Already resolved + different patient_id → BadRequest("Already resolved to a different patient")
  8. Validate patient exists: `SELECT EXISTS(SELECT 1 FROM patients WHERE id = $1)` → NotFound("Patient not found")
  9. Determine status: `is_new_patient.unwrap_or(false)` → `NewPatient` or `Linked`
  10. `UPDATE appointments SET patient_id, patient_resolution_status, updated_at = NOW()`
  11. `tx.commit()`
  12. Re-fetch with JOINs
  13. `audit(...)` — action `"updated"`, details `"Resolved unverified patient to patient {name}"`

**Dependencies:** Task 23 (update guard must be in place).

**Acceptance criteria:**
- `cargo check` passes
- Resolve unresolved unverified patient → `patientId` set, status `LINKED` or `NEW_PATIENT`
- Same unverified patient + same patient_id → idempotent success
- Same unverified patient + different patient_id → BadRequest
- Standard appointment → BadRequest("Not a unverified patient appointment")
- Non-existent patient → NotFound("Patient not found")
- Non-existent appointment → NotFound
- Audit log: "Resolved unverified patient to patient {name}"

**Backend impact:** `mutation.rs` — new function.
**Frontend impact:** None.
**Migration impact:** None.

_Reqs: 33, 34, 35, 36, 37_

---

#### Task 25: Complete & Record backend guard
- [x] Complete

**Purpose:** Prevent treatment records from being created against unresolved unverified patient appointments.

**Scope — `treatment_records/mutation.rs`, `create_treatment_record`:**
- After `require_auth`, before the INSERT, check: if `input.appointment_id` is Some, fetch that appointment's `patient_id`; if NULL, return BadRequest("Cannot create treatment record for unresolved unverified patient appointment. Resolve the patient first.")

**Dependencies:** Task 24 (resolve must exist for end-to-end testing).

**Acceptance criteria:**
- `cargo check` passes
- `createTreatmentRecord({ appointmentId: unresolvedUnverifiedId, ... })` → BadRequest
- `createTreatmentRecord({ appointmentId: resolvedUnverifiedId, ... })` → success
- `createTreatmentRecord({ appointmentId: standardApptId, ... })` → success (unchanged)
- `createTreatmentRecord({ ... })` (no appointmentId) → success (unchanged)

**Backend impact:** `backend/src/domains/treatment_records/mutation.rs`.
**Frontend impact:** None.
**Migration impact:** None.

_Reqs: 22, 31_

---

### Phase 3 — Frontend Flows

> Implements all UI changes. Requires Phase 2 backend running.
> **Blockers:** Task 26 blocks Tasks 27–28. Task 27 blocks Task 28.
> **Risks:** Tasks 27 and 28 both modify `AppointmentsView.vue` — sequence strictly. The "Create New Patient" flow in the resolve modal depends on the patient wizard accepting `prefillFirstName`/`prefillPhone` query params — may need a small out-of-scope change in the patient module.

#### Task 26: Pinia store — unverified patient fields and resolve action
- [x] Complete

**Purpose:** Make the frontend data layer aware of unverified patient fields and expose the resolve mutation.

**Scope — `stores/appointments.js`:**
- Update `APPOINTMENTS_QUERY` items fragment: append `unverifiedName unverifiedPhone patientResolutionStatus`
- Update `CREATE_MUTATION` response fragment: append same three fields
- Update `UPDATE_MUTATION` response fragment: append same three fields
- Add `RESOLVE_MUTATION` constant and `resolveUnverifiedAppointment(id, input)` async action
- Export new action from store return

**Dependencies:** Task 25 (full backend must be complete).

**Acceptance criteria:**
- `npm run build` passes
- `fetchAppointments()` returns objects with `unverifiedName`, `unverifiedPhone`, `patientResolutionStatus`
- `createAppointment({ unverifiedName: "Test", ... })` returns response with unverified patient fields
- `resolveUnverifiedAppointment(id, { patientId })` calls mutation and updates local array

**Backend impact:** None.
**Frontend impact:** `frontend/src/stores/appointments.js`.
**Migration impact:** None.

_Reqs: 19, 34_

---

#### Task 27: Appointment form — unverified patient toggle and conditional fields
- [x] Complete

**Purpose:** Let staff choose between registered patient and unverified patient when creating an appointment.

**Scope — `views/AppointmentsView.vue`, create/edit modal:**
- Add to `EMPTY_FORM()`: `isUnverified: false`, `unverifiedName: ''`, `unverifiedPhone: ''`
- Unverified patient toggle: Tabler `form-selectgroup` with "Registered Patient" / "Unverified patient" radios; disabled when editing
- Conditional rendering: `!isUnverified` → patient `<select>`; `isUnverified` → `unverifiedName` (required) + `unverifiedPhone` (optional, `usePhoneInput`)
- Edit unverified patient: detect via `appt.patientResolutionStatus !== null`, set `isUnverified = true`, populate fields, make readonly
- Update `validate()`: unverified patient requires `unverifiedName`; registered requires `patientId`
- Update `onSave()`: unverified patient sends `patientId: null, unverifiedName, unverifiedPhone`; registered sends `patientId, unverifiedName: null, unverifiedPhone: null`

**Dependencies:** Task 26 (store must return unverified patient fields).

**Acceptance criteria:**
- `npm run build` passes
- Create modal defaults to "Registered Patient"
- "Unverified patient" hides dropdown, shows name/phone fields
- Unverified patient submit: `patientId: null, unverifiedName: "..."` in payload
- Edit unverified patient: toggle disabled, fields readonly
- Validation: "Patient name is required" / "Patient is required" as appropriate

**Backend impact:** None.
**Frontend impact:** `frontend/src/views/AppointmentsView.vue`.
**Migration impact:** None.

_Reqs: 2, 29_

---

#### Task 28: List view, badges, actions, and ResolveUnverifiedModal
- [x] Complete

**Purpose:** Surface unverified patient status in the list, control actions by resolution state, and provide the resolution UI.

**Scope — `views/AppointmentsView.vue` list + dropdown + new `components/appointments/ResolveUnverifiedModal.vue`:**

**List table:**
- Patient column: standard → `patientName`; unresolved → `unverifiedName` + `badge bg-orange-lt "Unverified"`; linked → `patientName` + `badge bg-green-lt "Linked"`; new_patient → `patientName` + `badge bg-green-lt "New"`
- Dropdown: add "Resolve Patient" (`v-if="appt.patientResolutionStatus === 'UNRESOLVED'"`, icon `ti ti-user-check`); disable "Complete & Record" with tooltip when unresolved
- Reactive refs: `resolveAppt`, `showResolveModal`

**New component — `ResolveUnverifiedModal.vue`:**
- Props: `appointment` (Object), `show` (Boolean); Emits: `close`, `resolved`
- Read-only unverified patient info at top
- Patient search: debounced 300ms, min 2 chars, `patients` query
- Results table with "Link" button per row
- "Create New Patient" button → `router.push` with prefill query params
- On "Link": `store.resolveUnverifiedAppointment(...)`, emit `resolved`
- Error/loading states

**Wire in AppointmentsView:** import, mount with `v-if`, connect to `resolveAppt` ref

**Dependencies:** Task 27 (form must handle unverified patient creation).

**Acceptance criteria:**
- `npm run build` passes
- Unresolved: orange badge, "Resolve Patient" in dropdown, "Complete & Record" disabled
- Resolved: green badge, no "Resolve Patient", "Complete & Record" enabled
- Standard: no badge, unchanged behavior
- Modal: opens on "Resolve Patient", shows unverified patient info, search works, "Link" resolves and closes
- "Create New Patient" navigates with prefill params
- Errors displayed as alert in modal

**Backend impact:** None.
**Frontend impact:** `AppointmentsView.vue` + new `components/appointments/ResolveUnverifiedModal.vue`.
**Migration impact:** None.

_Reqs: 28, 30, 31, 33, 35_

---

### Phase 4 — Verification & Hardening

> End-to-end validation. No new features — confirms everything works together.
> **Blockers:** All prior phases must be complete.
> **Risks:** The "Create New Patient" return flow may need a small change in the patient wizard to handle `returnTo` query param. Flag during this task if unsupported.

#### Task 29: End-to-end verification and audit review
- [x] Complete

**Purpose:** Validate the full unverified patient lifecycle and confirm audit logging.

**Scope:**
- `./migrate.sh` — clean slate, verify seed data passes constraint
- Start backend + frontend
- Execute walkthrough:
  1. Create standard appointment → unchanged behavior
  2. Create unverified patient → `UNRESOLVED`, orange badge
  3. "Complete & Record" on unresolved → blocked (frontend disabled + backend BadRequest)
  4. Edit unverified patient (change notes) → unverified patient fields unchanged
  5. `updateAppointment` with `patientId` on unverified patient via GraphQL → silently ignored
  6. "Resolve Patient" → search → link → green badge, `LINKED`
  7. Resolve again same patient → idempotent
  8. Resolve different patient via GraphQL → BadRequest
  9. "Complete & Record" on resolved → treatment record created
  10. Cancel unverified patient → works regardless of resolution status
- Verify audit log entries for: unverified patient creation, resolution, treatment record creation
- Verify constraint: invalid INSERT via psql → rejected
- `cargo check` + `npm run build` pass

**Dependencies:** Tasks 20–28 all complete.

**Acceptance criteria:**
- All 10 walkthrough steps pass
- Audit log contains entries for unverified patient create, resolve, treatment record create
- No console errors in frontend, no panics in backend
- Check constraint rejects invalid state combinations

**Backend impact:** None (verification only).
**Frontend impact:** None (verification only).
**Migration impact:** None.

_Reqs: all unverified patient reqs (2, 19, 22, 28–39)_

---

### Phase 5 — UX Refinement: Remove Unverified patient Toggle, Add Free-text Fallback

> Replaces the unverified patient toggle with a unified patient input using RemoteSearchSelect's free-text fallback mode. Backend contract is unchanged. This is a frontend-only refinement.

#### Task 30: Add `allowFreeText` mode to RemoteSearchSelect
- [ ] Complete

**Purpose:** Extend the shared component to support free-text fallback when no search result is selected.

**Scope — `frontend/src/components/ui/RemoteSearchSelect.vue` + `frontend/src/composables/useRemoteSearch.js`:**
- Add props: `allowFreeText: Boolean (default false)`, `freeText: String|null (default null)`, `freeTextPhone: String|null (default null)`
- Add emits: `update:freeText`, `update:freeTextPhone`
- When `allowFreeText` is true and the user closes the dropdown without selecting:
  - If typed text is non-empty (trimmed), emit `update:freeText` with the text and `update:modelValue` with null
  - Display "Unregistered" badge (`badge bg-orange-lt`) next to the input
- When the user selects an item from the dropdown:
  - Emit `update:modelValue` with the item's value and `update:freeText` with null
  - Clear the "Unregistered" badge
- When `freeText` prop is set on mount (edit mode for unresolved unverified patient):
  - Display the free-text value with "Unregistered" badge
  - Do not attempt hydration
  - Show the optional phone input if `freeTextPhone` is set
- When in free-text mode, show an optional phone input below the main input (visible only when free-text is active)

**Dependencies:** Tasks 5-8 (base component complete).

**Acceptance criteria:**
- `npm run build` passes
- `npm test` passes
- Type "Juan" with no results, close dropdown → `freeText = "Juan"`, `modelValue = null`, badge shown
- Type "Juan", select "Juan Dela Cruz" → `modelValue = uuid`, `freeText = null`, badge gone
- Mount with `freeText="Unverified patient Name"` → displays text with badge, no hydration
- Clear → both null

**Backend impact:** None.
**Frontend impact:** `RemoteSearchSelect.vue`, `useRemoteSearch.js`.

_Reqs: 15a–15g (RemoteSearchSelect spec), 29 (Appointments spec)_

---

#### Task 31: Replace unverified patient toggle with unified patient input in AppointmentsView
- [ ] Complete

**Purpose:** Remove the unverified patient toggle and conditional fields, replace with a single `RemoteSearchSelect` using `allowFreeText`.

**Scope — `frontend/src/views/AppointmentsView.vue`:**
- Remove the unverified patient toggle (`form-selectgroup` with "Registered Patient" / "Unverified patient" radios)
- Remove `form.isUnverified` from `EMPTY_FORM()` and all references
- Remove the conditional `v-if="form.isUnverified"` unverified patient name/phone fields
- Update the `RemoteSearchSelect` for patient to use `allowFreeText`:
  - `v-model="form.patientId"` (selected patient ID)
  - `v-model:free-text="form.unverifiedName"` (free-text name)
  - `v-model:free-text-phone="form.unverifiedPhone"` (optional phone)
  - `:free-text="form.unverifiedName"` for edit mode hydration of unverified patients
- Update `openEdit(appt)`: set `form.unverifiedName` and `form.unverifiedPhone` from appointment data (no `isUnverified` flag needed)
- Update `validateForm()`: require either `form.patientId` or `form.unverifiedName` (trimmed, non-empty)
- Update `submitForm()`: derive payload from `form.patientId` vs `form.unverifiedName` (no `isUnverified` check)

**Dependencies:** Task 30 (free-text mode in component).

**Acceptance criteria:**
- `npm run build` passes
- No unverified patient toggle visible in the create modal
- Type patient name, select → `patientId` in payload
- Type patient name, don't select → `unverifiedName` in payload, "Unregistered" badge
- Edit standard appointment → patient name hydrates
- Edit unverified patient appointment → unverified patient name shown with badge
- Existing backend tests still pass

**Backend impact:** None.
**Frontend impact:** `AppointmentsView.vue`.

_Reqs: 2, 29_

---

#### Task 32: Update composable tests for free-text mode
- [ ] Complete

**Purpose:** Add unit tests for the free-text fallback behavior.

**Scope — `frontend/src/composables/useRemoteSearch.test.js`:**
- Test: free-text state is independent of search results
- Test: selecting an item clears free-text state
- Test: clearing selection clears both modelValue and freeText

**Dependencies:** Task 30.

**Acceptance criteria:**
- `npm test` passes with all new tests green

**Backend impact:** None.
**Frontend impact:** Test file only.

---

#### Task 33: End-to-end verification of unified patient input
- [ ] Complete

**Purpose:** Verify the full flow works without the unverified patient toggle.

**Scope:**
- `npm run build` passes
- `cargo test` passes
- `npm test` passes
- Manual walkthrough:
  1. Create appointment → type patient name → select existing → book
  2. Create appointment → type name → no match → continue with free-text → "Unregistered" badge → book as unverified patient
  3. Edit standard appointment → patient name hydrates
  4. Edit unverified patient appointment → unverified patient name shown with badge
  5. Resolve unverified patient → search → link → badge changes to "Linked"
  6. Complete & Record on resolved → works

**Dependencies:** Tasks 30-32.

**Acceptance criteria:**
- All 6 walkthrough steps pass
- No console errors
- Backend contract unchanged — same `patientId` / `unverifiedName` / `unverifiedPhone` fields

**Backend impact:** None.
**Frontend impact:** None (verification only).
