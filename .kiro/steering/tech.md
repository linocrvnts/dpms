---
inclusion: manual
---

# Technology Stack

Defines HOW technologies are used: versions, practices, and constraints. For WHERE things go (folder layout, module organization), see `#structure.md`.

## Backend

- **Language**: Rust (edition 2021), `recursion_limit = "512"` on both binaries
- **GraphQL**: async-graphql 7 with `MergedObject` for merged root Query/Mutation. Depth limit 10, complexity limit 500. Introspection disabled in production.
- **Database driver**: sqlx 0.8 (compile-time checked queries via `query!`/`query_as!`; `query_as_unchecked!` for custom enums and nullable LEFT JOIN fields)
- **Auth**: jsonwebtoken 10.3 (HS256, rust_crypto backend), argon2 0.5 (Argon2id, m=4096 t=3 p=1)
- **Runtime**: Two binaries from one codebase — `bootstrap` (Lambda) and `server` (Axum 0.8 local dev). Feature flag `local-server` gates Axum/tower-http; deploy builds with `--no-default-features`.
- **Key crates**: lambda_runtime 0.13, tokio 1, serde 1, serde_json 1, thiserror 1, anyhow 1, uuid 1 (v4), chrono 0.4, tracing 0.1, tower-http 0.6 (cors, trace), async-trait 0.1
- **Release profile**: `opt-level = "z"`, LTO, single codegen unit, stripped symbols

## Frontend

- **Framework**: Vue 3.5 (Composition API, `<script setup>` exclusively). No TypeScript — plain JavaScript throughout.
- **State**: Pinia 2.3
- **Router**: Vue Router 4.5 with navigation guards (`requiresAuth`, `minRole` meta)
- **UI**: Tabler 1.4.0 + @tabler/icons-webfont
- **Charts**: ApexCharts 3.54.1
- **Date picker**: Litepicker 2, **Select**: Tom Select 2.4.3, **Signatures**: signature_pad 5
- **Build**: Vite 6.3 with @vitejs/plugin-vue 5.2
- **GraphQL client**: Custom minimal fetch-based client (`src/lib/gqlClient.js`) — no Apollo or urql. Sends POST to `/graphql` with Bearer token from `authStorage`.
- **Dev proxy**: Vite proxies `/graphql`, `/auth/*`, `/health` to `VITE_API_URL` (default `localhost:8080`)

## Database

- **PostgreSQL** with `uuid-ossp` and `pgcrypto` extensions
- Single migration file; drop+recreate workflow via `migrate.sh`
- All PKs are UUID v4 (`gen_random_uuid()`), all timestamps `TIMESTAMPTZ NOT NULL DEFAULT NOW()`
- Money stored as `BIGINT` cents — never DECIMAL in application code
- `set_updated_at()` trigger on all mutable tables
- Soft deletes via `status`, `is_active`, or `deleted_at` columns
- Custom enums: `patient_status`, `gender`, `civil_status`, `appointment_status`, `invoice_status`, `stock_status`, `notification_type`, `audit_action`, plus several others
- Connection pool: max 5 connections, min 0, 5s acquire timeout, 60s idle timeout (tuned for Lambda)

## AWS

- **Lambda**: ARM64 (`provided.al2023`), 256MB memory, 30s timeout, VPC-attached (RDS subnets)
- **S3**: File uploads (avatars, attachments) + events bucket (mailer jobs)
- **SES v2**: Invite emails (sync mode or async via S3 → Mailer Lambda)
- **Build tool**: cargo-lambda (`cargo lambda build --release --arm64 --no-default-features`)
- **Credentials**: Default credential provider chain — IAM roles on Lambda, env vars or `~/.aws/credentials` locally

## Rust Practices

- **Error handling**: `AppError` enum (thiserror) → `ErrorExtensions` → async-graphql Error with `code` extension. All resolvers return `AppResult<T>`. Chain: `.map_err(AppError::Database).gql()?`
- **Context injection**: `AppContext` passed per-request via `.data(ctx)`. Auth extracted from header or cookie, role checked inline in resolvers.
- **No service layer**: Resolvers query the database directly via sqlx — no repository or service abstraction.
- **Audit logging**: `audit()` helper in `domains/audit/log.rs` called explicitly in PHI-accessing resolvers.
- **sqlx usage**: `query!`/`query_as!` by default for compile-time checked SQL; `query_as_unchecked!` only for custom enums, nullable joins, or cases where checked macros cannot represent the query safely (document the reason in a comment). Cast DECIMAL columns in SQL: `column::FLOAT8 AS column`.
- **SQLx offline cache**: The `.sqlx/` directory stores offline query metadata and must be committed. After adding/modifying any checked query or migration, run `cargo sqlx prepare --workspace`. CI and Lambda builds set `SQLX_OFFLINE=true` — they must never require `DATABASE_URL` or a live database connection.

## Vue Practices

- **Stores**: One Pinia store per domain, GraphQL query strings as module-level constants, `gql()` calls in store actions. Stores are thin GraphQL wrappers — no business logic.
- **Components**: Reusable UI in `components/ui/`, domain-specific in `components/{domain}/`.
- **No TypeScript**: Plain JavaScript throughout. No compile-time type safety on the frontend.

## Constraints

- Single migration file means no incremental migrations — every schema change requires drop+recreate+reseed
- `recursion_limit = "512"` required due to large MergedObject; adding domains increases compile time
- Lambda cold starts include DB pool creation (mitigated by eager connect during init)
- sqlx compile-time query checking requires either a live database connection (`DATABASE_URL`) or the offline cache (`.sqlx/` + `SQLX_OFFLINE=true`). CI and Lambda builds use the offline cache exclusively.

## Terraform

- **Version**: Terraform 1.x with AWS provider
- **Module design**: Purpose-driven, single-responsibility modules (e.g., `s3-events-bucket`, not generic `s3`). See `#structure.md` for layout.
- **Lambda separation**: Terraform modules provision Lambda infrastructure (function resource, triggers, permissions). Lambda source code (handlers, dependencies, build scripts) lives in `infra/functions/`, not inside Terraform modules. Each function has a `build.sh` that produces `dist/function.zip`; Terraform references the zip via `filename` + `source_code_hash` and handles the actual deployment. Build scripts must not call AWS APIs.
- **State**: Remote state in S3 + DynamoDB locking, configured per environment in `infra/envs/<env>/`
- **Naming**: Three-layer convention — module dirs: `{service}-{purpose}`, resource labels: `this` (or descriptive when multiple of same type), AWS names: `{app}-{service}-{capability}-{env}`. See `#structure.md` for full details. Environments: `dev`, `uat`, `internal`, `prod`.
- **Validation**: Terraform commands (`init`, `validate`, `plan`, `apply`) are not executed automatically during code generation. All Terraform execution must be performed manually or through approved CI/CD pipelines with proper credentials, backend configuration, and IAM permissions.

## Deployment

- **Environment parameter**: All deploy scripts require an explicit environment (`./deploy.sh dev`). Never default to production. Validate against `dev|uat|internal|prod`. Production environments require confirmation prompts.
- **Env files**: Deploy scripts load `.env.<env>` and fail if the file is missing.
- **Lambda naming**: `cervantiq-api-<env>` (API), `cervantiq-mailer-<env>` (Mailer).
- **Events bucket**: One per environment (`cervantiq-events-<env>`). Mailer uses prefixes (`mailer/jobs/`, `mailer/failed/`), not separate buckets.
- **Build**: `SQLX_OFFLINE=true cargo lambda build --release --arm64 --no-default-features --bin <binary>` — no database connection required at build time.

## Configuration Architecture

- **Typed sub-structs**: `Config` is composed of `AppConfig`, `ServerConfig`, `DatabaseConfig`, `AuthConfig`, `EmailConfig`, `S3Config`. Parsed in `Config::from_env()`.
- **No scattered env reads**: All `std::env::var` calls live in `config.rs`. Domain code accesses config via the typed struct.
- **Fail-fast validation**: `Config::validate()` runs at startup. Missing required vars or invalid combinations (e.g., `s3_async` mode without `EVENTS_BUCKET`) cause immediate failure with a clear error message.
- **Secrets**: Never log `JWT_SECRET`, `DATABASE_URL` passwords, or invite tokens. In production, use AWS Secrets Manager or SSM Parameter Store.
