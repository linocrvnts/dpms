# Test Standard — GC Dental System

## Scope

- **Backend**: 242 integration tests across 22 test files using `#[sqlx::test]`
- **Frontend**: 47 tests across 5 files using Vitest

---

## 1. Naming

### Backend

```
test_{mutation_or_query}_{expected_behavior}
```

| Pattern | Example |
|---------|---------|
| Success | `test_create_invoice_computes_totals_server_side` |
| Permission | `test_cancel_invoice_requires_admin` |
| Validation | `test_cash_out_rejects_zero_amount` |
| Not found | `test_update_nonexistent_appointment_returns_not_found` |
| Anonymous | `test_create_appointment_rejects_anonymous` |
| Audit | `test_create_appointment_writes_audit_log` |
| Edge case | `test_overpayment_still_marks_paid` |
| Cross-domain | `test_cash_payment_creates_cash_register_entry` |

### Frontend

```javascript
describe('useStoreName', () => {
  it('fetchX populates items and pagination')
  it('fetchX sets error on failure')
  it('mutationX returns the created entry')
})
```

---

## 2. Structure

Every test uses `// Arrange`, `// Act`, `// Assert` comments.

```rust
#[sqlx::test]
async fn test_example(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let resp = execute_with_vars(&schema, &ctx, QUERY, vars).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["field"], expected);

    // Assert — DB
    let db_val = sqlx::query_scalar!(...).fetch_one(&pool).await.unwrap();
    assert_eq!(db_val, expected);

    // Assert — audit
    assert_audit_logged(&pool, "resource", "action").await;
}
```

---

## 3. Assertions

### Backend

| Rule | Pattern |
|------|---------|
| Success | `assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors)` |
| DB verification | `sqlx::query_scalar!(...).fetch_one(&pool)` — compile-time checked |
| Error code | `assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"))` |
| Anonymous | `assert_unauthorized(&resp)` — handles both `require_auth` and `require_auth_checked` |
| Audit | `assert_audit_logged(&pool, "resource_type", "action").await` |
| Cross-domain | Direct `sqlx::query!` on the other domain's table |

Every success test must verify **both** the GraphQL response **and** at least one database column.

### Frontend

```javascript
expect(store.loading).toBe(false)
expect(store.error).toBe('')
expect(store.items).toHaveLength(2)
expect(gql).toHaveBeenCalledTimes(1)
expect(gql).not.toHaveBeenCalled()  // for guard logic
```

---

## 4. Mocking Strategy

### Backend — No mocks

All backend tests run against a real PostgreSQL database. `#[sqlx::test]` creates an isolated temporary database per test with full migrations applied. No mocking of database, auth, or GraphQL layers.

### Frontend — Mock `gql()` only

```javascript
vi.mock('@/lib/gqlClient', () => ({ gql: vi.fn() }))

// Success
gql.mockResolvedValueOnce({ invoices: { items: [...], total: 1, page: 1, pageSize: 20 } })

// Error
gql.mockRejectedValueOnce(new Error('Network error'))

// Mid-flight loading check
let resolve
gql.mockReturnValueOnce(new Promise(r => { resolve = r }))
const promise = store.fetchX()
expect(store.loading).toBe(true)
resolve({ ... })
await promise
```

---

## 5. Unit vs Integration

| Type | When | Framework |
|------|------|-----------|
| Backend integration | All resolvers, mutations, queries | `#[sqlx::test]` with `PgPool` |
| Frontend unit | Composables, utilities, pure functions | Vitest with `node` environment |
| Frontend store | Pinia stores (mock `gql()`) | Vitest with `pinia` test setup |

No backend unit tests (`#[test]`). Business logic lives in resolvers — integration tests are the correct primary strategy.

---

## 6. Async & Database

- Use `#[sqlx::test]` — never `#[tokio::test]` with manual pool setup
- Use `PgPool` signature — resolvers call `pool.begin()` internally
- Use `pool.clone()` before `test_schema(pool)` when the test needs the pool for DB assertions after schema creation
- The `dental_app` PostgreSQL user must have `CREATEDB` privilege
- Both `main.rs` and `server.rs` require `#![recursion_limit = "512"]`

---

## 7. Error & Edge Case Testing

### Required per mutation

| Category | When | Error code |
|----------|------|------------|
| Permission | Always | `FORBIDDEN` |
| Anonymous | Always | `assert_unauthorized(&resp)` |
| Validation | When input is validated | `BAD_REQUEST` |
| Not found | When ID lookup exists | `NOT_FOUND` |
| Conflict | When uniqueness enforced | `CONFLICT` |

### Edge cases to cover

- Overpayment (amount > total)
- Zero/negative amounts
- Petty cash overdraw (balance goes negative)
- Upsert idempotency (same input twice → 1 row)
- Cascade delete (parent deleted → children gone)
- Cross-domain side effects (cash payment → cash register entry)
- Rate history closure (new rate closes previous)

---

## 8. Fixtures & Helpers

All shared helpers live in `tests/helpers/mod.rs`. Domain-specific helpers (custom enum inserts) stay in the test file.

### Constants

```rust
KNOWN_HASH          // Argon2id hash for "ChangeMe123!"
SEED_BRANCH_ID      // "00000000-0000-0000-0000-000000000001"
SEED_TEMPLATE_ID    // "10000000-0000-0000-0000-000000000001"
```

### Seed functions

```rust
seed_user(&pool, "admin")                              // auto name + email
seed_user_named(&pool, "Doc", "Smith", "dentist")      // explicit name
seed_user_with_email(&pool, "doc@test.local", "dentist") // explicit email (login tests)
seed_patient(&pool)                                     // Jane Doe
seed_treatment(&pool, "Cleaning", 12000)                // name + price in cents
```

### Assertion helpers

```rust
error_code(&resp)                                       // extract GraphQL error code
assert_unauthorized(&resp)                              // both auth paths
assert_audit_logged(&pool, "invoice", "created").await  // verify audit_logs row
```

### Execution helpers

```rust
test_schema(pool)                                       // build GraphQL schema
auth_context(user_id, "Name", "role")                   // authenticated context
anon_context()                                          // anonymous context
execute(&schema, &ctx, query)                           // run query
execute_with_vars(&schema, &ctx, query, vars)           // run with variables
```

### Frontend test setup

```javascript
beforeEach(() => {
  setActivePinia(createPinia())
  store = useXStore()
  vi.clearAllMocks()
})
```

---

## 9. Do's and Don'ts

### Do

- Verify both GraphQL response and DB state in every success test
- Use `sqlx::query!()` (compile-time) for DB assertions
- Use shared helpers from `tests/helpers/mod.rs`
- Use `assert_unauthorized` for all anonymous rejection tests
- Use `assert_audit_logged` for all mutation audit verification
- Document seed migration dependencies with comments
- Keep domain-specific seed helpers (custom enum casts) in the test file
- Test cross-domain side effects in the test that triggers them
- Use `pool.clone()` when both schema and direct DB queries are needed

### Don't

- Don't declare local `KNOWN_HASH` or `seed_user` — import from helpers
- Don't use `#[tokio::test]` — use `#[sqlx::test]`
- Don't use runtime `sqlx::query()` for DB assertions — use `sqlx::query!()`
- Don't use `resp.errors[0].message.contains()` for error classification
- Don't depend on test execution order
- Don't seed more data than the test needs
- Don't skip DB verification on success tests
- Don't mock the database in backend tests

---

## Commands

```bash
# Backend
cargo test                          # all tests
cargo test --test billing_test      # single file

# Frontend
npm test                            # single run
npm run test:watch                  # watch mode
```
