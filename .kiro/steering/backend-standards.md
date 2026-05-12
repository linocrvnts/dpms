---
inclusion: manual
---

# Backend Standards

Backend implementation standards for Rust, GraphQL resolvers, auth, validation, audit logging, and server-side business rules.

## Related Steering Files

- `#api-standards.md` — GraphQL schema shape, naming, pagination, request/response format
- `#database.md` — PostgreSQL conventions, SQLx usage, migrations, seeding, storage rules
- `#security-compliance.md` — RA 10173, HIPAA safeguards, audit retention, sensitive data classification
- `#testing-standards.md` and `#unit-testing.md` — test requirements, helpers, patterns

---

## Domain Structure

Every domain follows the 4-file pattern:

```
backend/src/domains/{domain}/
├── mod.rs       # Re-exports *Query and *Mutation
├── model.rs     # *Row (FromRow), * (SimpleObject), *Input (InputObject)
├── query.rs     # #[Object] impl *Query — read resolvers
└── mutation.rs  # #[Object] impl *Mutation — write resolvers
```

Exceptions: domains with extra concerns add files (e.g., `audit/log.rs`, `mailer/transport.rs`, `inventory/transfer.rs`). Domains without mutations (dashboard, payroll reports) omit `mutation.rs`.

### Wiring a New Domain

1. Create the domain folder with the 4-file pattern
2. Register in `backend/src/domains/mod.rs` (`pub mod {domain};`)
3. Add `{Domain}Query` to `QueryRoot` and `{Domain}Mutation` to `MutationRoot` in `schema.rs`
4. Run `cargo check` to verify compilation

---

## Resolver Rules

- Resolvers are the only business logic layer — no service or repository abstraction
- Resolvers query the database directly via sqlx
- Every resolver returns `AppResult<T>` (alias for `Result<T, async_graphql::Error>`)
- Mutations return the full object after write (re-fetched with JOINs), not just an ID
- Delete operations return `bool`
- Resolvers must not call external services (S3, SES) inside a database transaction

---

## Authentication Rules

Every protected resolver starts with an auth check. Choose the appropriate level:

```rust
// Any logged-in user (with password-change revocation check)
let user = app_ctx.require_auth_checked(pool).gql()?;

// Role-gated (dentist+, admin+, or owner-only)
let user = app_ctx.require_role("admin").gql()?;
let user = app_ctx.require_owner().gql()?;
```

Rules:
- Use `require_auth_checked(pool)` (async) for all protected resolvers — it includes session invalidation check
- The synchronous `require_auth()` is **deprecated** — do not use in new code
- Public resolvers (no auth): `login`, `acceptInvite`, `forgotPassword`, `resetPassword`
- All other resolvers are protected by default

---

## Authorization Rules

Four-level role hierarchy: `staff < dentist < admin < owner`. Higher roles inherit all lower permissions.

| Check | Who passes |
|-------|-----------|
| `require_auth_checked(pool)` | Any authenticated user |
| `require_role("dentist")` | dentist, admin, owner |
| `require_role("admin")` | admin, owner |
| `require_owner()` | owner only |

Rules:
- Enforce authorization in backend resolvers — never rely on frontend route guards alone
- Inviting owner/admin accounts requires `require_owner()`
- Inviting dentist/staff accounts requires `require_role("admin")`
- Admin-only operations: staff management, payroll, audit log, audit purge, petty cash reconciliation
- Owner-only operations: invite owner/admin, system configuration

---

## Audit Logging Rules

Every mutation and every SPI (sensitive personal information) read must be audit-logged.

```rust
// After successful commit:
let _ = audit(
    pool,
    user.id,
    &user.name,
    AuditAction::Created,   // or Updated, Deleted, Accessed
    "invoice",              // resource_type
    &invoice.id.to_string(),
    Some(&invoice.number),  // resource_name (optional)
    None,                   // details: Option<serde_json::Value>
).await;
```

Rules:
- Call `audit()` **after** successful `tx.commit()`, not inside the transaction
- For SPI reads (patient data, medical history, dental chart, treatment records): use action `Accessed`
- Audit writes are **non-fatal**: `let _ = audit(...).await` — a logging failure never blocks the primary operation
- Never log raw secrets, tokens, passwords, or PHI/SPI in the `details` field
- Use `correlation_id` for cross-service tracing, not patient-identifiable data

---

## Transaction Rules

Multi-step writes must use explicit transactions:

```rust
let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

sqlx::query!("INSERT INTO ...", ...).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
sqlx::query!("UPDATE ...", ...).execute(&mut *tx).await.map_err(AppError::Database).gql()?;

tx.commit().await.map_err(AppError::Database).gql()?;

// Audit AFTER commit
let _ = audit(pool, ...).await;
```

Rules:
- Use transactions when a mutation touches multiple tables
- Use transactions for read-then-write patterns (prevent race conditions)
- Keep transactions short — no external calls (S3, SES) inside a transaction
- Audit log entry is written after commit, not inside the transaction
- Cross-record validation (e.g., "all treatment records belong to same patient") happens inside the transaction

---

## Validation Rules

All validation is inline in resolvers — no shared validation middleware or layer.

Pattern:
```rust
if input.amount_cents <= 0 {
    return Err(AppError::BadRequest("Amount must be positive").extend());
}
```

Rules:
- Check preconditions early, before any database writes
- Return `AppError::BadRequest("reason")` for invalid input
- Return `AppError::NotFound("resource")` when a referenced entity doesn't exist
- Return `AppError::Conflict("reason")` for duplicate or state conflicts
- Server-side computation for derived values (subtotals, line totals) — never trust client-submitted totals
- Cross-record integrity validated via DB queries in the same transaction
- Role values validated against allowlist: `["owner", "admin", "dentist", "staff"]`
- Email normalized to lowercase before storage and lookup
- Duplicate email check before user creation

---

## Error Handling Rules

### AppError Enum

```rust
pub enum AppError {
    BadRequest(String),
    NotFound(String),
    Unauthorized(String),
    Forbidden(String),
    Conflict(String),
    Database(sqlx::Error),
    Internal(String),
}
```

### Usage Pattern

```rust
// Database errors:
.map_err(AppError::Database).gql()?

// Business errors:
return Err(AppError::BadRequest("Invoice already paid").extend())

// Not found:
return Err(AppError::NotFound("Patient not found").extend())
```

### Rules

- All resolvers return `AppResult<T>`
- Chain sqlx errors: `.map_err(AppError::Database).gql()?`
- Use `.extend()` to convert `AppError` into async-graphql `Error` with `code` extension
- Never expose internal database error details to the client in production
- Error codes in GraphQL response: `NOT_FOUND`, `UNAUTHORIZED`, `FORBIDDEN`, `BAD_REQUEST`, `CONFLICT`, `DATABASE_ERROR`, `INTERNAL_ERROR`

---

## Data Protection Rules

- GraphQL output types (`SimpleObject`) must never expose: `password_hash`, `invite_token_hash`, `invite_expires_at`, `reset_token_hash`, `reset_token_expires_at`
- The `User` output struct explicitly omits sensitive fields via `From<UserRow>`
- SPI resolvers (patient data, medical/dental history, treatment records, billing) must use `require_auth_checked(pool)` and call `audit()` with action `Accessed`
- All patient, appointment, treatment, billing, prescription, document, and user-account data is treated as SPI by default (see `#security-compliance.md`)

---

## Money and Totals Rules

- Store money as `i64` cents in Rust, `BIGINT` cents in PostgreSQL
- Never use `f64` or `DECIMAL` for money in application code
- Server computes all derived monetary values (subtotals, line totals, invoice totals)
- Never trust client-submitted totals — recompute from line items
- Display formatting (₱, decimals) is a frontend concern only

---

## SQLx Usage Rules

Full SQLx conventions are in `#database.md`. Key rules for resolver code:

- Use `sqlx::query!` / `query_as!` by default (compile-time checked)
- Use `query_as_unchecked!` only for custom enums, nullable LEFT JOINs, or complex expressions — document the reason in a comment
- Cast DECIMAL columns in SQL: `column::FLOAT8 AS column`
- After adding/modifying any checked query: run `cargo sqlx prepare --workspace`
- The `.sqlx/` directory must be committed

---

## Logging Rules

- Use `tracing` for structured logging (not `println!` or `eprintln!`)
- Never log: patient names, health conditions, treatment details, passwords, tokens, JWT secrets, database credentials
- Use `correlation_id` for cross-service request tracing
- Log at appropriate levels: `error` for failures, `warn` for degraded states, `info` for significant operations, `debug`/`trace` for development

---

## External Service Adapters

When a domain depends on an external service (SES, S3), use a trait-based abstraction:

```rust
#[async_trait]
pub trait EmailTransport: Send + Sync {
    async fn send(&self, job: &EmailJob) -> Result<(), TransportError>;
}
```

Rules:
- Define the trait in the domain module
- Implement concrete adapters separately (e.g., `SesTransport`, `S3AsyncTransport`)
- Inject via GraphQL context: `ctx.data_opt::<Arc<dyn EmailTransport>>()`
- Resolvers depend on the trait, never on concrete AWS SDK types
- This enables testing with mock implementations

---

## Backend Testing Expectations

Full testing standards are in `#testing-standards.md` and `#unit-testing.md`. Key expectations:

- Every new mutation needs: success test, permission test (anonymous → UNAUTHORIZED, wrong role → FORBIDDEN), validation test (bad input → BAD_REQUEST), and audit assertion
- Every auth-gated query needs at minimum: anonymous → UNAUTHORIZED test
- Use `#[sqlx::test]` with `PgPool` — never manual pool setup
- Tests seed their own data via helpers — never depend on migration seed data
- Assert both GraphQL response AND database state via `sqlx::query!()`
- Security-sensitive changes: verify no SPI in logs, emails, or S3 payloads

---

## Anti-Patterns

**DO NOT:**
- Create a service or repository layer — resolvers query the DB directly
- Put business logic in frontend stores — keep computation server-side
- Use `require_auth()` (sync, deprecated) — use `require_auth_checked(pool)` (async)
- Call `audit()` inside a transaction — call it after commit
- Hold a transaction open across external service calls (S3, SES)
- Expose `password_hash`, `invite_token_hash`, or `reset_token_hash` in GraphQL output
- Trust client-submitted monetary totals
- Use `f64` or `DECIMAL` for money in Rust code
- Log patient names, health data, or secrets
- Add a new domain without registering it in `domains/mod.rs` and `schema.rs`
- Skip `cargo sqlx prepare --workspace` after query/migration changes
- Use `println!` for logging — use `tracing`
- Add shared validation middleware — keep validation inline in resolvers
