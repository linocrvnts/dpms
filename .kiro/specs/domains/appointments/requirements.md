# Requirements — Appointments

## Goal

Appointment scheduling for dental clinic patients. Covers booking, status workflow, conflict detection, working hours validation, and the "Complete & Record" flow that bridges appointments to treatment records.

## Actors / Roles

- **Any authenticated user** — can create, view, update, and cancel appointments
- All appointment data is PHI — queries use `require_auth_checked` and audit log access

## User Stories

- As a receptionist, I want to book appointments for patients at a specific branch, date, and time
- As a receptionist, I want to type a patient name and either select an existing record or continue with the typed name for an unverified patient — without switching modes
- As staff, I want to resolve an unverified-patient appointment by linking it to an existing patient or creating a new patient record
- As a dentist, I want to see my schedule and confirm or complete appointments
- As staff, I want to be warned about scheduling conflicts before double-booking
- As staff, I want to complete an appointment and record the treatment in one flow

## Functional Requirements

### Appointment CRUD

1. WHEN `createAppointment` is called, THE SYSTEM SHALL require auth, validate against clinic working hours, and create with status `pending`
2. WHEN `createAppointment` is called, THE SYSTEM SHALL require branchId, date, startTime, durationMinutes; dentistId and treatmentId are optional. At least one form of patient identification must be provided:
   - `patientId` — a verified patient selected from search results
   - `unverifiedName` — a free-text name when no patient record is selected; `unverifiedPhone` is optional
   Providing both `patientId` and `unverifiedName`, or providing neither, is a `BAD_REQUEST`. The frontend derives which to send from the `RemoteSearchSelect` component state (`modelValue` → `patientId`, `freeText` → `unverifiedName`).
3. WHEN `createAppointment` succeeds and a dentist is assigned, THE SYSTEM SHALL fire a notification to the dentist
4. WHEN `updateAppointment` is called, THE SYSTEM SHALL use COALESCE semantics; re-validate working hours if date/time/duration changes
5. WHEN `updateAppointment` is called with a non-existent UUID, THE SYSTEM SHALL return NotFound
6. WHEN `cancelAppointment` is called, THE SYSTEM SHALL set status to `cancelled` (soft cancel); return NotFound if UUID doesn't exist

### Status Workflow

7. THE SYSTEM SHALL support statuses: pending, confirmed, completed, cancelled, no_show
8. Valid transitions: pending → confirmed → completed | no_show | cancelled; pending → cancelled
9. WHEN an appointment is completed, THE SYSTEM SHALL make all fields read-only in the edit modal (fieldset disabled)

### Working Hours Validation

10. WHEN creating or updating an appointment, THE SYSTEM SHALL validate that the date falls on an open clinic day
11. WHEN the clinic is closed on the appointment day, THE SYSTEM SHALL return BadRequest
12. WHEN the appointment starts before clinic opening time, THE SYSTEM SHALL return BadRequest
13. WHEN the appointment ends after clinic closing time, THE SYSTEM SHALL return BadRequest
14. WHEN no clinic hours are configured for the day, THE SYSTEM SHALL allow booking (fail open)

### Conflict Detection

15. WHEN `appointmentConflicts` is queried, THE SYSTEM SHALL return appointments at the same branch/date that overlap the proposed time window
16. THE SYSTEM SHALL exclude cancelled and no_show appointments from conflict results
17. THE SYSTEM SHALL accept an `excludeId` parameter to exclude the appointment being edited
18. Conflicts are warnings only — the system does not block booking

### Filtering & Pagination

19. WHEN `appointments` is queried, THE SYSTEM SHALL support filters: branchId, date, dateFrom, dateTo, patientId, dentistId, status, resolutionStatus, unresolvedOnly
20. THE SYSTEM SHALL return paginated results (default page=1, pageSize=20, max 100) ordered by date DESC, start_time ASC
21. THE SYSTEM SHALL audit log all appointment list and detail access (HIPAA)

### Complete & Record Flow

22. WHEN "Complete & Record" is clicked, THE SYSTEM SHALL verify the appointment has a resolved `patient_id` (not a unverified patient with `patient_resolution_status = 'unresolved'`), then open the treatment record modal pre-filled with patientId, appointmentId, date, treatmentId, dentistId from the appointment
23. WHEN the treatment record is saved, THE SYSTEM SHALL mark the appointment as completed
24. WHEN viewing a completed appointment, THE SYSTEM SHALL show a link to view/edit the associated treatment record

### Frontend — Appointments View

25. THE SYSTEM SHALL group appointments by date with section headers (Today first, then future ascending, then past descending)
26. THE SYSTEM SHALL display a filter bar: date picker, status select, dentist select, branch select, search input (right-aligned)
27. THE SYSTEM SHALL show status badges with color coding: pending=warning, confirmed=blue, completed=success, cancelled=danger, no_show=secondary
28. Dropdown actions: Edit, Confirm (pending only), Complete & Record (confirmed only, resolved only), No Show (confirmed only), Cancel (non-terminal only), Resolve Patient (unverified unresolved only)
29. THE SYSTEM SHALL display a single patient input field using `RemoteSearchSelect` with `allowFreeText` enabled. There is no "Registered / Unverified patient" toggle. Staff types a name into the search field:
    - If matching patients appear and staff selects one → `patientId` is set, `unverifiedName`/`unverifiedPhone` are null.
    - If staff does not select a match (closes dropdown, tabs away, or no results) → the typed text is retained as `unverifiedName`. An "Unverified" badge appears. An optional phone input appears below for `unverifiedPhone`.
    - If multiple patients share the same name, all are shown in the dropdown. The system does not auto-select — staff must explicitly click to verify identity.
    - Staff can always proceed without selecting a patient record. The appointment is created as unresolved and can be resolved later.
30. THE SYSTEM SHALL display a resolution status badge on unverified-patient appointments: `bg-orange-lt` "Unverified" for unresolved, `bg-green-lt` "Linked" or "New" for resolved
31. THE SYSTEM SHALL disable "Complete & Record" with tooltip "Resolve patient first" for unresolved unverified-patient appointments

### Unverified patient / Patient Resolution

32. WHEN `createAppointment` is called with `unverifiedName` (and no `patientId`), THE SYSTEM SHALL create the appointment with `patient_id = NULL`, `unverified_name` set, and `patient_resolution_status = 'unresolved'`
33. WHEN `resolveUnverifiedAppointment` is called, THE SYSTEM SHALL require auth, validate the appointment is a unverified patient with `patient_resolution_status = 'unresolved'`, validate the target patient exists, set `patient_id` and `patient_resolution_status` (`linked` or `new_patient`), and return the updated appointment
34. WHEN `resolveUnverifiedAppointment` is called on a non-unverified patient appointment (resolution status NULL), THE SYSTEM SHALL return BadRequest
35. WHEN `resolveUnverifiedAppointment` is called on an already-resolved appointment with the same `patient_id`, THE SYSTEM SHALL return the appointment as-is (idempotent)
36. WHEN `resolveUnverifiedAppointment` is called on an already-resolved appointment with a different `patient_id`, THE SYSTEM SHALL return BadRequest
37. THE SYSTEM SHALL use `SELECT ... FOR UPDATE` in `resolveUnverifiedAppointment` to prevent concurrent resolution of the same unverified patient
38. THE SYSTEM SHALL never clear `unverified_name` or `unverified_phone` after resolution — they serve as the original intake record
39. THE SYSTEM SHALL enforce a check constraint: `(patient_id NOT NULL AND unverified_name IS NULL AND resolution IS NULL) OR (patient_id IS NULL AND unverified_name IS NOT NULL AND resolution = 'unresolved') OR (patient_id IS NOT NULL AND unverified_name IS NOT NULL AND resolution IN ('linked','new_patient'))`

## Edge Cases

- Dentist is nullable — appointments can be booked without assigning a dentist
- Working hours validation fails open if no hours are configured for the day
- Conflict detection is advisory only — multiple appointments at the same time are allowed (multiple chairs)
- Cancel uses a dedicated mutation (`cancelAppointment`) that sets status directly, not via `updateAppointment`
- Unverified-patient appointments (`patient_id IS NULL`) cannot use "Complete & Record" until resolved — the treatment record requires a `patient_id`
- Resolving an unverified-patient appointment is idempotent — resolving an already-resolved appointment with the same `patient_id` is a no-op
- Unverified patient fields (`unverified_name`, `unverified_phone`) are immutable after resolution for audit trail
- `updateAppointment` on an unverified-patient appointment ignores `patient_id` changes — resolution must go through `resolveUnverifiedAppointment`
- Duplicate names in search results: all shown, no auto-select — staff must explicitly click to verify identity
- Staff types exact name of existing patient but doesn't select: appointment created as unresolved (`unverifiedName` set), not linked to the patient record
- Phone booking with name only: staff types name, skips selection, skips phone — appointment is unresolved

## Open Questions

1. Should status transitions be enforced server-side (e.g. prevent going from completed back to pending)?
2. Should the search filter work server-side (currently client-side patient name filtering)?
3. Should cancellation require a reason/note?
