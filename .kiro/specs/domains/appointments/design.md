# Design — Appointments

## Overview

Appointment scheduling with working hours validation, conflict detection, status workflow, and a "Complete & Record" bridge to treatment records. Single backend domain module, one frontend view with create/edit modal.

## Scope

**In scope:** Appointment CRUD, status transitions, working hours validation, conflict detection, notification on create, Complete & Record flow, grouped list view with filters, unverified-patient appointments with patient resolution workflow.

**Out of scope:** Treatment record CRUD (billing spec), recurring appointments, SMS/email reminders.

## Architecture

- Backend: `domains/appointments/` — `AppointmentQuery`, `AppointmentMutation`
- Helper: `validate_working_hours()` — checks date/time against `clinic_hours` table
- Frontend: `views/AppointmentsView.vue` — list + create/edit modal + treatment record modal integration
- Frontend: `components/appointments/ResolveUnverifiedModal.vue` — patient resolution for unverified patient appointments
- Store: `stores/appointments.js` — Pinia CRUD + resolveUnverifiedAppointment

## Data Model

### `appointments`
| Column | Type | Notes |
|---|---|---|
| id | UUID PK | |
| branch_id | UUID FK→branches NOT NULL | required |
| patient_id | UUID FK→patients | **nullable** — NULL for unverified-patient appointments |
| unverified_name | TEXT | nullable — booking identity when patient_id is NULL |
| unverified_phone | TEXT | nullable — optional contact for unverified patient |
| patient_resolution_status | patient_resolution_status enum | nullable — NULL for verified appointments; `unresolved` / `linked` / `new_patient` for unverified |
| dentist_id | UUID FK→users | nullable — can be unassigned |
| treatment_id | UUID FK→treatments | nullable |
| date | DATE NOT NULL | |
| start_time | TIME NOT NULL | |
| duration_minutes | INT NOT NULL DEFAULT 30 | |
| status | appointment_status enum | pending/confirmed/completed/cancelled/no_show |
| notes | TEXT | nullable |
| created_at, updated_at | TIMESTAMPTZ | trigger-managed |

Check constraint `chk_patient_or_unverified`: ensures exactly one of (verified patient, unresolved unverified, resolved unverified) states.

Joined fields in queries: patient_name, dentist_name (with "Dr." prefix), treatment_name, branch_name. For unverified patients, `patient_name` falls back to `unverified_name` when `patient_id IS NULL`.

## API Design

| Operation | Auth | Notes |
|---|---|---|
| `appointments(filter)` | auth_checked | Paginated; filters: branch, date, dateFrom/To, patient, dentist, status |
| `appointment(id)` | auth_checked | Audit logged |
| `appointmentConflicts(branchId, date, startTime, duration, excludeId)` | auth | Advisory — returns overlapping appointments |
| `createAppointment(input)` | auth | Validates working hours; fires dentist notification |
| `updateAppointment(id, input)` | auth | COALESCE; re-validates hours if date/time changes |
| `cancelAppointment(id)` | auth | Sets status='cancelled'; audit logged |
| `resolveUnverifiedAppointment(id, input)` | auth | Links unverified patient to patient; `ResolveUnverifiedInput { patientId, isNewPatient? }`. Uses `FOR UPDATE` row lock. |

## Validation Rules

- branchId, date, startTime, durationMinutes required on create
- Exactly one of `patientId` or `unverifiedName` required on create; providing both or neither is BadRequest. The frontend enforces this by reading `RemoteSearchSelect` state: `modelValue` maps to `patientId`, `freeText` maps to `unverifiedName`. No user-facing toggle is needed.
- When `unverifiedName` is provided (unverified-patient flow): `patient_resolution_status` is set to `unresolved`; `unverifiedPhone` is optional
- Working hours: appointment must start after open_time and end before close_time; clinic must be open on that day
- If no clinic_hours row exists for the day, booking is allowed (fail open)
- Conflict detection excludes cancelled/no_show appointments
- COALESCE on update — omitted fields retain current values
- `updateAppointment` ignores `patient_id` changes when `patient_resolution_status IS NOT NULL` — use `resolveUnverifiedAppointment` instead

## Permissions / Authorization

- All queries use `require_auth_checked` (PHI — async revocation check)
- All mutations use `require_auth` (synchronous)
- No role restriction — any authenticated user can manage appointments
- All access is audit logged

## Error Handling

| Error | Trigger |
|---|---|
| NotFound | Appointment UUID not found on query/update/cancel |
| BadRequest | Clinic closed on date; start before open; end after close |
| BadRequest | Both `patientId` and `unverifiedName` provided, or neither provided |
| BadRequest | `resolveUnverifiedAppointment` called on a non-unverified appointment (resolution status NULL) |
| BadRequest | `resolveUnverifiedAppointment` called on an already-resolved appointment with a different patient_id |
| BadRequest | "Complete & Record" attempted on an unresolved unverified-patient appointment (patient_id IS NULL) |

## Testing Strategy

- Create appointment within working hours → success
- Create appointment outside working hours → BadRequest
- Create appointment on closed day → BadRequest
- Conflict detection returns overlapping appointments, excludes cancelled/no_show
- Update with date change re-validates hours
- Cancel sets status to cancelled
- Pagination and filtering
- Create unverified-patient appointment with unverifiedName → success, patient_id NULL, resolution_status = unresolved
- Create appointment with both patientId and unverifiedName → BadRequest
- Create appointment with neither patientId nor unverifiedName → BadRequest
- Resolve unverified patient to existing patient → patient_id set, resolution_status = linked
- Resolve unverified patient to new patient → patient_id set, resolution_status = new_patient
- Resolve already-resolved appointment with same patient_id → idempotent success
- Resolve already-resolved appointment with different patient_id → BadRequest
- Resolve non-unverified appointment → BadRequest
- Complete & Record on unresolved unverified patient → BadRequest
- Complete & Record on resolved unverified patient → success

### Correctness Properties

- **P1: Working hours enforcement** — for any appointment where clinic is open, start_time >= open_time AND start_time + duration <= close_time
- **P2: Conflict detection completeness** — for any two non-cancelled appointments at the same branch/date with overlapping time windows, appointmentConflicts returns both
- **P3: Cancel idempotence** — cancelAppointment on an already-cancelled appointment still returns true (rows_affected > 0 since status is already 'cancelled')
- **P4: Patient identification integrity** — for any appointment, exactly one of these holds: (patient_id NOT NULL ∧ unverified_name NULL ∧ resolution NULL) ∨ (patient_id NULL ∧ unverified_name NOT NULL ∧ resolution = unresolved) ∨ (patient_id NOT NULL ∧ unverified_name NOT NULL ∧ resolution ∈ {linked, new_patient})
- **P5: Resolution idempotence** — resolveUnverifiedAppointment(id, {patientId: X}) called twice with the same X produces the same result

## Risks / Tradeoffs

- Status transitions are not enforced server-side — the frontend controls which actions are available, but the API accepts any status value via updateAppointment
- Patient search in the appointments view is client-side only — the backend filter doesn't support text search on patient name
- Conflict detection is advisory — no server-side blocking of double-bookings (intentional: multiple chairs per branch)
- Unverified patient resolution is one-way — once resolved, the patient link cannot be changed. Incorrect links require cancelling and rebooking. This is intentional for audit integrity.
- Unverified patient data is stored inline on the appointments table (not a separate table). This is a tradeoff: simpler queries vs. slight denormalization. Acceptable given the lightweight nature of the data (2 text fields + 1 enum).

## Patient Identification Flow

The appointment form uses a single `RemoteSearchSelect` with `allowFreeText` enabled. There is no "Patient type" toggle, radio group, or mode selector.

1. Staff types a name. The component searches existing patients and shows results.
2. If staff selects a result → verified patient (`patientId` set).
3. If staff does not select (closes dropdown, no results, or chooses to skip) → unverified booking identity (`unverifiedName` set from free-text).
4. When in free-text mode, an optional phone input appears for `unverifiedPhone`.
5. The "Unverified" badge (from `RemoteSearchSelect` free-text mode) signals that the name is not linked to a patient record.

**Ambiguous matches:** If multiple patients share the same name, all appear in the dropdown. The system never auto-selects. Staff must explicitly click a result to set `patientId`.

**Phone bookings / partial info:** Staff can type just a name with no phone. The appointment is created as unresolved.

### UI/UX Rules

- No "Patient type" toggle, radio group, or mode selector in the appointment form.
- The patient field is always a single `RemoteSearchSelect` with free-text fallback.
- "Unverified" badge appears automatically when free-text is active (component behavior).
- Possible matches are always shown — the system does not suppress results.
- Staff is never forced to select a match. They can always proceed with free-text.
- The phone input for `unverifiedPhone` is only visible when the patient field is in free-text mode.

### Component Contract (RemoteSearchSelect)

`RemoteSearchSelect` with `allowFreeText` provides:
- `modelValue` (v-model): selected record ID, or null → maps to `patientId`
- `freeText` (v-model:free-text): typed text when no selection, or null → maps to `unverifiedName`
- `freeTextPhone` (v-model:free-text-phone): optional phone, or null → maps to `unverifiedPhone`
- `update:freeText` emitted with null when a selection is made (selection clears free-text)
- `update:freeText` emitted with the typed string when dropdown closes without selection

No changes to `RemoteSearchSelect` are needed. The free-text fallback mode (Req 15a–15g) already supports this flow.

## Unverified-Patient Resolution Workflow

1. Staff creates appointment with `unverifiedName` (and optionally `unverifiedPhone`) by typing a name without selecting from search results.
2. Appointment is created with `patient_id = NULL`, `patient_resolution_status = 'unresolved'`.
3. At any time before or after the visit, staff opens the appointment and clicks "Resolve Patient".
4. Resolution modal offers three paths:
   - **Link to existing** — staff searches patients by name/phone, selects one → `resolveUnverifiedAppointment(id, { patientId })` sets `patient_id`, `patient_resolution_status = 'linked'`.
   - **Create new patient** — staff clicks "Create Patient", completes the patient wizard (step 1 minimum), returns with the new `patient_id` → same mutation with `isNewPatient: true`, status = `new_patient`.
   - **Leave unresolved** — staff closes the modal. No change.
5. After resolution, the appointment displays the linked patient name from the `patients` table. Unverified patient fields remain stored for audit.

### Allowed Actions by Resolution Status

| Action | unresolved | linked / new_patient |
|---|---|---|
| Edit appointment (date/time/dentist/notes) | ✅ | ✅ |
| Cancel appointment | ✅ | ✅ |
| Confirm appointment | ✅ | ✅ |
| Resolve patient | ✅ | ❌ (already resolved) |
| Complete & Record | ❌ (no patient_id) | ✅ |
| View treatment record | N/A | ✅ (if exists) |

### Constraints

- Resolution is one-way. Once resolved, `patient_id` cannot be changed. To correct a wrong link, cancel and rebook.
- Unverified patient fields (`unverified_name`, `unverified_phone`) are never cleared — they serve as the original booking identity.
- `patient_resolution_status` is NULL for all verified-patient appointments. Only unverified-patient appointments have a non-NULL value.

## Resolution State Machine

```
                  ┌─────────────┐
  create(unverified)  │  unresolved │
  ───────────────►│             │
                  └──────┬──────┘
                         │
          resolve(patientId)
                         │
              ┌──────────┴──────────┐
              ▼                     ▼
     ┌────────────────┐   ┌─────────────────┐
     │     linked      │   │   new_patient    │
     │(existing patient)│   │ (just created)   │
     └────────────────┘   └─────────────────┘
```

| State | Meaning | `patient_id` | `unverified_name` |
|---|---|---|---|
| `NULL` | Verified appointment (patient selected from search) | NOT NULL | NULL |
| `unresolved` | Unverified patient, not yet linked | NULL | NOT NULL |
| `linked` | Unverified patient resolved to existing patient | NOT NULL | preserved |
| `new_patient` | Unverified patient resolved by creating new patient | NOT NULL | preserved |
**Valid transitions:** `unresolved → linked`, `unresolved → new_patient`
**Terminal states:** `linked`, `new_patient`, `NULL`
**Invalid:** `linked → *`, `new_patient → *`, `NULL → *`

## Unverified Patient Backend Implementation Notes

### New Rust types

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "patient_resolution_status", rename_all = "snake_case")]
pub enum PatientResolutionStatus {
    Unresolved,
    Linked,
    NewPatient,
}

#[derive(InputObject)]
pub struct ResolveUnverifiedInput {
    pub patient_id: Uuid,
    pub is_new_patient: Option<bool>, // default false → 'linked'; true → 'new_patient'
}
```

### resolveUnverifiedAppointment mutation logic

1. `require_auth().gql()?`
2. `BEGIN` transaction
3. `SELECT ... FROM appointments WHERE id = $1 FOR UPDATE` — row lock
4. Validate: `patient_resolution_status` must be `'unresolved'`. If NULL → BadRequest("Not an unverified-patient appointment"). If `linked`/`new_patient` with same patient_id → return as-is (idempotent). If different patient_id → BadRequest("Already resolved to a different patient").5. Validate: target patient must exist in `patients` table.
6. `UPDATE appointments SET patient_id = $1, patient_resolution_status = $2, updated_at = NOW() WHERE id = $3`
7. `COMMIT`
8. Re-fetch with JOINs, return full `Appointment`.
9. `audit(...)` with action `"updated"`, details `"Resolved unverified patient to {name}"`.

### Query changes

- Add `a.unverified_name`, `a.unverified_phone`, `a.patient_resolution_status` to all SELECT lists.
- `patient_name` derivation: use `patient_first_name || patient_last_name` if present, else fall back to `unverified_name`.
- `AppointmentFilter`: add `resolution_status: Option<PatientResolutionStatus>`, `unresolved_only: Option<bool>`.

## Unverified Patient Frontend Implementation Notes

### Create/edit modal — unified patient input

The create/edit modal uses a single `RemoteSearchSelect` with `allowFreeText` enabled for the patient field. There is no patient type toggle or mode selector.

**Implementation note:** Remove the `isUnverified` reactive field and the `form-selectgroup` radio toggle from the create/edit modal. The patient identification mode is derived entirely from the `RemoteSearchSelect` component state. The `v-if="!form.isUnverified"` / `v-if="form.isUnverified"` conditional blocks are replaced by a single `RemoteSearchSelect` instance with `allowFreeText`, plus a conditional phone input visible when `freeText` is non-null.

**Create mode:**
- Staff types a patient name into the search field
- If a matching patient exists, staff selects them → `patientId` is set, `unverifiedName`/`unverifiedPhone` are null
- If no match exists or staff chooses not to select, the typed text is retained as free-text → `patientId` is null, `unverifiedName` is set to the typed text
- When in free-text mode, an optional phone input appears below the patient field for `unverifiedPhone`
- An "Unverified" badge appears next to the input when in free-text mode

**Edit mode:**
- Verified appointment: `RemoteSearchSelect` hydrates with the patient's name via `fetchFn`
- Unresolved unverified: `RemoteSearchSelect` displays the `unverifiedName` as free-text with "Unverified" badge (no hydration)
- Resolved unverified: `RemoteSearchSelect` hydrates with the linked patient's name

**Validation:**
- At least one of `patientId` or `unverifiedName` must be present (enforced by the component — either a selection or non-empty free-text)
- The form reads the component's state to determine which to send: `modelValue` (patientId) or `freeText` (unverifiedName)

**Payload construction:**
- If `modelValue` is set: send `patientId`, `unverifiedName: null`, `unverifiedPhone: null`
- If `freeText` is set: send `patientId: null`, `unverifiedName: freeText`, `unverifiedPhone` (if provided)
- If neither: validation error ("Patient is required")

**Form state:**
- `form.patientId` — bound to `RemoteSearchSelect` `v-model`
- `form.unverifiedName` — bound to `RemoteSearchSelect` `freeText`
- `form.unverifiedPhone` — bound to the optional phone input (visible only in free-text mode)
- No `isUnverified` toggle — the mode is derived from the component's state

### Resolution modal — `components/appointments/ResolveUnverifiedModal.vue`

- Triggered by "Resolve Patient" dropdown action (visible only when `patientResolutionStatus === 'unresolved'`)
- Read-only display of `unverifiedName` and `unverifiedPhone` at top (original booking identity)
- Patient search input (debounced, calls `patients` query with name filter)
- Results table with "Link" button per row
- "Create New Patient" button → navigates to patient wizard, passes unverified patient data as prefill
- On success: calls `store.resolveUnverifiedAppointment(id, input)`, closes modal, refreshes list

### List view

- Patient column: verified → `patientName`; unverified unresolved → `unverifiedName` + `badge bg-orange-lt "Unverified"`; resolved → `patientName` + `badge bg-green-lt "Linked"/"New"`
- Dropdown: add "Resolve Patient" (unresolved only); disable "Complete & Record" with tooltip for unresolved

### Store additions

- Add `unverifiedName`, `unverifiedPhone`, `patientResolutionStatus` to all query fragments
- Add `RESOLVE_MUTATION` and `resolveUnverifiedAppointment(id, input)` action

## Open Questions

1. Should status transitions be enforced server-side with a state machine?
2. Should patient name search be added to the backend appointments filter?
3. Should cancellation require a reason field?
4. Should the "Unverified" badge text be configurable (e.g., "Unverified", "New") or fixed?
