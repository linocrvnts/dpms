# Requirements — Patient Management

## Goal

Patient registration, clinical history collection, informed consent, dental charting, and file attachments. This is the core clinical data domain — all patient-facing workflows (appointments, treatment records, billing) depend on it. Covers a 6-step add wizard, tabbed edit view, and 6 sub-domains: patient info, medical history, dental history, informed consent, dental chart, and attachments.

## Actors / Roles

- **Any authenticated user** — can create, view, and update patients and their sub-records
- **Admin / Owner** — can archive patients, manage consent templates
- All patient data is PHI — queries use `require_auth_checked` (async revocation check) and audit log all access

## User Stories

- As a receptionist, I want to register a new patient through a guided wizard so all information is collected systematically
- As a dentist, I want to view and update a patient's medical/dental history before treatment
- As a dentist, I want to chart tooth conditions on an FDI odontogram so clinical findings are recorded visually
- As staff, I want patients to sign informed consent with initials and drawn signatures so the clinic has legal documentation
- As a staff member, I want to upload x-rays and documents to a patient's file so the clinical team can reference them
- As a dentist, I want to view patient attachments (x-rays, referral letters) while reviewing a patient's record
- As a staff member, I want to categorize attachments (x-ray, document, photo, other) so they're easy to find
- As a staff member, I want to delete an attachment that was uploaded by mistake
- As an admin, I want to archive inactive patients without losing their records

## Functional Requirements

### Patient CRUD

1. WHEN `createPatient` is called, THE SYSTEM SHALL require auth and create a patient with status `active`; only `firstName` and `lastName` are required
2. WHEN `updatePatient` is called, THE SYSTEM SHALL use COALESCE semantics (omitted fields retain current values)
3. WHEN `updatePatient` is called with a non-existent UUID, THE SYSTEM SHALL return NotFound
4. WHEN `archivePatient` is called (admin), THE SYSTEM SHALL set `status = 'archived'` (soft delete); never hard-delete
5. WHEN `patients` is queried, THE SYSTEM SHALL return paginated results (default page=1, pageSize=20, max 100) ordered by last_name, first_name
6. WHEN `patients` is queried with a search string, THE SYSTEM SHALL match against first_name+last_name, middle_name, nickname, email, and phone (case-insensitive)
7. WHEN `patients` is queried with a status filter, THE SYSTEM SHALL return only patients matching that status
8. WHEN `patient(id)` is queried, THE SYSTEM SHALL audit log the access (HIPAA)
9. WHEN `patients` is queried (list), THE SYSTEM SHALL audit log the bulk access with page number and result count

### Medical History

10. WHEN `upsertMedicalHistory` is called, THE SYSTEM SHALL insert or update (ON CONFLICT patient_id) using COALESCE for all fields except `conditions` (JSONB array — always replaced wholesale)
11. WHEN `patientMedicalHistory` is queried, THE SYSTEM SHALL use `require_auth_checked` and audit log the access
12. THE SYSTEM SHALL return `null` if no medical history row exists for the patient (not an error)
13. Medical history conditions are stored as JSONB array of string keys (e.g. `["diabetes","asthma"]`)

### Dental History

14. WHEN `upsertDentalHistory` is called, THE SYSTEM SHALL insert or update using COALESCE for all fields except `habits` (JSONB array — always replaced wholesale)
15. WHEN `patientDentalHistory` is queried, THE SYSTEM SHALL use `require_auth_checked` and audit log the access
16. THE SYSTEM SHALL return `null` if no dental history row exists
17. Dental history includes enums: `dental_visit_frequency` (none/irregular/regular), `snacking_frequency` (one_to_two_times/more_than_three_times/meal_time)

### Informed Consent

18. WHEN `activeConsentTemplate` is queried, THE SYSTEM SHALL return the active template for the given branch (or clinic-wide if branch is null), preferring branch-specific over clinic-wide
19. WHEN `signConsent` is called, THE SYSTEM SHALL validate that every submitted statement ID belongs to the specified template
20. WHEN `signConsent` is called for a statement+role already signed, THE SYSTEM SHALL return Conflict (signatures are immutable)
21. WHEN `signConsent` succeeds, THE SYSTEM SHALL denormalize `template_version` and `statement_body` into the signature row (survives template edits)
22. Consent signatures support two signer roles: `patient` and `dentist`
23. Initials statements (`requires_initials = true`) use `initials_text`; closing statements (`is_closing = true`) use `signature_data` (base64 PNG from SignaturePad). Signature data is stored inline as part of the signed consent record and does not use the shared upload capability.
24. WHEN `createConsentTemplate` is called (admin), THE SYSTEM SHALL optionally deactivate previous templates for the same branch scope

#### Statement categories and signing rules

25. Consent statements fall into three categories based on their `requires_initials` and `is_closing` flags:
    - **Initials statements** (`requires_initials = true`, `is_closing = false`): require `initials_text` from the signer
    - **Closing statements** (`requires_initials = false`, `is_closing = true`): require `signature_data` (drawn signature); one signature entry per signer role (patient, dentist)
    - **Informational statements** (`requires_initials = false`, `is_closing = false`): read-only paragraphs that do not require any user input and are NOT included in the `signConsent` signatures array

26. WHEN `signConsent` is called, THE SYSTEM SHALL validate the submitted signatures against only the **signable** statements of the template (statements where `requires_initials = true` OR `is_closing = true`). Informational statements (`requires_initials = false AND is_closing = false`) SHALL be excluded from this validation.

27. WHEN `signConsent` is called, THE SYSTEM SHALL validate that:
    - Every submitted `statement_id` belongs to the specified template
    - Every submitted `statement_id` corresponds to a signable statement (not an informational one)
    - No signable statement is missing from the submission (all signable statements must be signed)
    - The count of submitted signatures matches the count of expected signable statement entries (accounting for multiple signer roles on closing statements)

28. WHEN `signConsent` is called with a signature entry for an informational statement, THE SYSTEM SHALL return BadRequest("Statement {id} does not require a signature")

29. WHEN an initials statement is signed, THE SYSTEM SHALL require `initials_text` to be non-empty; `signature_data` is ignored
30. WHEN a closing statement is signed, THE SYSTEM SHALL require `signature_data` to be non-empty; `initials_text` is ignored
72. `signature_data` must be a valid base64-encoded PNG data URL and must not exceed 100 KB

#### Frontend consent behavior

31. THE FRONTEND SHALL render informational statements as read-only text paragraphs without initials input or signature pad
32. THE FRONTEND SHALL render initials statements with an initials text input
33. THE FRONTEND SHALL render closing statements with a signature pad (per signer role)
34. THE FRONTEND SHALL only include signable statements (initials + closing) in the `signConsent` mutation payload; informational statements SHALL NOT be included

### Dental Chart

35. WHEN `upsertDentalChart` is called, THE SYSTEM SHALL parse `chart_data` as JSON; return BadRequest if invalid
36. WHEN `patientDentalChart` is queried, THE SYSTEM SHALL use `require_auth_checked` and audit log the access
37. THE SYSTEM SHALL return `null` if no chart exists
38. Chart data structure: `{ "tooth_number": { "O": "condition", "M": "condition", ... } }`
39. FDI numbering: permanent 11–48, deciduous 51–85
40. Surfaces: O (Occlusal/Incisal), M (Mesial), D (Distal), B (Buccal), L (Lingual)
41. 11 conditions: decay, filled, crown, missing, rct, implant, bridge, veneer, sealant, fractured, watch
42. Tooth-level conditions (crown, missing, rct, implant, bridge) apply to all 5 surfaces simultaneously
43. Surface-level conditions (decay, filled, veneer, sealant, fractured, watch) apply per individual surface

### Patient Attachments

> File upload mechanics (presigned URLs, multipart, progress tracking) are handled by the shared upload infrastructure. See `.kiro/specs/shared/s3-upload/`. This section covers the domain rules for what gets attached, who can access it, and how it's managed.

59. WHEN `addPatientAttachment` is called with a completed upload key, patient ID, and metadata, THE SYSTEM SHALL create an attachment record linked to the patient
60. THE SYSTEM SHALL store attachment metadata: file name, content type, file size in bytes, category, optional description, and the uploading user's ID
61. Attachment categories SHALL be one of: `xray`, `document`, `photo`, `other`
62. WHEN `patientAttachments` is queried, THE SYSTEM SHALL return the attachment list with download URLs for each file. Attachments are PHI and MUST require authentication to access.
63. WHEN `deletePatientAttachment` is called, THE SYSTEM SHALL soft-delete the attachment (set `deleted_at`). The underlying file is removed best-effort.
64. THE SYSTEM SHALL write an audit log entry for attachment uploads, views, and deletions (PHI access)
65. THE SYSTEM SHALL use `require_auth_checked` for all patient attachment operations (PHI — HIPAA)
66. THE SYSTEM SHALL validate that the patient exists and is not archived before accepting an attachment
67. Allowed file types for patient attachments: JPEG, PNG, WebP, PDF. Maximum file size: 20 MB.

### Frontend — Add Wizard

44. THE SYSTEM SHALL present a 6-step wizard: Patient Information → Medical History → Dental History → Informed Consent → Dental Chart → Summary
45. Step 1 (Patient Information) is required; steps 2–5 are optional and can be skipped
46. THE SYSTEM SHALL NOT create the patient until Step 6 (Summary) — all data is committed atomically
47. THE SYSTEM SHALL track step completion based on actual content entered (not just button clicks)
48. THE SYSTEM SHALL allow "Skip to Summary" from any step after Step 1
49. After save, THE SYSTEM SHALL show a success state with links to patient list and patient profile

### Frontend — Edit View

50. THE SYSTEM SHALL display a tabbed interface: Patient Information, Medical History, Dental History, Informed Consent, Dental Chart, Attachments, Treatment Records
51. WHEN the user switches tabs, THE SYSTEM SHALL reload all data from the server (discard unsaved changes)
52. Each tab saves independently via its own mutation
53. Tab completion indicators: check icon (done) or clock icon (pending) based on whether a sub-record exists
54. Treatment Records tab shows a badge with the count of records

### Frontend — Attachments

68. THE SYSTEM SHALL provide a `PatientAttachments` component displaying a table of attachments with file name, category badge, file size, upload date, uploader name, and action menu (view/download, delete)
69. The component SHALL include an upload area (button + drag-and-drop zone) that validates file type and size client-side before uploading, showing an inline error for invalid files
70. The component SHALL support filtering by category and searching by file name
71. The "Attachments" tab SHALL appear in the patient edit view between "Dental Chart" and "Treatment Records"

### Frontend — Dental Chart

55. THE SYSTEM SHALL render a four-quadrant FDI odontogram with permanent and deciduous tooth rows
56. THE SYSTEM SHALL provide a condition picker with color-coded buttons grouped by clinical meaning (destructive=red group, restorative=blue group, structural=neutral)
57. THE SYSTEM SHALL support an eraser tool that clears all conditions from a tooth
58. Clicking a surface with a tooth-level condition applies it to all 5 surfaces; clicking again clears

## Edge Cases

- Patient with no sub-records (medical, dental, chart, consent) is valid — all return null
- Consent signatures are immutable — no UPDATE, no DELETE on `patient_consent_signatures`. Signed consent records are immutable after submission. Corrections or re-signing must create a new consent record/version rather than modifying the original.
- Archiving a patient does not cascade to sub-records; they remain for audit purposes
- Chart data is stored as opaque JSONB — backend does not validate tooth numbers or condition values
- Medical history `conditions` and dental history `habits` arrays are replaced wholesale on upsert (not merged)
- Informational consent statements (`requires_initials = false AND is_closing = false`) are displayed to the patient but do not require any input and are excluded from the signing payload
- A template with only informational statements (no signable statements) results in an empty signatures array — `signConsent` should accept this as valid (nothing to sign)
- Closing statements may have multiple signature entries (one per signer role: patient + dentist) — the validation count must account for this
- Submitting a signature for an informational statement is a BadRequest, not silently ignored
- A template with zero statements is rejected at creation time (existing rule)
- Deleting an attachment is a soft delete — the record remains for audit trail; the underlying file is removed best-effort
- Archiving a patient does not cascade to attachments; they remain for audit purposes
- A patient with no attachments is valid — the query returns an empty list

## Open Questions

1. Should the backend validate chart_data tooth numbers against the FDI numbering system?
2. Should the backend validate condition values against the known 11 conditions?
3. Should archiving a patient prevent new appointments or treatment records from being created?
4. Should consent template management have its own spec, or remain part of patient management?

## Future Considerations

- The system may later generate a signed consent PDF as a derived artifact for printing, export, or archival purposes. PDF generation and storage are not part of the current scope.
