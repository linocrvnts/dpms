# Cervantiq — Infrastructure

Terraform modules for AWS infrastructure. One state file per environment.

## Structure

```
infra/
├── modules/
│   ├── s3-event-jobs/                   # Events bucket (mailer jobs)
│   ├── s3-public-assets/                # Public assets (avatars, logos)
│   ├── s3-patient-records/              # Patient files (PHI)
│   ├── s3-frontend-app/                 # Frontend app bucket (Vue SPA)
│   ├── cloudfront-frontend-app/         # CDN for Vue SPA (frontend app)
│   ├── cloudfront-public-assets/        # CDN for public assets
│   ├── cloudfront-patient-assets/       # CDN for patient files (signed cookies)
│   ├── vpc-network/                     # VPC, subnets, NAT Gateway, flow logs
│   ├── iam-api-execution/               # IAM role for API Lambda
│   ├── iam-email-dispatch-execution/    # IAM role for Email Dispatch Lambda
│   ├── iam-avatar-thumbnail-execution/  # IAM role for Avatar Thumbnail Lambda
│   ├── lambda-email-dispatch/           # Email Dispatch Lambda + S3 trigger
│   └── lambda-avatar-thumbnail/         # Avatar Thumbnail Lambda + dual S3 triggers
├── envs/
│   ├── dev/                             # Dev environment
│   ├── uat/                             # UAT environment (deferred)
│   ├── internal/                        # Internal environment (gcdentalcare.ph)
│   └── prod/                            # Production environment (domain TBD)
└── global/
    ├── tfstate-backend/                 # Bootstrap: S3 + DynamoDB for remote state
    └── route53/                         # Shared DNS hosted zones
```

## Naming Convention

Modules follow `<aws_service>-<purpose>`. Resources follow `<project>-<capability>-<component>-<env>`.

| Pattern | Example |
|---|---|
| Module name | `s3-event-jobs`, `lambda-email-dispatch` |
| S3 bucket | `cervantiq-event-jobs-storage-dev` |
| IAM role | `cervantiq-api-execution-role-dev` |
| Lambda function | `cervantiq-email-dispatch-dev` |

## Environments

| Environment | Events Bucket | Public Assets | Patient Records | CDN Domain | Patient Assets CDN |
|---|---|---|---|---|---|
| dev | `cervantiq-event-jobs-storage-dev` | `cervantiq-public-assets-storage-dev` | `cervantiq-patient-records-storage-dev` | `assets.dev.gcdentalcare.ph` | `patient-assets.dev.gcdentalcare.ph` |
| internal | `cervantiq-events-internal` | `cervantiq-public-assets-internal` | `cervantiq-patient-files-internal` | `assets.gcdentalcare.ph` | `patient-assets.gcdentalcare.ph` |
| prod | `cervantiq-events-prod` | `cervantiq-public-assets-prod` | `cervantiq-patient-files-prod` | TBD | TBD |

> **Note:** internal and prod use legacy naming (`cervantiq-events-*`, `cervantiq-patient-files-*`).
> Dev uses the updated naming standard. Other environments will be migrated separately.

Production environments use SSE-KMS encryption when `kms_key_arn` is provided.

## Usage

```bash
# Using the wrapper script (recommended)
cd infra
./tf.sh dev init
./tf.sh dev plan
./tf.sh internal apply    # requires confirmation

# Or directly
terraform -chdir=infra/envs/dev plan
```

## Remote State Backend

State files are stored in S3 with DynamoDB locking. Bootstrap once, then migrate:

```bash
cd infra

# 1. Create the S3 bucket + DynamoDB table
./tf.sh init global/tfstate-backend
./tf.sh plan global/tfstate-backend
./tf.sh apply global/tfstate-backend

# 2. Uncomment `backend "s3" {}` in each stack, then re-init
./tf.sh init dev          # reads envs/dev/backend.hcl automatically
./tf.sh init internal
./tf.sh init prod
./tf.sh init global/route53
```

See `global/tfstate-backend/README.md` for Security Hub compliance details.

## Domain Model

| Environment | App Domain | Assets CDN |
|---|---|---|
| dev | `dev.gcdentalcare.ph` | `assets.dev.gcdentalcare.ph` |
| uat | `uat.gcdentalcare.ph` | `assets.uat.gcdentalcare.ph` |
| internal | `app.gcdentalcare.ph` | `assets.gcdentalcare.ph` |
| prod | TBD | TBD |

The `gcdentalcare.ph` hosted zone is managed in `global/route53` and shared by dev, uat, and internal.

## Module Design

Modules are purpose-driven and single-responsibility. See `.kiro/steering/structure.md` for naming conventions and rules.

## HIPAA Notes

- Events bucket payloads must not contain PHI — operational metadata only
- Patient records bucket is PHI — served via CloudFront with signed cookies (reads) and presigned URLs (writes)
- Public assets bucket is non-PHI — served via CloudFront CDN (no auth required)
- All buckets enforce encryption at rest and TLS-only access
- Public access is blocked on all buckets
- Lifecycle rules auto-delete ephemeral job data
- Patient assets CloudFront distribution requires signed cookies — backend issues them after authentication and authorization
