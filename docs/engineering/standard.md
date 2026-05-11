# Engineering Standards (Cervantiq)

## 1. General Principles

* Keep implementations simple and explicit
* Prefer clarity over abstraction
* Fail fast on invalid configuration
* Avoid premature generalization

---

## 2. Environment Strategy

Supported environments:

* dev
* uat
* internal
* prod

Rules:

* No default environment (must be explicitly passed)
* Resources must be isolated per environment
* Naming must include environment suffix
* Production environments (internal, prod) are fully isolated — no shared databases, S3 buckets, IAM roles, or secrets

---

## 3. Naming Convention

Format: <app>-<service>-<env>

Examples:

* cervantiq-api-dev
* cervantiq-mailer-internal
* cervantiq-events-uat

Rules:

* Use lowercase
* Use hyphen-separated naming
* Do not hardcode environment names

---

## 4. Terraform Module Naming

This project is AWS-based and the team is AWS-fluent. Module names use AWS service prefixes for operational clarity. We do not use cloud-agnostic names.

### Format

`<aws-service>-<purpose>`

### Examples

* `s3-async-jobs`
* `s3-patient-files`
* `s3-public-assets`
* `cloudfront-patient-assets`
* `cloudfront-public-assets`
* `iam-api-execution`
* `iam-mailer-execution`
* `iam-thumbnail-execution`
* `lambda-mailer`
* `lambda-thumbnail`

### Rules

1. Keep AWS service prefixes: `s3`, `lambda`, `iam`, `cloudfront`, `ecs`, `ecr`, `rds`, `alb`, `route53`, `ses`, `waf`, etc.
2. The suffix must describe the purpose, not just the AWS resource type.
3. Avoid redundant suffixes already implied by the prefix:
   * `s3-patient-files`, not `s3-patient-files-bucket`
   * `lambda-mailer`, not `lambda-mailer-function`
   * `ecr-app-images`, not `ecr-app-images-repository`
4. Avoid vague names:
   * `s3-async-jobs` over `s3-events`
   * `lambda-thumbnail` over `lambda-processor`
   * `iam-mailer-execution` over `iam-mailer-role`
5. IAM execution roles must use the `-execution` suffix.
6. Shared infrastructure modules may use broader purpose names only when truly shared (e.g. `s3-async-jobs` is acceptable if the bucket uses prefixes like `mailer/jobs/`, `mailer/failed/`, `notifications/jobs/`, etc.).
7. Do not rename modules that are already clear and consistent.
8. Apply this convention consistently across all Terraform modules going forward.

### Do NOT

* Create generic modules like `s3` or `lambda`
* Over-abstract with excessive variables
* Combine unrelated responsibilities
* Use cloud-agnostic names (e.g. `object-store`, `function`, `identity-role`)

---

## 5. S3 Async Jobs Bucket Design

We use one async jobs bucket per environment:

* `cervantiq-async-jobs-dev`
* `cervantiq-async-jobs-uat`
* `cervantiq-async-jobs-internal`
* `cervantiq-async-jobs-prod`

Structure:

* `mailer/jobs/`
* `mailer/failed/`

Rules:

* Do not create separate buckets per feature unless necessary
* Use prefixes to isolate domains
* Apply lifecycle rules to minimize retention

---

## 6. Security & HIPAA Awareness

* Enforce encryption at rest and in transit

* Block all public access to S3

* Do not store PHI in:

  * S3 event payloads
  * email content
  * logs

* Email is a notification channel only (no sensitive data)

* Secrets must not be:

  * committed to repo
  * logged in plaintext

---

## 7. Environment Configuration (.env)

* Group variables by domain
* Sort alphabetically within groups
* Use uppercase snake_case

Sections:

1. APPLICATION
2. SERVER / RUNTIME
3. DATABASE
4. AUTH / SECURITY
5. AWS
6. EMAIL
7. MAILER
8. EVENTS / S3
9. OBSERVABILITY
10. FEATURE FLAGS

---

## 8. Deployment

* Deployment scripts must accept ENV parameter
* Do not default to production
* Validate environment input
* Production environments require confirmation prompts
* Use environment-specific config files:

  * .env.dev
  * .env.uat
  * .env.internal
  * .env.prod

---

## 9. Logging & Observability

* Use structured logs where possible
* Include correlation_id for async flows
* Do not log sensitive information

---

## 10. Guiding Principle

When in doubt:

* Prefer simple, explicit, and scoped solutions
* Avoid over-engineering
