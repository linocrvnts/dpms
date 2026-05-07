---
inclusion: manual
---

# Security Standards

## Authentication

- **Password hashing**: Argon2id (algorithm v0x13, m=4096 KiB, t=3, p=1) via `argon2` 0.5. Salt generated per-password with `OsRng`. Password length: minimum 12 characters, maximum 128 characters. User-friendly validation messages.
- **JWT**: HS256 via `jsonwebtoken` 10.3 (rust_crypto backend). Claims: `sub` (user UUID), `name`, `role`, `iat`, `exp`. Default expiry 24h. Secret minimum 32 characters enforced at startup.
- **Rate limiting**: `login_attempts` table tracks per-email failures. After 5 failures within 900s (configurable), account is locked out. Blocked attempts are still recorded for audit visibility.
- **Timing-safe login**: When user is not found, Argon2 verify runs against a dummy hash to prevent email enumeration via response timing.
- **Session invalidation**: `password_changed_at` column on `users`. Tokens with `iat` before this timestamp are rejected by `claims_checked()`. Changing password invalidates all existing sessions.
- **Cookie mode** (optional): Login response intercepted in `main.rs` — token moved to `HttpOnly; Secure; SameSite=Strict` cookie, stripped from response body. JS never sees the raw JWT.
- **Invite flow**: Token-only (no temporary passwords). Cryptographically secure 256-bit random token generated via `OsRng`. Only the SHA-256 hash is stored in `invite_token_hash`. Raw token appears once in the admin response and the invite email link. Token is single-use (hash cleared after acceptance) and time-limited (48h default, configurable via `INVITE_EXPIRY_SECS`). Constant-time comparison for hash validation. Invited users cannot log in until they accept. Rate-limited accept attempts.

## Authorization

Four-level role hierarchy enforced in `AppContext`:

| Check | Who passes |
|-------|-----------|
| `require_auth_checked(pool)` | Any authenticated user (with revocation check) |
| `require_role("dentist")` | dentist, admin, owner |
| `require_role("admin")` | admin, owner |
| `require_owner()` | owner only |

- **All protected resolvers** must use `require_auth_checked(pool)` (async, includes password-change revocation check). The synchronous `require_auth()` is deprecated.
- **Public resolvers** (no authentication): `login`, `acceptInvite`, `forgotPassword`, `resetPassword`. All other resolvers are protected by default.
- Inviting owner/admin accounts requires owner. Inviting dentist/staff requires admin+.
- Frontend route guards use `meta.minRole` — but backend always re-validates. Never trust frontend-only checks.
- Admin-only routes: staff management, payroll, audit log, audit purge.

## Data Protection

- **PHI resolvers** must use `require_auth_checked(pool)` (async, includes revocation check) — not the sync `require_auth()`.
- **GraphQL output types** (`SimpleObject`) never expose `password_hash`, `invite_token`, or `invite_expires_at`. The `User` struct explicitly omits these via `From<UserRow>`.
- **Money**: stored as `BIGINT` cents. Server computes all derived values (subtotals, line totals) — never trusts client-submitted totals.
- **Soft deletes only**: No hard deletes on clinical or financial data. Use `is_active`, `status`, or `deleted_at`.
- **Introspection disabled** in production (`DISABLE_INTROSPECTION=true`) to prevent schema leakage.
- **Query limits**: depth 10, complexity 500 — prevents resource exhaustion via deeply nested queries.

## Validation

- Input validation is inline in resolvers — no shared validation middleware.
- Role values validated against allowlist: `["owner", "admin", "dentist", "staff"]`.
- Email normalized to lowercase before storage and lookup.
- Duplicate email check before user creation (returns `CONFLICT`).
- Cross-record integrity validated in transactions (e.g. all treatment records must belong to same patient before invoice generation).

## API Security

- Single `/graphql` endpoint. No REST surface except `/health` and `/auth/logout`.
- CORS configured via `CORS_ORIGIN` env var. Cookie mode requires explicit origin (not `*`).
- Lambda: 5 max DB connections, 5s acquire timeout, 30s function timeout — prevents connection exhaustion.
- API Gateway handles TLS termination. Lambda runs in VPC with RDS security groups.

## Logging / Auditing

- `audit()` helper writes to `audit_logs` table after every mutation and PHI access.
- Actions tracked: `created`, `updated`, `deleted`, `accessed` (PHI reads), `login`, `logout`, `password_changed`, `invited`.
- Each entry records: `user_id`, `user_name`, `action`, `resource_type`, `resource_id`, `resource_name`, `details`.
- Login attempts (success and failure) recorded in `login_attempts` table with timestamps.
- Retention: 6 years (2190 days) default, configurable in `clinic_settings`. Purge via `purgeOldAuditLogs` (admin only).
- Audit writes are **non-fatal** (`let _ = audit(...).await`) — a logging failure never blocks the primary operation.

## Rules

1. Every new resolver that reads patient data must call `require_auth_checked(pool)` and `audit()` with action `"accessed"`.
2. Every new mutation must call `audit()` after successful commit.
3. Never expose `password_hash`, `invite_token_hash`, or internal IDs in GraphQL output types.
4. Never log raw invite tokens, passwords, JWT secrets, or database credentials.
5. Never hard-delete clinical or financial records.
6. Never trust client-submitted monetary totals — always compute server-side.
7. Never store money as floating-point — always `BIGINT` cents.
8. New role-restricted operations must enforce authorization in the backend resolver, not only in frontend route guards.

## HIPAA — PHI Handling

- **Email is notification-only.** Email content must never contain PHI (patient names, health data, appointment details). Invite emails contain only: inviter name, clinic name, role, and a secure link.
- **S3 event payloads must not contain PHI.** The `EmailJob` struct and any future event payloads stored in the events bucket (`gcds-events-<env>`) must contain only operational metadata — never patient-identifiable information.
- **Logs must not contain PHI.** Use `correlation_id` for tracing across services. Never log patient names, health conditions, or treatment details. Never log secrets, tokens, or credentials.
- **Config must not contain PHI.** Environment variables and `.env` files store operational configuration only.

## HIPAA — AWS Resource Security

- **S3 encryption**: All buckets must use encryption at rest (SSE-S3 minimum, SSE-KMS preferred for events bucket).
- **S3 TLS enforcement**: Bucket policies must deny non-TLS requests (`aws:SecureTransport = false`).
- **S3 public access**: Block all public access on all buckets. No public ACLs, no public bucket policies.
- **S3 lifecycle**: Events bucket should have lifecycle rules to auto-delete processed jobs after a short retention period (1–7 days).
- **IAM least privilege**: API Lambda gets `s3:PutObject` on events bucket prefix only. Mailer Lambda gets `s3:GetObject` + `s3:DeleteObject` + `ses:SendEmail`. No wildcard permissions.
- **BAA**: AWS account must be covered by a signed Business Associate Agreement for HIPAA-eligible services (S3, SES, Lambda, RDS, CloudWatch).

## AWS Security Hub Alignment

All AWS resources must align with:
- AWS Foundational Security Best Practices
- CIS AWS Foundations Benchmark (where applicable)

General rules:
- Enable encryption at rest (prefer SSE-KMS for sensitive data)
- Enforce TLS for all data in transit
- Block all public access to S3 unless explicitly required
- Disable ACLs (use BucketOwnerEnforced)
- Apply least-privilege IAM policies
- Avoid wildcard permissions
- Enable logging and monitoring where applicable
- Apply lifecycle policies to minimize data retention

S3-specific:
- Separate public and private buckets
- Do not store PHI in public-accessible paths
- Private buckets must not be exposed via public CloudFront