---
inclusion: manual
---

# Security & Compliance Standards

## Compliance Baseline

- **Primary**: Philippine Data Privacy Act of 2012 (RA 10173) and its Implementing Rules and Regulations (IRR)
- **Future-readiness**: HIPAA (US) for potential market expansion
- **Default rule**: PH DPA requirements apply to all deployments. HIPAA-oriented safeguards are an additional stricter layer for future US-facing deployments.
- **Sensitivity rule**: All patient, appointment, treatment, billing, prescription, document, and user-account data is treated as sensitive personal information by default.

---

## Philippine Data Privacy Act (RA 10173)

### Roles

- **Personal Information Controller (PIC)**: The dental clinic entity that determines the purpose and means of processing personal data.
- **Personal Information Processor (PIP)**: The system (GC Dental System) and its developer/operator, processing data on behalf of the clinic.

### Data Classification

| Category | Examples in this system |
|----------|----------------------|
| Personal information (PI) | Name, contact number, email, address, birthdate, gender, civil status |
| Sensitive personal information (SPI) | Health/medical history, dental history, treatment records, dental charts, prescriptions, informed consent, government IDs, billing records tied to health services |
| Privileged information | Court orders, tax records (not currently in scope) |

### Data Subject Rights

The system must support or not obstruct the following rights:

- **Right to be informed** — Privacy notice at data collection (patient registration)
- **Right to access** — Patients can request their records
- **Right to object** — Patients can object to processing (workflow: flag account, cease non-essential processing)
- **Right to erasure/blocking** — Soft-delete and access revocation (subject to legal retention requirements)
- **Right to rectification** — Patients can request correction of inaccurate data
- **Right to data portability** — Export patient data in structured format on request
- **Right to damages** — Legal remedy (out of system scope, but system must not obstruct evidence)
- **Right to file a complaint** — With the National Privacy Commission (NPC)

### Processing Principles

- **Transparency**: Privacy notice presented at collection. Clear purpose statement for each data category.
- **Legitimate purpose**: Processing only for declared clinic operations (patient care, billing, scheduling, compliance).
- **Proportionality**: Collect only what is necessary for the declared purpose. Do not collect data speculatively.

### Lawful Basis & Consent

Processing of sensitive personal information must have a documented lawful basis under RA 10173 and its IRR. Where consent is used, it must be freely given, specific, informed, and evidenced by written, electronic, or recorded means.

- Consent is documented via the informed consent step in the patient registration wizard
- Consent records are immutable (signatures cannot be modified after submission)
- The system must support consent withdrawal workflow (flag patient record, cease non-essential processing)
- Other lawful bases (e.g., vital interests, legal obligation, legitimate interests of the controller) may apply for specific processing activities — document the basis per activity

### Collection Limitation & Data Minimization

- Collect only fields required for clinical and billing operations
- Do not add fields "just in case" — review new fields against necessity before implementation
- Optional fields must be clearly optional in the UI
- Do not collect data beyond what the declared purpose requires

### Retention & Secure Disposal

- Retain clinical records according to applicable DOH, PRC, clinic policy, and legal requirements. Do not hardcode a retention period until confirmed by legal/compliance review.
- Retain audit logs minimum 6 years (configurable in `clinic_settings`)
- Retain financial records per BIR requirements
- Soft-delete only — hard deletion requires documented retention policy expiry and legal sign-off
- Disposal must be irreversible (crypto-erase or physical destruction for backups)
- Automated purge (`purgeOldAuditLogs`) respects configured retention period; admin-only access

### Security Measures — Organizational

- Designate a Data Protection Officer (DPO) or responsible person at the clinic level
- Staff training on data privacy obligations (clinic responsibility; system provides role-based access to enforce least privilege)
- Access limited to role-based need-to-know (enforced by backend authorization)
- Incident response procedures documented and tested
- Conduct a Privacy Impact Assessment (PIA) for patient data processing, especially before adding new modules, integrations, third-party processors, analytics, exports, or document upload features

### Security Measures — Physical

- Server/cloud infrastructure in secured facilities (AWS regions with compliance certifications)
- Workstation access controls at clinic level (out of system scope, but document expectation in deployment guide)

### Security Measures — Technical

- Encryption at rest: RDS (AES-256), S3 (SSE-S3 minimum, SSE-KMS preferred for sensitive data)
- Encryption in transit: TLS everywhere (API Gateway terminates TLS; S3 bucket policies deny non-TLS)
- Access control: role-based, least privilege, enforced in backend resolvers
- Authentication: Argon2id hashing, JWT with session invalidation on password change
- Audit logging: all access to SPI logged with user, timestamp, action, resource type, resource ID
- Intrusion detection: rate limiting, login attempt tracking, account lockout after 5 failures
- Backup encryption: database backups encrypted at rest
- Query limits: depth 10, complexity 500 (prevents resource exhaustion)
- Introspection disabled in production (prevents schema leakage)

### Breach / Security Incident Management

- **Detect**: Audit logs, login attempt monitoring, anomaly detection
- **Contain**: Session invalidation, account lockout, credential rotation
- **Notify**: NPC and affected data subjects within 72 hours if breach involves SPI and poses risk of harm (per NPC Circular 16-03)
- **Document**: Incident log with timeline, scope, affected data subjects, remediation steps
- **Review**: Post-incident review to update security measures and PIA

### Vendor / Third-Party Processor Controls

- AWS as sub-processor: covered by AWS Data Processing Addendum and compliance certifications
- SES for email: notification-only — no SPI in email content
- No third-party analytics or tracking that processes patient data without a data sharing agreement
- Data processing agreements (or equivalent contractual safeguards) required for any new vendor or sub-processor
- Evaluate new vendors against NPC guidelines before integration

---

## HIPAA-Oriented Safeguards (Future US Readiness)

### Authentication

- **Password hashing**: Argon2id (algorithm v0x13, m=4096 KiB, t=3, p=1) via `argon2` 0.5. Salt generated per-password with `OsRng`. Password length: minimum 12 characters, maximum 128 characters.
- **JWT**: HS256 via `jsonwebtoken` 10.3. Claims: `sub` (user UUID), `name`, `role`, `iat`, `exp`. Default expiry 24h. Secret minimum 32 characters enforced at startup.
- **Rate limiting**: `login_attempts` table tracks per-email failures. After 5 failures within 900s, account is locked out.
- **Timing-safe login**: When user is not found, Argon2 verify runs against a dummy hash to prevent email enumeration.
- **Session invalidation**: `password_changed_at` column on `users`. Tokens with `iat` before this timestamp are rejected.
- **Cookie mode** (optional): Token moved to `HttpOnly; Secure; SameSite=Strict` cookie. JS never sees the raw JWT.
- **Invite flow**: Cryptographically secure 256-bit random token via `OsRng`. Only SHA-256 hash stored. Single-use, time-limited (48h default). Constant-time comparison.

### Authorization

Four-level role hierarchy enforced in `AppContext`:

| Check | Who passes |
|-------|-----------|
| `require_auth_checked(pool)` | Any authenticated user (with revocation check) |
| `require_role("dentist")` | dentist, admin, owner |
| `require_role("admin")` | admin, owner |
| `require_owner()` | owner only |

- All protected resolvers must use `require_auth_checked(pool)` (async, includes password-change revocation check).
- Public resolvers: `login`, `acceptInvite`, `forgotPassword`, `resetPassword`. All others are protected.
- Frontend route guards use `meta.minRole` — but backend always re-validates.

### Data Protection

- **SPI resolvers** must use `require_auth_checked(pool)` — not the sync `require_auth()`.
- **GraphQL output types** never expose `password_hash`, `invite_token`, or `invite_expires_at`.
- **Money**: stored as `BIGINT` cents. Server computes all derived values — never trusts client-submitted totals.
- **Soft deletes only**: No hard deletes on clinical or financial data.
- **Introspection disabled** in production.
- **Query limits**: depth 10, complexity 500.

### Validation

- Input validation is inline in resolvers — no shared validation middleware.
- Role values validated against allowlist: `["owner", "admin", "dentist", "staff"]`.
- Email normalized to lowercase before storage and lookup.
- Duplicate email check before user creation (returns `CONFLICT`).
- Cross-record integrity validated in transactions.

### API Security

- Single `/graphql` endpoint. No REST surface except `/health` and `/auth/logout`.
- CORS configured via `CORS_ORIGIN` env var. Cookie mode requires explicit origin (not `*`).
- Lambda: 5 max DB connections, 5s acquire timeout, 30s function timeout.
- API Gateway handles TLS termination. Lambda runs in VPC with RDS security groups.

### Logging / Auditing

- `audit()` helper writes to `audit_logs` table after every mutation and SPI access.
- Actions tracked: `created`, `updated`, `deleted`, `accessed` (SPI reads), `login`, `logout`, `password_changed`, `invited`.
- Each entry records: `user_id`, `user_name`, `action`, `resource_type`, `resource_id`, `resource_name`, `details`.
- Login attempts (success and failure) recorded in `login_attempts` table.
- Retention: 6 years (2190 days) default, configurable. Purge via `purgeOldAuditLogs` (admin only).
- Audit writes are non-fatal (`let _ = audit(...).await`) — logging failure never blocks the primary operation.

### SPI Handling

- **Email is notification-only.** Email content must never contain SPI (patient names, health data, appointment details).
- **S3 event payloads must not contain SPI.** Only operational metadata in event jobs.
- **Logs must not contain SPI.** Use `correlation_id` for tracing. Never log patient names, health conditions, or treatment details.
- **Config must not contain SPI.** Environment variables store operational configuration only.

### AWS Resource Security

- **S3 encryption**: All buckets use encryption at rest (SSE-S3 minimum, SSE-KMS preferred for events bucket).
- **S3 TLS enforcement**: Bucket policies deny non-TLS requests.
- **S3 public access**: Block all public access on all buckets.
- **S3 lifecycle**: Events bucket auto-deletes processed jobs after 1–7 days.
- **IAM least privilege**: API Lambda gets `s3:PutObject` on events prefix only. Mailer Lambda gets `s3:GetObject` + `s3:DeleteObject` + `ses:SendEmail`. No wildcard permissions.
- **BAA**: AWS account must be covered by a signed Business Associate Agreement for HIPAA-eligible services.

### AWS Security Hub Alignment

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

---

## Implementation Rules

1. Every new resolver that reads patient data must call `require_auth_checked(pool)` and `audit()` with action `"accessed"`.
2. Every new mutation must call `audit()` after successful commit.
3. Never expose `password_hash`, `invite_token_hash`, or internal IDs in GraphQL output types.
4. Never log raw invite tokens, passwords, JWT secrets, or database credentials.
5. Never hard-delete clinical or financial records.
6. Never trust client-submitted monetary totals — always compute server-side.
7. Never store money as floating-point — always `BIGINT` cents.
8. New role-restricted operations must enforce authorization in the backend resolver, not only in frontend route guards.
9. Treat all patient, appointment, treatment, billing, prescription, document, and user-account data as sensitive personal information by default.
10. PH Data Privacy Act requirements apply to all deployments. HIPAA safeguards are additive for US-facing deployments.
11. Conduct a Privacy Impact Assessment before adding new modules, integrations, third-party processors, analytics, exports, or document upload features.
12. Processing of SPI must have a documented lawful basis. Where consent is used, it must be freely given, specific, informed, and evidenced.
