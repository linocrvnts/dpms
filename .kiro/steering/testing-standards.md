---
inclusion: manual
---

# Testing Standards

Defines WHAT to test and WHEN tests are required. For HOW to write tests (patterns, helpers, assertions), see `#unit-testing.md`.

## Test Types

- **Backend integration tests** — `backend/tests/{domain}_test.rs`. GraphQL operations against a real PostgreSQL database.
- **Frontend unit tests** — `src/**/*.test.js`, co-located with source. Composables, utilities, and pure functions only.
- **Terraform validation** — `terraform fmt -check`, `terraform validate`, `terraform plan` before apply. These are performed manually by engineers or CI/CD pipelines, never auto-executed during code generation.

## Commands

```bash
cd backend && cargo test        # backend
cd frontend && npm test         # frontend (single run)
```

## Required Tests

### Every new backend mutation

1. **Success** — valid input returns expected data; verify DB state
2. **Permission** — anonymous → `UNAUTHORIZED`; wrong role → `FORBIDDEN`
3. **Validation** — bad input (zero amounts, missing fields, invalid enums) → `BAD_REQUEST`
4. **Business rules** — domain logic (rate history closure, upsert dedup, lock-after-payment)
5. **Audit** — verify audit log entry written for mutations that modify data

### Every auth-gated query

At minimum: anonymous request returns `UNAUTHORIZED`.

### Every new frontend utility/composable

Co-located `.test.js` covering: normal input, edge cases (null, undefined, empty), and boundary values.

### Terraform changes

Terraform commands (`init`, `validate`, `plan`, `apply`) are not executed automatically during code generation. All Terraform execution must be performed manually or through approved CI/CD pipelines with proper credentials, backend configuration, and IAM permissions.

Engineers should run `terraform fmt -check` and `terraform validate` before committing. Run `terraform plan` before applying. Review plan output for unintended resource destruction.

### Security-sensitive changes

When modifying email templates, S3 job payloads, or audit logging:
- Verify no PHI appears in email content, S3 payloads, or log output
- Verify secrets (tokens, passwords, JWT secret) are not logged
- Verify invite tokens are not exposed in audit log `details` field

### Configuration changes

When adding new environment variables:
- Add to `Config::from_env()` with appropriate defaults
- Add fail-fast validation in `Config::validate()` for required vars
- Update `.env.example`, `.env.dev`, `.env.uat`, `.env.internal`, `.env.prod`
- Add to deploy scripts (`deploy.sh`, `deploy-mailer.sh`) ENV_VARS construction

## Naming Conventions

**Backend**: `test_{action}_{expected_behavior}`
— `test_set_daily_rate_closes_previous`, `test_anonymous_cannot_access_attendance`

**Frontend**: `describe('{moduleName}')` → `it('{does something}')`
— `describe('formatMoney')` → `it('returns dash for null')`

## Rules

1. Run `cargo test` after backend changes. Run `npm test` after frontend changes.
2. New mutations require permission + validation + success tests before merging.
3. New shared frontend utilities require co-located `.test.js` files.
4. Tests must not depend on execution order or shared mutable state.
5. Vue components and views do not require tests. Only pure logic does.
