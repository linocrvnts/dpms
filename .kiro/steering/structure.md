---
inclusion: manual
---

# Project Structure

Defines WHERE things go: folder layout, module organization, and naming conventions. For HOW technologies are used, see `#tech.md`.

## Backend Structure

```
backend/
├── src/
│   ├── main.rs              # Lambda binary (bootstrap)
│   ├── server.rs            # Local Axum dev binary (feature-gated)
│   ├── schema.rs            # MergedObject QueryRoot + MutationRoot, schema builder
│   ├── config.rs            # Config::from_env() — typed sub-structs (AppConfig, AuthConfig, etc.)
│   ├── context.rs           # AppContext: per-request auth, role checks
│   ├── db.rs                # PgPool creation
│   ├── error.rs             # AppError enum, AppResult<T>, IntoGqlError trait
│   ├── lib.rs               # Crate re-exports
│   ├── bin/
│   │   ├── seed.rs          # Database seeder
│   │   └── mailer.rs        # Mailer Lambda (S3 → SES)
│   └── domains/
│       ├── mod.rs           # pub mod for each domain
│       ├── mailer/          # Email delivery abstraction (transport trait, templates, job model)
│       └── {domain}/
│           ├── mod.rs       # Re-exports *Query and *Mutation
│           ├── model.rs     # *Row (FromRow), * (SimpleObject), *Input (InputObject)
│           ├── query.rs     # #[Object] impl *Query — read resolvers
│           └── mutation.rs  # #[Object] impl *Mutation — write resolvers
├── tests/
│   ├── helpers/mod.rs       # Shared test utilities (schema, context, seeding, assertions)
│   └── {domain}_test.rs     # Integration tests per domain
├── migrations/
│   └── 20260419000001_initial_schema.sql
├── Cargo.toml
├── deploy.sh                # API Lambda deploy (env-aware)
├── deploy-mailer.sh         # Mailer Lambda deploy (env-aware)
├── migrate.sh               # Drop + recreate + seed
├── serve.sh                 # Start local dev server
├── .env                     # Local dev (gitignored)
├── .env.dev                 # Dev environment (gitignored)
├── .env.uat                 # UAT environment (gitignored)
├── .env.internal            # Internal environment (gitignored)
├── .env.prod                # Prod environment (gitignored)
└── .env.example             # Reference template (tracked)
```

Exceptions to the 4-file domain pattern: `audit/` has `log.rs` (shared helper), `clinic/` has `hours.rs`, `inventory/` has `transfer.rs`, `notifications/` has `create.rs`, `mailer/` has `job.rs`, `templates.rs`, `transport.rs`. `dashboard/` and `payroll/` have no `mutation.rs`.

## Frontend Structure

```
frontend/src/
├── main.js                  # App bootstrap
├── App.vue                  # Root component
├── router/index.js          # All routes, auth guards
├── config/app.js            # APP_NAME, APP_SHORT_NAME constants
├── layouts/
│   ├── AuthLayout.vue       # Sign-in, invite, forgot-password
│   └── DashboardLayout.vue  # Sidebar + main content area
├── views/
│   ├── auth/                # SignInView, AcceptInviteView, ForgotPasswordView
│   ├── patients/            # PatientAddView (wizard), PatientEditView (tabbed)
│   └── {Domain}View.vue     # One file per page
├── components/
│   ├── ui/                  # Reusable: AppModal, AppDatePicker, AppPagination, PageHeader, etc.
│   ├── layout/              # AppSidebar, AppFooter
│   ├── patients/            # Domain-specific components
│   └── icons/               # ToothIcon
├── stores/                  # Pinia stores: one per domain
├── composables/             # useDropdown, usePhoneInput, usePagination, etc.
├── lib/
│   ├── gqlClient.js         # Minimal fetch-based GraphQL client
│   └── authStorage.js       # Token/user persistence
└── assets/css/              # Custom styles
```

## Naming Conventions

| What | Pattern | Example |
|------|---------|---------|
| Backend domain folder | `snake_case` | `cash_register/`, `dental_chart/` |
| Backend structs | `PascalCase` + suffix | `BillingQuery`, `InvoiceRow`, `RecordPaymentInput` |
| Frontend views | `PascalCase` + `View` suffix | `BillingView.vue`, `CashRegisterView.vue` |
| Frontend components | `PascalCase` | `AppModal.vue`, `DentalChartFields.vue` |
| Frontend stores | `camelCase.js` | `cashRegister.js`, `payroll.js` |
| Frontend composables | `use` prefix, `camelCase.js` | `usePhoneInput.js`, `usePagination.js` |
| GraphQL queries | `SCREAMING_SNAKE_CASE` const | `ENTRIES_QUERY`, `RECORD_CASH_OUT_MUTATION` |
| Route names | `kebab-case` | `cash-register`, `patient-edit` |
| DB tables | `snake_case`, plural | `treatment_records`, `staff_daily_rates` |
| DB enums | `snake_case` | `appointment_status`, `invoice_status` |
| Shell scripts | `kebab-case` | `deploy.sh`, `deploy-mailer.sh`, `bootstrap-db.sh` |
| Env files | `.env.{environment}` | `.env.dev`, `.env.uat`, `.env.internal`, `.env.prod` |
| Terraform modules (dirs) | `kebab-case`, `{service}-{purpose}` | `s3-event-jobs`, `lambda-email-dispatch`, `iam-api-execution` |
| Terraform resource labels | `this` for single resource of a type; descriptive when multiple of same type | `aws_lambda_function.this`, `aws_apigatewayv2_integration.lambda` vs `.patient_assets` |
| Terraform module blocks | `snake_case`, purpose-driven | `module "events_bucket"`, `module "api_role"` |
| AWS resource names | `{app}-{service}-{capability}-{env}` | `cervantiq-iam-api-execution-role-dev`, `cervantiq-s3-event-jobs-storage-dev` |
| Terraform env dirs | `infra/envs/{env}` | `infra/envs/dev`, `infra/envs/uat`, `infra/envs/internal` |
| Lambda functions | `kebab-case`, descriptive | `avatar-thumbnail-generator` |
| Lambda build scripts | `build.sh` inside function dir | `infra/functions/<name>/build.sh` |

## Infrastructure Structure (Terraform)

```
infra/
├── modules/                     # Reusable, purpose-driven modules
│   ├── s3-event-jobs/           # Events bucket with lifecycle, encryption, notifications
│   ├── s3-public-assets/        # Public assets bucket with CDN, public access block
│   ├── s3-patient-records/      # Patient records bucket (PHI)
│   ├── cloudfront-public-assets/# CDN for public assets
│   ├── cloudfront-patient-assets/# CDN for patient files (signed cookies)
│   ├── vpc-network/            # VPC, subnets, NAT Gateway, flow logs
│   ├── iam-api-execution/       # IAM role + policies for API Lambda
│   ├── iam-email-dispatch-execution/ # IAM role + policies for Email Dispatch Lambda
│   ├── iam-avatar-thumbnail-execution/ # IAM role + policies for Avatar Thumbnail Lambda
│   ├── lambda-email-dispatch/   # Email Dispatch Lambda + S3 trigger
│   └── lambda-avatar-thumbnail/ # Avatar Thumbnail Lambda + dual S3 triggers
├── functions/                   # Lambda source code (separate from Terraform)
│   └── avatar-thumbnail-generator/
│       ├── build.sh
│       ├── package.json
│       └── src/
│           └── index.mjs
├── envs/
│   ├── dev/                     # Dev environment root module
│   │   ├── main.tf
│   │   ├── variables.tf
│   │   ├── outputs.tf
│   │   └── terraform.tfvars
│   ├── uat/                     # UAT environment root module
│   ├── internal/                # Internal environment
│   └── prod/                    # Prod environment
└── README.md
```

## Terraform Naming Convention (Three Layers)

Terraform naming uses three distinct layers, each with a different purpose:

### 1. Module Directory Name → `{service}-{purpose}`

Answers: *"What AWS service and what business purpose?"*

The service prefix groups related modules visually in directory listings. The purpose suffix describes why the module exists.

```
infra/modules/
├── s3-patient-records/          # S3 module for patient record storage
├── s3-event-jobs/               # S3 module for event-driven job queues
├── lambda-email-dispatch/       # Lambda module for email dispatch
├── iam-api-execution/           # IAM module for API execution role
├── cloudfront-patient-assets/   # CloudFront module for patient asset CDN
└── sg-api-lambda/               # Security group module for API Lambda
```

### 2. Resource Label (HCL) → `this` or descriptive

**Rule: Use `this` when a module has only one resource of a given type. Use a descriptive name when there are multiple resources of the same type.**

The module name already provides domain context — the resource label shouldn't repeat it. `aws_lambda_function.this` inside `lambda-email-dispatch/` is unambiguous. This matches Terraform registry conventions.

```hcl
# Inside s3-patient-records/ — one of each type → use "this"
resource "aws_s3_bucket" "this" {}                 # NOT "patient_files" or "storage"
resource "aws_s3_bucket_policy" "this" {}           # one policy → "this"
resource "aws_s3_bucket_versioning" "this" {}       # one versioning config → "this"

# Inside iam-api-execution/ — one role, one policy → use "this"
resource "aws_iam_role" "this" {}                   # NOT "api" or "execution"
resource "aws_iam_role_policy" "this" {}

# Inside lambda-email-dispatch/ — one function, one queue → use "this"
resource "aws_lambda_function" "this" {}
resource "aws_sqs_queue" "dlq" {}                   # only one queue, but "dlq" is clearer than "this"

# Inside apigateway-http/ — TWO integrations of the same type → descriptive
resource "aws_apigatewayv2_integration" "lambda" {}           # primary API
resource "aws_apigatewayv2_integration" "patient_assets" {}   # dedicated patient assets
```

**Exception:** When `this` would be confusing for a well-known concept (like `dlq`), a short descriptive name is fine even if there's only one.

### 3. AWS Resource Name (name attribute) → `{app}-{service}-{capability}-{env}`

Answers: *"What is this in the AWS console?"*

AWS resource names live in a flat namespace (the AWS account). They must be self-describing without Terraform context — someone browsing the console should immediately know the app, the AWS service, what it's for, and which environment. The service segment enables sorting and filtering by service type.

```hcl
locals {
  function_name = "${var.app_name}-lambda-email-dispatch-${var.environment}"          # cervantiq-lambda-email-dispatch-dev
  role_name     = "${var.app_name}-iam-api-execution-role-${var.environment}"         # cervantiq-iam-api-execution-role-dev
  sg_name       = "${var.app_name}-sg-api-lambda-${var.environment}"                  # cervantiq-sg-api-lambda-dev
  bucket_name   = "${var.app_name}-s3-patient-records-storage-${var.environment}"     # cervantiq-s3-patient-records-storage-dev
}
```

### Quick Reference

| Layer | Convention | Answers | Example |
|-------|-----------|---------|---------|
| Module directory | `{service}-{purpose}` | Why does this module exist? | `iam-api-execution/` |
| Resource label (HCL) | `this` (single) or descriptive (multiple of same type) | What is this resource in the module? | `aws_iam_role.this`, `aws_apigatewayv2_integration.lambda` |
| AWS resource name | `{app}-{service}-{capability}-{env}` | What is this in the AWS console? | `cervantiq-iam-api-execution-role-dev` |
| Module block (env config) | `snake_case`, purpose-driven | What does this module instance do? | `module "api_role"` |

**Module rules:**
- Modules must be purpose-driven and single-responsibility (e.g., `s3-event-jobs`, not generic `s3`)
- Reusable modules must not configure remote state — that belongs in `envs/<env>/`
- Avoid generic catch-all modules like `s3` or `lambda` unless there is a clear reuse case across unrelated resources

**Lambda function rules:**
- Terraform modules (`infra/modules/`) contain infrastructure code only — `.tf` files, `versions.tf`, `README.md`
- Lambda source code (handlers, `package.json`, application logic) lives under `infra/functions/<function-name>/`
- Each function directory has its own `build.sh` script for packaging the deployment artifact
- Terraform references the built zip via `filename` + `source_code_hash` and handles the actual deployment
- Build scripts must NOT call AWS APIs — Terraform is the single deployer
- This separation keeps Terraform modules reusable, simplifies CI/CD (infra changes vs code changes), and prevents module bloat

**Lambda function structure:**
```
infra/functions/<function-name>/
├── build.sh             # Build script (produces dist/function.zip)
├── package.json         # Dependencies
├── package-lock.json    # Lockfile (committed)
└── src/
    └── index.mjs        # Handler entry point
```

**Events bucket structure** (one bucket per environment):
```
cervantiq-event-jobs-storage-<env>/
├── mailer/
│   ├── jobs/          # Pending email jobs (JSON)
│   └── failed/        # Failed email jobs (moved here for investigation)
├── notifications/     # Future: notification jobs
│   └── jobs/
└── reports/           # Future: report export jobs
    └── exports/
```

## Rules

**DO:**
- Add new domains as a folder under `backend/src/domains/` with the 4-file pattern
- Register new domains in `backend/src/domains/mod.rs` and wire Query/Mutation into `schema.rs`
- Add schema changes to the single migration file and run `./migrate.sh`
- Place reusable UI components in `components/ui/`, domain-specific ones in `components/{domain}/`
- Place frontend tests co-located with source as `*.test.js`
- Place Terraform modules in `infra/modules/` with purpose-driven names
- Place environment-specific Terraform in `infra/envs/<dev|uat|internal|prod>/`
- Place Lambda source code in `infra/functions/<function-name>/` with its own `build.sh`

**DON'T:**
- Don't create a service or repository layer — resolvers query the DB directly
- Don't add separate migration files — everything goes in the single migration file
- Don't put business logic in frontend stores — keep them as thin GraphQL wrappers
- Don't create generic Terraform modules (e.g., `s3`, `lambda`) — use purpose-driven names
- Don't create separate S3 buckets per feature/domain — use prefixes within the events bucket
- Don't put Lambda source code inside Terraform module directories — keep infra and runtime code separate
- Don't auto-run Terraform commands (`init`, `validate`, `plan`, `apply`) — execution is manual or pipeline-driven
- Don't generate Makefiles, scripts, or hooks that auto-execute Terraform commands
