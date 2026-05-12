---
inclusion: manual
---

# Unit Testing — Implementation Guide

Defines HOW to write tests: patterns, helpers, structure, and examples. For WHAT to test and WHEN, see `#testing-standards.md`.

## Backend Test Infrastructure

- Use `#[sqlx::test]` with `PgPool` for all backend tests. Never `#[tokio::test]` with manual pool setup.
- The `dental_app` PostgreSQL user must have `CREATEDB` for `sqlx::test` to work.
- Use `pool.clone()` before `test_schema(pool)` when the test also needs `&pool` for DB assertions.

## Shared Helpers (`tests/helpers/mod.rs`)

**Schema & context:**
- `test_schema(pool)` — builds a test GraphQL schema wired to the pool
- `auth_context(user_id, name, role)` — creates an authenticated AppContext
- `anon_context()` — creates an anonymous AppContext

**Execution:**
- `execute(schema, ctx, query)` — run a GraphQL query
- `execute_with_vars(schema, ctx, query, vars)` — run with variables

**Assertions:**
- `error_code(resp)` — extract error code from response
- `assert_unauthorized(resp)` — assert UNAUTHORIZED error (use this, not `resp.errors[0].message.contains()`)
- `assert_audit_logged(pool, resource_type, action)` — assert audit log entry (use this, not inline audit queries)

**Seeding:**
- `seed_user(pool, role)`, `seed_user_named(pool, first, last, role)`, `seed_user_with_email(pool, email, role)`
- `seed_patient(pool)`, `seed_treatment(pool, name, price_cents)`
- Constants: `KNOWN_HASH`, `SEED_BRANCH_ID`, `SEED_TEMPLATE_ID`

Import all helpers from `tests/helpers/mod.rs`. Never declare them locally.

## Test Structure

Every test follows Arrange / Act / Assert:

```rust
#[sqlx::test]
async fn test_create_invoice_success(pool: PgPool) {
    // Arrange
    let owner_id = seed_user_with_email(&pool, "owner@test.local", "owner").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(owner_id, "Owner", "owner");

    // Act
    let vars = Variables::from_json(json!({ "input": { ... } }));
    let resp = execute_with_vars(&schema, &ctx, MUTATION, vars).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["createInvoice"]["status"], "draft");

    // Assert — DB state
    let total: i64 = sqlx::query_scalar!("SELECT total_cents FROM invoices WHERE id = $1", id)
        .fetch_one(&pool).await.unwrap();
    assert_eq!(total, 50000);

    // Assert — audit
    assert_audit_logged(&pool, "invoice", "created").await;
}
```

## Backend Rules

1. Add `// Arrange`, `// Act`, `// Assert` comments to every test.
2. Every success test must assert both the GraphQL response AND at least one DB column via `sqlx::query!()`.
3. Use compile-time `sqlx::query!()` for DB assertions. Use runtime `sqlx::query()` only for seeding custom PostgreSQL enums.
4. When a mutation creates rows in another domain's table, assert those rows in the same test.
5. Backend tests seed their own data via `seed_user()` with unique UUIDs/emails. Never depend on migration seed data.

## Frontend Rules

1. Mock only `gql()` via `vi.mock('@/lib/gqlClient')`.
2. Use `setActivePinia(createPinia())` in `beforeEach`.
3. Test loading, error, success, and local state mutation for every store action.

## Config Validation Tests

When adding new config validation rules to `Config::validate()`, add corresponding tests:
- Test that missing required vars cause `from_env()` or `validate()` to return `Err`
- Test that invalid combinations (e.g., `s3_async` without `EVENTS_BUCKET`) fail fast
- Test that valid configurations pass validation
- Never log or assert against actual secret values in test output
