# Data Protection Impact Assessment (DPIA)

| Field | Value |
|-------|-------|
| Document version | 1.0 |
| Date | 2026-05-07 |
| Status | Draft |
| Next review date | 2027-05-07 |
| Prepared by | _[Name / Role]_ |
| DPO review | _Pending_ |

---

## 1. System Overview

**System name:** GC Dental Clinic Management System

**Description:** A web-based dental clinic management platform serving Philippine dental clinics. The system handles patient registration, dental charting, appointment scheduling, treatment records, billing/invoicing, staff management, attendance, payroll, and inventory across multiple branch locations.

**Architecture:** Single-page Vue 3 frontend communicating with a Rust backend (async-graphql) deployed as AWS Lambda, backed by PostgreSQL (RDS). File uploads use S3 presigned URLs. Email delivery via Amazon SES.

---

## 2. Data Categories

| Category | Examples |
|----------|----------|
| Patient identity | Full name, date of birth, sex, address, contact number, email |
| Clinical records | Dental chart (FDI odontogram), medical history, dental history, treatment records, informed consent forms |
| Financial records | Invoices, payment history, payment method details |
| Staff/employee data | Name, contact details, role, daily rate, attendance, payroll |
| Authentication data | Email, hashed passwords (Argon2id), JWT tokens |
| Audit logs | User actions, timestamps, IP addresses |
| Uploaded files | Patient avatars, consent signature images |

---

## 3. Sensitive Personal Information Processed

The following are classified as sensitive under the Philippine Data Privacy Act (DPA) of 2012 and relevant international frameworks:

- **Health information:** Medical history, dental history, dental chart conditions, treatment procedures performed, prescribed medications
- **Biometric-adjacent data:** Digital consent signatures
- **Financial information:** Payment records, billing details, staff salary/daily rates

All sensitive personal information is subject to heightened access controls, encryption, and audit logging.

---

## 4. Processing Purposes

| Purpose | Lawful basis |
|---------|--------------|
| Patient registration and identification | Consent / Contract performance |
| Clinical treatment planning and record-keeping | Vital interest / Legal obligation (health records retention) |
| Appointment scheduling | Contract performance |
| Billing and invoicing | Contract performance / Legal obligation |
| Staff attendance and payroll | Contract performance (employment) / Legal obligation |
| Audit logging | Legal obligation (Philippine Data Privacy Act / RA 10173 baseline; HIPAA-ready for future US deployment) |
| Email notifications | Legitimate interest / Consent |
| Analytics and dashboard reporting | Legitimate interest (aggregated, non-identifiable) |

---

## 5. Lawful Basis

Primary legal frameworks:

- **Philippine Data Privacy Act of 2012 (RA 10173)** — primary governing law
- **NPC Circular 2016-01** (Security of Personal Information)
- **HIPAA (minimum standard)** — adopted as baseline for health data handling

Processing relies on:
1. **Consent** — patients provide informed consent during registration (wizard step 4, immutable signatures)
2. **Contract performance** — necessary for delivering dental services
3. **Legal obligation** — health record retention requirements, tax/financial record-keeping
4. **Vital interest** — emergency clinical decisions

---

## 6. Data Flow Diagram

```
┌─────────────┐       HTTPS/TLS 1.2+       ┌──────────────────┐
│  Browser    │ ◄─────────────────────────► │  CloudFront CDN  │
│  (Vue SPA)  │                             │  (Static assets) │
└─────────────┘                             └──────────────────┘
       │
       │  GraphQL over HTTPS
       ▼
┌──────────────────┐         ┌─────────────────────┐
│  API Gateway     │ ──────► │  AWS Lambda (Rust)   │
│  (Regional)      │         │  Backend service     │
└──────────────────┘         └─────────────────────┘
                                    │         │
                         ┌──────────┘         └──────────┐
                         ▼                               ▼
              ┌─────────────────┐             ┌──────────────────┐
              │  Amazon RDS     │             │  Amazon S3       │
              │  (PostgreSQL)   │             │  (File uploads)  │
              │  Encrypted      │             │  (Encrypted)     │
              └─────────────────┘             └──────────────────┘
                                                        │
                                              ┌─────────┴────────┐
                                              ▼                  ▼
                                   ┌──────────────┐   ┌──────────────┐
                                   │  SES (Email) │   │  Lambda      │
                                   │              │   │  (Mailer)    │
                                   └──────────────┘   └──────────────┘
```

---

## 7. AWS / Data Hosting Region

| Resource | Region | Justification |
|----------|--------|---------------|
| RDS (PostgreSQL) | _[e.g., ap-southeast-1]_ | Proximity to Philippine users, data sovereignty |
| S3 (uploads) | _[e.g., ap-southeast-1]_ | Co-located with compute |
| Lambda (backend) | _[e.g., ap-southeast-1]_ | Low latency |
| SES (email) | _[e.g., ap-southeast-1]_ | Regional availability |
| CloudFront | Global edge | Static asset delivery only, no PII cached |

All persistent data (database, file storage) resides within a single AWS region. No cross-region replication of personal data is configured unless explicitly documented.

For full details on cross-border transfer mechanisms and AWS processor relationship, see [Cross-Border Data Transfer Documentation](./cross-border-data-transfer.md).

---

## 8. Third-Party Processors

| Processor | Service | Data shared | DPA in place? |
|-----------|---------|-------------|---------------|
| Amazon Web Services (AWS) | Infrastructure (RDS, Lambda, S3, SES, CloudFront) | All system data (encrypted at rest and in transit) | _[Yes/Pending]_ |
| _[Domain registrar]_ | DNS | None (routing only) | N/A |
| _[Add others as applicable]_ | | | |

**Note:** No patient data is shared with analytics providers, advertising networks, or any party beyond what is listed above.

---

## 9. Risks to Data Subjects

| # | Risk | Likelihood | Impact | Overall |
|---|------|-----------|--------|---------|
| 1 | Unauthorized access to clinical records | Medium | High | High |
| 2 | Data breach exposing patient PII/PHI | Low | Critical | High |
| 3 | Insider threat (staff accessing records without need) | Medium | High | High |
| 4 | Loss of data availability (service outage) | Low | Medium | Low |
| 5 | Inadequate consent — patient unaware of processing | Low | Medium | Medium |
| 6 | Excessive data retention beyond legal requirement | Low | Medium | Low |
| 7 | Credential compromise (password reuse, phishing) | Medium | High | High |
| 8 | Unencrypted data in transit or at rest | Low | Critical | Medium |

---

## 10. Controls and Mitigations

| Risk # | Control | Implementation |
|--------|---------|----------------|
| 1, 3 | Role-based access control (RBAC) | Backend resolver-level authorization; roles: owner, admin, dentist, staff |
| 1, 3 | HIPAA audit logging | Every PHI access/mutation logged with user, action, timestamp, resource |
| 2, 8 | Encryption at rest | RDS encryption (AES-256), S3 SSE-S3/SSE-KMS |
| 2, 8 | Encryption in transit | TLS 1.2+ enforced on all endpoints |
| 7 | Password security | Argon2id hashing, minimum complexity requirements |
| 7 | Session management | Short-lived JWTs, secure cookie flags |
| 1, 2 | Input validation | Server-side validation on all mutations; parameterized SQL queries (sqlx compile-time checked) |
| 5 | Informed consent | Immutable digital consent captured during patient registration (wizard step 4) |
| 6 | Retention policy | Defined retention periods with soft-delete (see Section 11) |
| 4 | Availability | AWS managed services with automated backups; RDS multi-AZ _[if configured]_ |
| 2 | Breach response | Documented incident response process (see Section 12) |
| 1 | Principle of least privilege | Staff see only their branch data; sensitive fields excluded from GraphQL output types |

---

## 11. Retention Policy

| Data category | Retention period | Basis | Disposal method |
|---------------|-----------------|-------|-----------------|
| Clinical records (treatment, dental chart, medical history) | 10 years after last visit | Philippine DOH guidelines | Soft-delete → hard purge after retention window |
| Informed consent records | Indefinite (or as required by law) | Legal obligation | Archived, never deleted |
| Billing/financial records | 10 years | BIR tax record requirements | Soft-delete → hard purge |
| Appointment history | 5 years | Operational / legal | Soft-delete → hard purge |
| Staff employment records | 5 years after separation | DOLE requirements | Soft-delete → hard purge |
| Audit logs | 7 years | HIPAA minimum | Archived to cold storage → purge |
| Authentication tokens | Session duration (short-lived) | Operational | Automatic expiry |
| Uploaded files (avatars, signatures) | Tied to parent record retention | Linked lifecycle | S3 lifecycle policy |

**Soft-delete policy:** Clinical and financial records are never hard-deleted during active retention. The `deleted_at` column marks records as inactive. A scheduled purge process removes records past their retention window.

---

## 12. Breach Response Process

### 12.1 Detection and reporting

1. Any team member who suspects a breach must report to the DPO within **1 hour** of discovery.
2. Automated alerts (CloudWatch, GuardDuty) trigger immediate investigation.

### 12.2 Containment

1. Isolate affected systems (revoke compromised credentials, rotate secrets).
2. Preserve evidence (logs, snapshots) for forensic analysis.
3. Assess scope: number of affected data subjects, data categories exposed.

### 12.3 Notification

| Recipient | Timeline | Condition |
|-----------|----------|-----------|
| National Privacy Commission (NPC) | Within **72 hours** | If breach involves sensitive personal information or affects >100 data subjects |
| Affected data subjects | Within **72 hours** | If breach is likely to result in serious harm |
| Internal stakeholders | Immediately | All confirmed breaches |

### 12.4 Remediation

1. Patch vulnerability or close attack vector.
2. Reset affected credentials.
3. Update controls to prevent recurrence.
4. Document lessons learned and update this DPIA if controls change.

### 12.5 Record-keeping

All breaches (including near-misses) are logged in the internal breach register with: date, description, data affected, root cause, actions taken, and notification status.

---

## 13. DPO Review and Sign-Off

| Role | Name | Signature | Date |
|------|------|-----------|------|
| Data Protection Officer | ___________________ | ___________________ | __________ |
| System Owner / Clinic Director | ___________________ | ___________________ | __________ |
| Technical Lead | ___________________ | ___________________ | __________ |

### DPO assessment

- [ ] Processing is necessary and proportionate to the stated purposes
- [ ] Risks have been adequately identified and mitigated
- [ ] Data subjects' rights are supported (access, correction, erasure where applicable)
- [ ] Retention periods are justified and enforceable
- [ ] Third-party processor agreements are in place
- [ ] Breach response process is adequate

**DPO recommendation:** _[Approve / Approve with conditions / Reject]_

**Conditions (if any):** _[List any required actions before go-live]_

---

## 14. Review Date and Version History

| Version | Date | Author | Changes |
|---------|------|--------|---------|
| 1.0 | 2026-05-07 | _[Author]_ | Initial DPIA |

**Next scheduled review:** 2027-05-07 (annual), or earlier if:
- Significant changes to processing activities
- New data categories introduced
- Change in hosting region or third-party processors
- Security incident or breach occurs
- Regulatory changes affecting lawful basis

---

_This document should be reviewed in conjunction with the system's audit log capabilities, access control configuration, and AWS infrastructure documentation._
