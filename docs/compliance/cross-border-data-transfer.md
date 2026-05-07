# Cross-Border Data Transfer & Data Residency

| Field | Value |
|-------|-------|
| Document version | 1.0 |
| Date | 2026-05-07 |
| Status | Active |
| Next review date | 2027-05-07 |

---

## 1. Data Residency Region

**Approved region:** `ap-southeast-1` (AWS Asia Pacific — Singapore)

All production personal data is stored and processed exclusively within this region unless a formal cross-border transfer assessment is completed and approved by the DPO.

The approved region is enforced via the `DATA_RESIDENCY_REGION` environment variable (default: `ap-southeast-1`). Changing this value requires:

1. Legal review of the target region's data protection adequacy
2. DPO sign-off
3. Updated contractual safeguards with AWS (DPA addendum)
4. Update to this document and the Privacy Policy

---

## 2. Where Production Data Is Stored and Processed

| AWS Service | Purpose | Region | Data classification |
|-------------|---------|--------|---------------------|
| Amazon RDS (PostgreSQL) | Primary database — all patient, clinical, financial, and staff records | ap-southeast-1 | PHI, PII, Financial |
| Amazon S3 (patient-files bucket) | Patient x-rays, documents, photos | ap-southeast-1 | PHI |
| Amazon S3 (public-assets bucket) | Avatars, clinic branding | ap-southeast-1 | PII (minimal) |
| Amazon S3 (events bucket) | Async job payloads (mailer queue) | ap-southeast-1 | PII (transient) |
| AWS Lambda | Backend compute (API, mailer, retention) | ap-southeast-1 | Processing only (no persistent storage) |
| Amazon SES | Transactional email delivery | ap-southeast-1 (or SES_REGION) | PII (email addresses, names) |
| AWS Secrets Manager / SSM | Secrets storage (JWT key, CloudFront private key) | ap-southeast-1 | Infrastructure secrets |
| Amazon CloudFront | CDN edge caching for static assets | Global edge locations | No PII cached; static assets only |

**Key constraints:**
- No cross-region replication of personal data is configured.
- CloudFront caches only static frontend assets (JS, CSS, images). No patient data or PII is cached at edge locations.
- RDS automated backups remain within the same region.

---

## 3. AWS as Cloud Service Provider / Processor

### 3.1 Relationship classification

| Role | Entity | Scope |
|------|--------|-------|
| Data Controller | GC Dental Clinic (the clinic operating the system) | Determines purposes and means of processing patient data |
| Data Processor | Amazon Web Services, Inc. | Provides infrastructure services; processes data only on controller's instructions |
| Sub-processors | AWS service-specific sub-processors | Listed in AWS's sub-processor registry |

### 3.2 AWS Data Processing Agreement

AWS acts as a data processor under the [AWS Data Processing Addendum (DPA)](https://aws.amazon.com/compliance/data-processing-addendum/), which covers:

- Processing only on documented instructions from the controller
- Confidentiality obligations on AWS personnel
- Technical and organizational security measures
- Sub-processor management and notification
- Assistance with data subject rights requests
- Data deletion/return upon termination
- Audit rights

### 3.3 AWS compliance certifications relevant to this system

- ISO 27001 (Information Security Management)
- ISO 27017 (Cloud Security)
- ISO 27018 (PII in Public Cloud)
- SOC 1, SOC 2, SOC 3
- PCI DSS Level 1
- HIPAA eligible services (RDS, S3, Lambda, SES, CloudFront)

### 3.4 Sub-processors

AWS maintains a public list of sub-processors. The controller is notified of changes via the AWS sub-processor notification mechanism. The current list is available at:
https://aws.amazon.com/compliance/sub-processors/

---

## 4. Cross-Border Transfer Mechanisms

### 4.1 Current status

As of this document's effective date, **no cross-border transfer of personal data occurs**. All persistent data resides in `ap-southeast-1` (Singapore).

### 4.2 If cross-border transfer becomes necessary

The following safeguards must be in place before any transfer:

1. **Adequacy assessment** — Verify the destination country provides adequate data protection under NPC Circular 2016-02 (or equivalent).
2. **Standard Contractual Clauses (SCCs)** — Execute appropriate contractual clauses with the receiving party.
3. **Binding Corporate Rules (BCRs)** — If transferring within a corporate group, BCRs may apply.
4. **Data subject consent** — Where no other mechanism applies, obtain explicit informed consent.
5. **Transfer Impact Assessment (TIA)** — Document risks specific to the destination jurisdiction.

### 4.3 AWS regional data guarantees

AWS commits that customer content (as defined in the AWS Customer Agreement) is not moved outside the selected region unless:
- The customer configures cross-region replication, or
- Required by law (with prior notice where legally permitted)

This system does **not** configure cross-region replication.

---

## 5. Compliance Note — Contractual Safeguards

> **Important:** Contractual safeguards for data processing (Data Processing Agreements, Standard Contractual Clauses, sub-processor due diligence, and breach notification obligations) are legal/administrative matters that must be handled outside the application.
>
> The application enforces technical controls (encryption, access control, audit logging, region configuration) but cannot enforce or verify the existence of signed legal agreements.
>
> The clinic's Data Protection Officer and legal counsel are responsible for:
> - Executing the AWS DPA
> - Reviewing AWS sub-processor changes
> - Maintaining records of processing activities (ROPA)
> - Ensuring contractual flow-down to any future third-party integrations
> - Periodic review of adequacy decisions for data transfer destinations

---

## 6. Application Configuration

### 6.1 Environment variable

```env
# Approved AWS region for all persistent personal data.
# Default: ap-southeast-1. Change only after DPO/legal approval.
DATA_RESIDENCY_REGION=ap-southeast-1
```

This value is logged at application startup for audit purposes. It does not programmatically prevent deployment to other regions — that enforcement is handled at the infrastructure layer (Terraform, IAM policies, SCPs).

### 6.2 Compliance metadata

The following metadata is available for compliance tooling and reporting:

```json
{
  "compliance": {
    "data_residency_region": "ap-southeast-1",
    "hosting_provider": "Amazon Web Services (AWS)",
    "hosting_region_name": "Asia Pacific (Singapore)",
    "data_location": "Singapore",
    "processor_relationship": "AWS acts as data processor under AWS DPA",
    "cross_border_transfer": false,
    "adequacy_mechanism": "N/A (no transfer)",
    "last_reviewed": "2026-05-07"
  }
}
```

---

## 7. Review and Approval

| Role | Name | Date |
|------|------|------|
| DPO | ___________________ | __________ |
| Technical Lead | ___________________ | __________ |
| Legal Counsel | ___________________ | __________ |

---

## Version History

| Version | Date | Author | Changes |
|---------|------|--------|---------|
| 1.0 | 2026-05-07 | _[Author]_ | Initial cross-border data transfer documentation |
