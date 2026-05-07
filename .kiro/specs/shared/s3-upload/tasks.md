# Tasks — S3 Presigned URL Upload Infrastructure

> Consolidated implementation plan. Tasks are sequenced for logical dependency order.
> Domain-specific requirements are cross-referenced to their respective specs:
> - Patient attachments: `.kiro/specs/domains/patient-management/`
> - User avatars: `.kiro/specs/domains/auth-staff/`
> - Signature capture is NOT part of this — it remains inline in the consent domain.

---

### Task 1: Database migrations

**Purpose:** Create the data model foundation before any backend code references these tables.

**Scope:**
- Add `patient_attachments` table to the migration file with columns: id UUID PK, patient_id FK→patients ON DELETE CASCADE, s3_key TEXT NOT NULL, file_name TEXT NOT NULL, content_type TEXT NOT NULL, file_size BIGINT NOT NULL, category TEXT NOT NULL DEFAULT 'other', description TEXT, uploaded_by UUID FK→users ON DELETE SET NULL, deleted_at TIMESTAMPTZ, created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(), updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
- Add partial indexes: `(patient_id) WHERE deleted_at IS NULL`, `(category) WHERE deleted_at IS NULL`
- Add `updated_at` trigger using existing `set_updated_at()` function
- Add `avatar_key TEXT` column to `users` table
- Run `./migrate.sh` to verify

**Dependencies:** None.

**Acceptance criteria:**
- `./migrate.sh` completes without errors
- `patient_attachments` table exists with all columns, indexes, and trigger
- `users.avatar_key` column exists
- Existing seed data still loads (`cargo run --bin seed`)

**Backend impact:** `backend/migrations/20240419000001_initial_schema.sql`
**Frontend impact:** None.
**Migration impact:** `patient_attachments` table, `users.avatar_key` column.

_Refs: Patient mgmt Req 59–61, 63; Auth-staff Req 41_

---

### Task 2: S3 dependencies, config, and client initialization

**Purpose:** Add AWS SDK, S3/CDN configuration, and initialize the S3 client so all subsequent resolvers can use it.

**Scope:**
- Add `aws-sdk-s3` and `aws-config` to `Cargo.toml` dependencies (pin versions)
- Add four fields to `Config` in `config.rs`: `s3_bucket` (from `S3_BUCKET`, default `""`), `s3_region` (from `S3_REGION`, default `"ap-southeast-1"`), `s3_prefix` (from `S3_PREFIX`, default `"uploads/"`), `cdn_domain` (from `CDN_DOMAIN`, default `""`). Follow existing `from_env()` pattern with `unwrap_or_else`.
- Update `schema::build()` signature to accept an `Option<aws_sdk_s3::Client>` parameter. When `Some`, add to schema data. This keeps S3 optional — existing deployments without S3 config continue to work.
- In `server.rs`: if `config.s3_bucket` is non-empty, initialize `aws_sdk_s3::Client` using `aws_config::defaults()` with configured region; pass to `schema::build()`. Otherwise pass `None`.
- In `main.rs`: same pattern as `server.rs`.
- Add `S3_BUCKET`, `S3_REGION`, `S3_PREFIX`, `CDN_DOMAIN` to `backend/.env` with placeholder values and comments.

**Dependencies:** None.

**Acceptance criteria:**
- `cargo check` passes
- Config reads all four env vars with correct defaults
- S3 client is available in GraphQL context when `S3_BUCKET` is set
- Existing functionality unaffected when `S3_BUCKET` is empty
- No startup failure when AWS credentials are absent and `S3_BUCKET` is empty

**Backend impact:** `Cargo.toml`, `config.rs`, `schema.rs`, `main.rs`, `server.rs`, `.env`
**Frontend impact:** None.
**Migration impact:** None.

_Refs: Shared Req 19, 20, 21_

---

### Task 3: Upload domain module — types, purpose registry, helpers

**Purpose:** Create the `domains/uploads/` module with all GraphQL types, the purpose registry, and shared S3 helper functions.

**Scope:**
- Create `domains/uploads/model.rs` with:
  - `UploadPurposeConfig` struct + `upload_purpose_config(purpose: &str) -> Option<UploadPurposeConfig>` (attachment: 20 MB, JPEG/PNG/WebP/PDF, path "attachments"; avatar: 10 MB, JPEG/PNG/WebP, path "avatars")
  - Generic types: `UploadSession` (SimpleObject), `InitiateUploadInput` (InputObject), `CompleteMultipartInput`, `CompletedPartInput`
  - Domain types: `PatientAttachmentRow` (FromRow), `PatientAttachment` (SimpleObject), `AddPatientAttachmentInput`, `PatientAttachmentFilter`, `SetAvatarInput`
  - Helper: `pub fn cdn_url(cdn_domain: &str, key: &str) -> String`
  - Helper: `pub async fn presigned_get_url(client, bucket, key, expiry_secs) -> Result<String, AppError>`
  - Helper: `pub async fn delete_object(client, bucket, key)` — logs errors, never propagates
- Create `domains/uploads/query.rs` with empty `UploadQuery` (Default)
- Create `domains/uploads/mutation.rs` with empty `UploadMutation` (Default)
- Create `domains/uploads/mod.rs` re-exporting `UploadQuery` and `UploadMutation`
- Register `pub mod uploads;` in `domains/mod.rs`
- Wire `UploadQuery` into `QueryRoot` and `UploadMutation` into `MutationRoot` in `schema.rs`

**Dependencies:** Task 2 (S3 client types needed for helper signatures).

**Acceptance criteria:**
- `cargo check` passes
- Purpose registry returns correct config for "attachment" and "avatar", `None` for unknown
- `cdn_url` produces `"{domain}/{key}"` with trailing-slash normalization
- Module is wired into schema (empty resolvers — no runtime effect yet)

**Backend impact:** New: `domains/uploads/{mod,model,query,mutation}.rs`. Modified: `domains/mod.rs`, `schema.rs`.
**Frontend impact:** None.
**Migration impact:** None.

_Refs: Shared Req 1, 4, 10, 11, 13_

---

### Task 4: Single-part upload initiation resolver

**Purpose:** Implement `initiateUpload` for the single-part path (≤ 5 MB). This is the MVP upload flow — functional end-to-end before multipart is added.

**Scope:**
- Implement `initiate_upload` resolver in `UploadMutation`:
  1. `require_auth()` — non-PHI operation
  2. Extract `aws_sdk_s3::Client` from context; return INTERNAL error if missing (S3 not configured)
  3. Look up `upload_purpose_config(purpose)`; return BAD_REQUEST for unknown
  4. Validate: `file_name` non-empty and ≤ 255 chars, `file_size` > 0 and ≤ purpose max, `content_type` in allowed list
  5. Determine `target_id`: use `input.target_id` if provided, else current user's UUID
  6. Generate S3 key: `{prefix}{path_segment}/{target_id}/{uuid}.{ext}` (extract ext from file_name, default to "bin")
  7. Generate presigned PUT URL with 15-minute expiry using `aws_sdk_s3::presigning::PresigningConfig`
  8. Return `UploadSession { key, url: Some(presigned_url), part_urls: vec![], upload_id: None, part_count: 1 }`
- For files > 5 MB: return BAD_REQUEST with message "Multipart upload not yet supported" (temporary — removed in Task 5)

**Dependencies:** Task 3 (types and purpose registry).

**Acceptance criteria:**
- `cargo check` passes
- Valid request with 2 MB JPEG, purpose "avatar" → returns `UploadSession` with `url` set, `part_urls` empty
- Unknown purpose → BAD_REQUEST "Unknown upload purpose"
- File too large → BAD_REQUEST "File exceeds maximum size of {max} MB"
- Disallowed content type → BAD_REQUEST "File type not allowed. Accepted: {types}"
- Empty file name → BAD_REQUEST
- Unauthenticated → UNAUTHORIZED
- S3 not configured → INTERNAL "Upload service not configured"

**Backend impact:** `domains/uploads/mutation.rs`
**Frontend impact:** None.
**Migration impact:** None.

_Refs: Shared Req 1, 2, 4, 5, 6_

---

### Task 5: Multipart upload — initiation, completion, abort

**Purpose:** Extend `initiateUpload` to handle files > 5 MB via S3 multipart upload, and add the completion and abort resolvers.

**Scope:**
- Update `initiate_upload`: when `file_size > 5 MB`:
  1. Call S3 `CreateMultipartUpload` to get an upload ID
  2. Compute part count: `ceil(file_size / 5MB)`
  3. Generate presigned `UploadPart` URL for each part number (1..N), 15-min expiry
  4. Return `UploadSession { key, url: None, part_urls, upload_id: Some(id), part_count }`
- Remove the temporary "Multipart not yet supported" guard from Task 4
- Add `complete_multipart_upload` resolver:
  1. `require_auth()`
  2. Validate key starts with configured prefix
  3. Call S3 `CompleteMultipartUpload` with key, upload_id, and parts (part_number + etag)
  4. Return the final key as `String`
- Add `abort_multipart_upload` resolver:
  1. `require_auth()`
  2. Call S3 `AbortMultipartUpload` with key and upload_id
  3. Return `true`

**Dependencies:** Task 4 (single-part initiation exists).

**Acceptance criteria:**
- `cargo check` passes
- 12 MB file → returns `part_urls` with 3 entries, `upload_id` set, `url` is None
- `completeMultipartUpload` with valid parts → returns key
- `abortMultipartUpload` → returns true
- Both require authentication
- Key prefix validation prevents arbitrary S3 key manipulation

**Backend impact:** `domains/uploads/mutation.rs`
**Frontend impact:** None.
**Migration impact:** None.

_Refs: Shared Req 3, 7, 8, 9_

---

### Task 6: Patient attachment resolvers — add, query, delete

**Purpose:** Implement domain-specific resolvers for patient file attachments with PHI access controls and audit logging.

**Scope:**
- Add `add_patient_attachment` to `UploadMutation`:
  1. `require_auth_checked(pool)` — PHI
  2. Validate patient exists (`SELECT id FROM patients WHERE id = $1 AND status != 'archived'`); NOT_FOUND if missing/archived
  3. Validate `category` is one of: `xray`, `document`, `photo`, `other`; BAD_REQUEST otherwise
  4. Validate `key` starts with `{prefix}attachments/`
  5. INSERT into `patient_attachments` (s3_key, file_name, content_type, file_size, category, description, uploaded_by = current user)
  6. Generate presigned GET URL for the new row
  7. Audit log: action "created", resource_type "patient_attachment", resource_id = attachment UUID, resource_name = file_name
  8. Return `PatientAttachment` with all fields + URL
- Implement `patient_attachments(filter)` in `UploadQuery`:
  1. `require_auth_checked(pool)` — PHI
  2. SELECT from `patient_attachments` LEFT JOIN `users` ON `uploaded_by = users.id` WHERE `deleted_at IS NULL` AND `patient_id = $1`
  3. Optional filters: `category` (exact match), `search` (ILIKE on file_name)
  4. ORDER BY `created_at DESC`
  5. Generate presigned GET URL for each row (1-hour expiry)
  6. Audit log: action "accessed", resource_type "patient_attachment"
  7. Return `Vec<PatientAttachment>`
- Add `delete_patient_attachment` to `UploadMutation`:
  1. `require_auth_checked(pool)` — PHI
  2. Fetch attachment; NOT_FOUND if missing or `deleted_at IS NOT NULL`
  3. UPDATE `SET deleted_at = NOW()`
  4. Call `delete_object()` best-effort
  5. Audit log: action "deleted", resource_type "patient_attachment"
  6. Return `true`

**Dependencies:** Task 5 (upload mutation module complete), Task 1 (table exists).

**Acceptance criteria:**
- `cargo check` passes
- Add attachment with valid patient + key → inserts row, returns attachment with presigned GET URL
- Add attachment with archived patient → NOT_FOUND
- Add attachment with invalid category → BAD_REQUEST
- Query returns non-deleted attachments filtered by category/search, ordered by created_at DESC
- Delete sets `deleted_at`, calls `delete_object`, returns true
- All three operations use `require_auth_checked` and write audit logs
- Uploader name populated via LEFT JOIN

**Backend impact:** `domains/uploads/mutation.rs`, `domains/uploads/query.rs`
**Frontend impact:** None.
**Migration impact:** None.

_Refs: Patient mgmt Req 59, 60, 62, 63, 64, 65, 66_

---

### Task 7: Avatar resolver and User type integration

**Purpose:** Implement `setAvatar` and add `avatar_url` to the `User` GraphQL type across all user-returning queries.

**Scope:**
- Add `avatar_key: Option<String>` to `UserRow` in `auth/model.rs`
- Add `avatar_url: Option<String>` to `User` GraphQL type
- Change `User` construction from `UserRow`: instead of a plain `From` impl, add a method `UserRow::into_user(cdn_domain: &str) -> User` that computes `avatar_url` via `cdn_url()` when `avatar_key` is `Some`. Update all call sites.
- Update SELECT queries to include `avatar_key` in:
  - `auth/query.rs`: `me`, `users`
  - `auth/mutation.rs`: `login`, `accept_invite`, `change_password`, `update_profile`
  - `staff/query.rs`: `staff`, `staff_member`
- Add `set_avatar` to `UploadMutation`:
  1. `require_auth()`
  2. If `input.user_id` is `Some` and differs from self → `require_role("admin")`
  3. Validate key starts with `{prefix}avatars/`
  4. Fetch current `avatar_key` from `users` for target user
  5. UPDATE `users SET avatar_key = $1 WHERE id = $2`
  6. If old `avatar_key` was `Some` → call `delete_object()` best-effort
  7. Audit log: action "updated", resource_type "user", details "Avatar changed"
  8. Re-fetch and return updated `User` (with `avatar_url`)

**Dependencies:** Task 5 (upload mutation module), Task 1 (`avatar_key` column).

**Acceptance criteria:**
- `cargo check` passes
- `me` query returns `avatarUrl` when `avatar_key` is set, `null` when not
- `login` response includes `avatarUrl`
- `users` and `staff` queries include `avatarUrl` per user
- `setAvatar` own user → updates, returns User with CDN URL
- `setAvatar` other user as non-admin → FORBIDDEN
- `setAvatar` other user as admin → succeeds
- Replacing avatar deletes old S3 object (best-effort, doesn't fail mutation)
- Audit log written on avatar change

**Backend impact:** `auth/model.rs`, `auth/query.rs`, `auth/mutation.rs`, `staff/query.rs`, `domains/uploads/mutation.rs`
**Frontend impact:** None.
**Migration impact:** None.

_Refs: Auth-staff Req 41, 42, 43, 44, 45_

---

### Task 8: Frontend upload composable — single-part with progress

**Purpose:** Create the reusable `useFileUpload` composable with single-part upload support first. This is the MVP frontend path — functional end-to-end for files ≤ 5 MB.

**Scope:**
- Create `frontend/src/composables/useFileUpload.js`
- Implement `upload(file, purpose, targetId = null)`:
  1. Set `isUploading = true`, `progress = 0`, `error = null`, `uploadedKey = null`
  2. Call `initiateUpload` mutation via `gql()`
  3. If `session.url` is present (single-part): PUT file to presigned URL using `XMLHttpRequest`
     - Set `Content-Type` header to file's MIME type
     - Track progress via `xhr.upload.onprogress` → update `progress` (0–100)
     - On success: set `uploadedKey = session.key`
     - On HTTP error: set `error` with user-friendly message
  4. If `session.partUrls` is present (multipart): set `error = "Large file upload not yet supported"` (temporary — removed in Task 9)
  5. Finally: set `isUploading = false`
- Implement `abort()`: call `xhr.abort()` if in-flight, set `isUploading = false`
- Implement `reset()`: clear all reactive state to initial values
- Expose: `isUploading`, `progress`, `error`, `uploadedKey`, `upload`, `abort`, `reset`

**Dependencies:** Task 4 (backend single-part initiation must exist).

**Acceptance criteria:**
- `npm run build` passes
- Single-part upload: progress goes 0→100, `uploadedKey` is set on success
- Network error sets `error` with message
- `abort()` cancels in-flight XHR, sets `isUploading = false`
- `reset()` clears all state
- `isUploading` is true during upload, false after

**Backend impact:** None.
**Frontend impact:** New: `composables/useFileUpload.js`
**Migration impact:** None.

_Refs: Shared Req 14, 15_

---

### Task 9: Frontend upload composable — multipart, retry, cancellation

**Purpose:** Extend `useFileUpload` with multipart concurrent upload, retry logic, and multipart-aware cancellation.

**Scope:**
- Update `upload()` for multipart path (`session.partUrls` present):
  1. Slice file into 5 MB chunks (`file.slice(start, end)`)
  2. Upload parts concurrently with max 3 in-flight using a pool/queue pattern
  3. Each part: PUT chunk to its presigned URL via XHR, collect ETag from response header
  4. Track per-part loaded bytes; compute overall `progress` as `totalLoaded / file.size * 100`
  5. On part failure: retry up to 3 times with exponential backoff (1s, 2s, 4s)
  6. After all parts complete: call `completeMultipartUpload` mutation with key, uploadId, and parts array (partNumber + etag)
  7. On success: set `uploadedKey`
  8. On unrecoverable failure (3 retries exhausted): call `abortMultipartUpload`, set `error`
- Update `abort()`: cancel all in-flight XHRs, call `abortMultipartUpload` if multipart was in progress
- Remove the temporary "Large file upload not yet supported" guard from Task 8

**Dependencies:** Task 8 (single-part composable), Task 5 (backend multipart resolvers).

**Acceptance criteria:**
- `npm run build` passes
- Multipart upload (> 5 MB): progress tracks across parts, `uploadedKey` set after completion
- Max 3 concurrent part uploads at any time
- Failed part retries up to 3 times before aborting
- `abort()` during multipart cancels in-flight parts and calls `abortMultipartUpload`
- ETag correctly read from XHR response headers (requires S3 CORS `ExposeHeaders: ["ETag"]`)

**Backend impact:** None.
**Frontend impact:** `composables/useFileUpload.js`
**Migration impact:** None.

_Refs: Shared Req 16, 17, 18_

---

### Task 10: Patient attachments component and edit view tab

**Purpose:** Build the `PatientAttachments` Vue component and wire it into the patient edit view.

**Scope:**
- Create `frontend/src/components/patients/PatientAttachments.vue`:
  - Card layout: header ("Attachments" + "Upload File" button), filter bar, upload area, table, empty/loading states
  - Filter bar (standard pattern): category `<select>` (All / X-Ray / Document / Photo / Other) + search input
  - Upload area (toggled by button): file input (accept: image/jpeg,image/png,image/webp,application/pdf), category select, optional description, progress bar, cancel button. Uses `useFileUpload`. On completion: calls `addPatientAttachment` via `gql()`, reloads list, hides upload area.
  - Client-side pre-validation: check file.type against allowed list, file.size ≤ 20 MB. Show inline `alert alert-danger alert-dismissible` for invalid files. Do not call `initiateUpload`.
  - Table: `table table-vcenter table-hover table-nowrap card-table`. Columns: File (avatar icon + name), Category (badge), Size, Uploaded (date), By (name), Actions (w-1)
  - Category icon/color: xray → `ti-bone`/blue, document → `ti-file-text`/green, photo → `ti-photo`/purple, other → `ti-paperclip`/secondary
  - Row actions via `TableDropdown`: View (opens `a.url` in new tab), Download (`a.url` with download attr), Delete (text-danger)
  - Delete: confirmation via `AppModal`, calls `deletePatientAttachment`, reloads list
  - Loading state: spinner + "Loading attachments…"
  - Empty state: "No attachments yet." in `text-center text-secondary py-4`
  - Props: `patientId` (String)
- Update `PatientEditView.vue`:
  - Add `{ id: 'attachments', label: 'Attachments', icon: 'paperclip' }` to tabs array between 'charting' and 'records'
  - Add `<PatientAttachments v-else-if="activeTab === 'attachments'" :patient-id="route.params.id" />` in tab content
  - Import component

**Dependencies:** Task 8 (composable — single-part is sufficient for MVP), Task 6 (backend resolvers).

**Acceptance criteria:**
- `npm run build` passes
- Tab appears between Dental Chart and Treatment Records
- Upload: select file → validates → progress → calls addPatientAttachment → appears in list
- Invalid file type/size → inline error, no upload initiated
- Category filter and search filter work
- View opens presigned URL in new tab
- Delete shows modal → confirms → removes from list
- Empty and loading states render correctly

**Backend impact:** None.
**Frontend impact:** New: `components/patients/PatientAttachments.vue`. Modified: `views/patients/PatientEditView.vue`.
**Migration impact:** None.

_Refs: Patient mgmt Req 68, 69, 70, 71_

---

### Task 11: Avatar upload component, auth store, and sidebar

**Purpose:** Build the `AvatarUpload` component and integrate avatar display across auth store and sidebar.

**Scope:**
- Create `frontend/src/components/ui/AvatarUpload.vue`:
  - Circular avatar: `<img>` if `currentUrl`, else initials in styled `<span class="avatar">`
  - Hover overlay with `ti-camera` icon, click triggers hidden `<input type="file" accept="image/jpeg,image/png,image/webp">`
  - Client-side validation: type check, size ≤ 10 MB, inline error below avatar
  - Progress overlay: spinner + percentage, shown during upload
  - Uses `useFileUpload` composable
  - On completion: emits `uploaded(key)` event
  - Props: `currentUrl` (String), `initials` (String), `userId` (String, optional), `size` (String, default 'xl')
  - Minimal scoped styles for hover overlay and progress (justified — no Tabler pattern exists)
- Update `stores/auth.js`:
  - Add `avatarUrl` to user field mapping in `me` and `login` GraphQL query strings
  - Add computed `initials` if not already present
  - Add `async updateAvatar(key)` action: calls `setAvatar` mutation, then `fetchMe()` to refresh
- Update `AppSidebar.vue`:
  - Replace `auth.user?.avatar` with `auth.user?.avatarUrl` in both mobile and desktop sections

**Dependencies:** Task 8 (composable), Task 7 (backend resolver + avatarUrl in User type).

**Acceptance criteria:**
- `npm run build` passes
- AvatarUpload shows current avatar or initials
- Hover shows camera overlay; click opens file picker
- Invalid file → error shown, no upload
- Upload shows progress → emits `uploaded(key)` on success
- Auth store `user.avatarUrl` populated from `me`/`login`
- `updateAvatar(key)` calls `setAvatar` and refreshes user
- Sidebar shows avatar image when set, initials when not

**Backend impact:** None.
**Frontend impact:** New: `components/ui/AvatarUpload.vue`. Modified: `stores/auth.js`, `components/layout/AppSidebar.vue`.
**Migration impact:** None.

_Refs: Auth-staff Req 43, 47, 48_

---

### Task 12: Backend verification and frontend build check

**Purpose:** Full compilation verification and manual end-to-end smoke test.

**Scope:**
- Run `./migrate.sh` + `cargo run --bin seed` — must complete
- Run `cargo check` — zero errors
- Run `npm run build` — zero errors
- Verify GraphQL introspection shows all new types and resolvers
- Manual smoke test:
  1. Upload small attachment (< 5 MB JPEG) → verify in list with presigned URL
  2. Upload large attachment (> 5 MB PDF) → verify multipart progress → verify in list
  3. Reject invalid file type (.txt) and oversized file (> 20 MB) client-side
  4. Filter attachments by category and search
  5. Delete attachment → confirm removal
  6. Upload avatar → verify sidebar updates
  7. Replace avatar → verify old one replaced
  8. Abort mid-upload → verify cancellation

**Dependencies:** All previous tasks (1–11).

**Acceptance criteria:**
- `cargo check` passes
- `npm run build` passes
- All 8 smoke test scenarios pass
- No console errors during upload flows
- Presigned GET URLs load attachments
- CDN URLs display avatars in sidebar

**Backend impact:** Verification only.
**Frontend impact:** Verification only.
**Migration impact:** None.

---

## Deferred Items

These are intentionally excluded from the MVP and tracked here for future work:

1. **Orphaned upload cleanup:** If a user calls `initiateUpload` but never completes the domain mutation (addPatientAttachment/setAvatar), the S3 object exists but has no database reference. Mitigation: S3 lifecycle rule aborts incomplete multipart uploads after 1 day. For completed single-part uploads that are never linked, a periodic cleanup job could scan S3 for keys not referenced in any table. Low priority — orphaned files cost storage but pose no functional or security risk.

2. **Drag-and-drop in PatientAttachments:** The upload area uses a file input. Drag-and-drop can be added as a UX enhancement by listening to `dragover`/`drop` events on the upload area div. Not blocking for MVP.

3. **Bulk attachment upload:** Uploading multiple files at once. Requires queuing multiple `useFileUpload` instances. Not needed for MVP.

4. **Attachment pagination:** Current query returns all non-deleted attachments for a patient (no pagination). Acceptable for MVP since attachments per patient are typically < 100. Add pagination if usage patterns show otherwise.

5. **Avatar in StaffView cards:** StaffView currently shows initials. Integrating `AvatarUpload` into the staff edit modal and showing avatars on staff cards is a follow-up.

## Notes

- Tasks 1–3 are foundation (can be done in parallel where noted)
- Tasks 4–5 are backend upload core (single-part first, then multipart)
- Tasks 6–7 are backend domain resolvers (can be done in parallel)
- Tasks 8–9 are frontend upload core (single-part first, then multipart)
- Tasks 10–11 are frontend domain UI (can be done in parallel)
- Task 12 is verification
- Each task leaves the codebase in a compilable state
- S3 bucket CORS must expose `ETag` header for multipart to work
- `XMLHttpRequest` used for upload progress (`fetch` doesn't support `upload.onprogress`)
- `S3_BUCKET` and `CDN_DOMAIN` default to empty — features are dormant until configured
