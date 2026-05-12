---
inclusion: manual
---

# API Standards

## Endpoint Structure

This project uses **GraphQL only** — there are no REST endpoints except two special cases:
- `GET /health` — returns `{"status":"ok"}`
- `POST /auth/logout` — clears HttpOnly cookie (cookie mode only)

All data operations go through `POST /graphql`. The frontend calls `gql(QUERY_STRING, variables)` from Pinia store actions.

## Request Format

GraphQL requests follow the standard `{ query, variables }` JSON body. Mutation inputs use `InputObject` structs:

- **Mutation inputs**: wrapped in a single `input` argument — e.g. `createInvoice(input: CreateInvoiceInput!)`
- **Query filters**: passed as an optional `filter` argument — e.g. `invoices(filter: InvoiceFilter)`
- **Simple lookups**: use positional scalar arguments — e.g. `invoice(id: UUID!)`
- **Validation**: performed inline in resolvers. No shared validation layer. Resolvers return `AppError::BadRequest("message")` for invalid input.

## Response Format

**Success** — standard GraphQL `{ data: { ... } }`. Mutations return the full created/updated object (not just an ID). Delete operations return `bool`.

**Paginated lists** — always return this shape:
```graphql
{
  items: [T]
  total: Int      # total matching rows (for page count)
  page: Int       # current page (1-based)
  pageSize: Int   # items per page
}
```
Defaults: `page = 1`, `pageSize = 20`, max `pageSize = 100`.

**Errors** — standard GraphQL `{ errors: [{ message, extensions: { code } }] }`. Error codes:
| Code | Meaning |
|------|---------|
| `NOT_FOUND` | Resource doesn't exist |
| `UNAUTHORIZED` | Missing/invalid/expired token |
| `FORBIDDEN` | Authenticated but insufficient role |
| `BAD_REQUEST` | Invalid input or business rule violation |
| `CONFLICT` | Duplicate or state conflict |
| `DATABASE_ERROR` | sqlx error (should not leak details in production) |
| `INTERNAL_ERROR` | Argon2 or unexpected failure |

## Validation

- All validation lives in resolver functions (`query.rs` / `mutation.rs`) — no middleware or shared validator
- Pattern: check preconditions early, return `AppError::BadRequest("reason").extend()` on failure
- Server-side computation for derived values (e.g. `subtotal_cents` computed from line items, not trusted from client)
- Cross-record validation done via DB queries in the same transaction (e.g. "all treatment records must belong to same patient")

## Authentication

Every protected resolver starts with an auth check:
```rust
app_ctx.require_auth_checked(pool).gql()?;  // standard — async, includes password-change revocation check
app_ctx.require_role("admin").gql()?;       // admin or owner
app_ctx.require_owner().gql()?;             // owner only
```

`require_auth_checked(pool)` is the required default for all protected resolvers. It validates the JWT and checks `password_changed_at` for session invalidation.

> **Deprecated**: `require_auth()` (sync) exists in the codebase but must not be used in new code. It lacks the password-change revocation check. See `#backend-standards.md` for full auth/authorization rules.

For patient data, SPI, billing, appointments, treatment records, prescriptions, and documents: resolvers must also call `audit()` with action `"accessed"`. See `#security-compliance.md` for audit requirements.

Frontend sends `Authorization: Bearer <token>` header via `authHeaders()` in `gqlClient.js`. Cookie mode alternatively uses HttpOnly cookie.

## Error Handling

- Resolvers return `AppResult<T>` (alias for `Result<T, async_graphql::Error>`)
- sqlx errors: `.map_err(AppError::Database).gql()?`
- Business errors: `return Err(AppError::BadRequest("msg").extend())`
- Not found: `return Err(AppError::NotFound("msg").extend())`
- Audit logging is **non-fatal** — failures are silently ignored (`let _ = audit(...).await`)
- Frontend catches errors from `gql()` as thrown `Error` objects with `.code` and `.message`

## Conventions

**Naming**:
- Queries: noun-based — `invoice(id)`, `invoices(filter)`, `billingummary(year, month)`
- Mutations: verb-based — `createInvoice`, `addInvoicePayment`, `cancelInvoice`, `generateInvoiceFromRecords`
- Filter types: `{Domain}Filter` — e.g. `InvoiceFilter`, `CashRegisterFilter`
- Page types: `{Domain}Page` — e.g. `InvoicePage`

**Pagination & Filtering**:
- Filter fields are all `Option` — `None` means "no filter" (SQL: `$1::type IS NULL OR column = $1`)
- `page` and `pageSize` live inside the filter `InputObject`, not as separate arguments
- Count query mirrors the filter query exactly (same WHERE clause)

**Mutations**:
- Multi-step writes use explicit `pool.begin()` / `tx.commit()` transactions
- Mutations return the full object after write (re-fetched with JOINs)
- Audit log entry written after successful commit, using `audit()` helper
- Money always as `i64` cents in inputs and outputs — never floats

**Scalars**:
- `UUID` — standard UUID string
- `NaiveDate` — ISO 8601 `"YYYY-MM-DD"`
- Money — `Int` (cents as i64/i32)

## External Service Adapters

When a domain depends on an external service (SES, S3, etc.), use a trait-based abstraction:

- Define a trait for the capability (e.g., `EmailTransport`) in the domain module
- Implement concrete adapters (e.g., `SesTransport`, `S3AsyncTransport`) separately
- Inject the trait object via GraphQL context (`ctx.data_opt::<Arc<dyn Trait>>()`)
- Resolvers depend on the trait, never on the concrete AWS SDK types directly
- This enables testing with mock implementations and swapping delivery modes without changing domain logic

Example: the `mailer` domain defines `EmailTransport` trait. The `invite_user` mutation calls `transport.send(&job)` without knowing whether it goes to SES directly or to S3 for async processing.
