# Requirements — S3 Presigned URL Upload Infrastructure

## Goal

Provide a reusable, secure file upload system using S3 presigned URLs with multipart support, served via CloudFront for public files and S3 presigned GET URLs for protected files. The backend generates short-lived presigned URLs; the frontend uploads directly to S3 (bypassing the backend for file data). This is shared infrastructure — domain-specific rules (what gets uploaded, who can access it, how it's stored) are defined in the consuming domain specs.

**Consumers:**
- Patient attachments — see `.kiro/specs/domains/patient-management/`
- User avatars — see `.kiro/specs/domains/auth-staff/`

## Actors / Roles

- **Any authenticated user** — can initiate uploads, complete/abort multipart uploads
- **System** — generates presigned URLs, manages multipart lifecycle, constructs read URLs

## User Stories

- As a developer, I want a reusable composable so I can add file uploads to any feature
- As a user, I want to see upload progress for large files so I know the upload is working

## Functional Requirements

### Presigned URL Generation (Backend)

1. WHEN an authenticated user calls `initiateUpload`, THE SYSTEM SHALL validate the file metadata (name, size, content type) against the purpose-specific rules and return an `UploadSession` containing a unique upload key and presigned URL(s).
2. WHEN the file size is ≤ 5 MB, THE SYSTEM SHALL generate a single presigned PUT URL (single-part upload).
3. WHEN the file size is > 5 MB, THE SYSTEM SHALL create an S3 multipart upload, compute the number of parts (5 MB each), and return presigned URLs for each part along with the S3 upload ID.
4. THE SYSTEM SHALL enforce a maximum file size and allowed content types per upload purpose. Purpose-specific limits are defined by the consuming domain specs.
5. Presigned URLs SHALL expire after 15 minutes (900 seconds).
6. THE SYSTEM SHALL require authentication for all upload-related mutations.

### Multipart Completion (Backend)

7. WHEN all parts of a multipart upload have been uploaded to S3, the client SHALL call `completeMultipartUpload` with the upload ID and ETags for each part.
8. THE SYSTEM SHALL call S3 CompleteMultipartUpload and return the final object key.
9. WHEN a multipart upload is abandoned, the client MAY call `abortMultipartUpload` to clean up S3 resources.

### Upload Purpose Registry

10. THE SYSTEM SHALL maintain a purpose registry that maps purpose strings to configuration: max file size, allowed content types, and storage path segment.
11. Current purposes:
    - `attachment` — 20 MB max, JPEG/PNG/WebP/PDF, path: `attachments/{entity_id}/`
    - `avatar` — 10 MB max, JPEG/PNG/WebP, path: `avatars/{entity_id}/`
12. New purposes can be added by extending the registry without changing the upload infrastructure.

### Read Access Models

13. THE SYSTEM SHALL support two read access models, selected by the consuming domain:
    - **Public (CDN):** File URL constructed as `{CDN_DOMAIN}/{key}`. Used for non-sensitive files (avatars).
    - **Protected (presigned GET):** S3 presigned GET URL with 1-hour expiry. Used for PHI/sensitive files (patient attachments).

### File Upload (Frontend — Reusable Composable)

14. THE SYSTEM SHALL provide a `useFileUpload` composable that handles the full upload lifecycle: initiate → upload to S3 → complete multipart (if needed) → return the final key.
15. The composable SHALL expose reactive state: `isUploading`, `progress` (0–100), `error`, `uploadedKey`.
16. For multipart uploads, the composable SHALL upload parts concurrently (max 3 concurrent) and track per-part progress to compute overall progress.
17. The composable SHALL retry failed part uploads up to 3 times with exponential backoff before reporting an error.
18. The composable SHALL support cancellation via an `abort()` method that cancels in-flight requests and calls `abortMultipartUpload` on the backend.

### Configuration (Backend)

19. THE SYSTEM SHALL read S3 and CDN configuration from environment variables: `S3_BUCKET`, `S3_REGION`, `S3_PREFIX` (default: `uploads/`), `CDN_DOMAIN`.
20. THE SYSTEM SHALL NOT require AWS credentials in env vars when running on Lambda (uses IAM role). For local dev, standard AWS credential chain applies.
21. `CDN_DOMAIN` SHALL be used to construct public read URLs. `S3_BUCKET` and `S3_REGION` SHALL be used for presigned URL generation (uploads and protected reads).

## Validation Rules

- File name: non-empty, max 255 characters
- File size: > 0 bytes, ≤ max size for the upload purpose
- Content type: must be in the allowed list for the upload purpose
- Upload key: must start with the configured prefix
- Upload ID for complete/abort: must be a valid S3 multipart upload ID

## Permissions

| Operation | Minimum Role |
|---|---|
| `initiateUpload` | Any authenticated |
| `completeMultipartUpload` | Any authenticated |
| `abortMultipartUpload` | Any authenticated |

Domain-specific operations (addPatientAttachment, setAvatar, etc.) have their own permission rules defined in their respective domain specs.

## Error Handling

| Condition | Error Code | Message |
|---|---|---|
| File too large | `BAD_REQUEST` | "File exceeds maximum size of {max} MB" |
| Invalid content type | `BAD_REQUEST` | "File type not allowed. Accepted: {types}" |
| Unknown upload purpose | `BAD_REQUEST` | "Unknown upload purpose" |
| Upload session expired | `BAD_REQUEST` | "Upload session has expired" |
| S3 error | `INTERNAL` | "Upload failed. Please try again." |
| Invalid upload key | `BAD_REQUEST` | "Invalid upload key" |

## Non-Functional Requirements

- Presigned URLs keep file data off the backend — no proxy, no memory pressure
- Multipart threshold at 5 MB balances S3 minimum part size with practical upload chunking
- 3 concurrent part uploads balance throughput with browser connection limits
- Retry with backoff handles transient network issues without overwhelming S3
