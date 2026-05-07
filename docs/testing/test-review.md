# Test Suite Review — GC Dental System

**Date**: April 2026
**Scope**: Full backend (207 tests) + frontend (15 tests)
**Framework**: `#[sqlx::test]` (backend), Vitest (frontend)

---

## Executive Summary

**Overall quality: Medium-High**

| Metric | Count |
|--------|-------|
| Backend test files | 20 of 21 domains |
| Backend tests | 207 |
| Frontend test files | 2 |
| Frontend tests | 15 |
| Total assertions | 668 |
| Direct DB verifications | 179 |
| Error code assertions | 109 |
| Audit log verifications | 27 |

### Strengths

1. **Real database testing** — every test runs against PostgreSQL with full migrations, catching real SQL bugs
2. **Dual verification** — tests check both GraphQL response AND direct DB state
3. **Consistent coverage categories** — most files cover success + permission + validation + anonymous

### Weaknesses

1. `seed_user()` duplicated 20 times with 4 different signatures
2. No `branches` domain tests (only domain gap)
3. No frontend store or component tests
4. Inconsistent audit log verification (7 of 20 files)
5. No edge case tests for money calculations (commission proportional, payroll rounding)

---

## Coverage Matrix

| Module | Tests | Anon | Perm | Validation | NotFound | DB Verify | Audit |
|--------|-------|------|------|------------|----------|-----------|-------|
| appointments | 15 | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| attendance | 8 | ✅ | ✅ | ✅ | — | ✅ | — |
| audit | 11 | ✅ | ✅ | — | — | ✅ | ✅ |
| auth | 12 | ✅ | ✅ | — | — | ✅ | — |
| billing | 10 | ✅ | ✅ | ✅ | — | ✅ | — |
| **branches** | **0** | — | — | — | — | — | — |
| cash_register | 10 | ✅ | ✅ | ✅ | — | ✅ | — |
| clinic | 12 | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| commission | 6 | ✅ | ✅ | ✅ | — | ✅ | — |
| consent | 12 | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| dashboard | 9 | ✅ | — | — | — | — | — |
| dental_chart | 9 | ✅ | — | ✅ | — | ✅ | ✅ |
| dental_history | 8 | ✅ | — | — | — | ✅ | ✅ |
| inventory | 12 | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| medical_history | 8 | ✅ | — | — | — | ✅ | ✅ |
| notifications | 10 | ✅ | — | — | — | ✅ | — |
| patients | 12 | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| payroll | 8 | ✅ | ✅ | — | — | ✅ | — |
| staff | 11 | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| treatment_records | 11 | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| treatments | 13 | ✅ | ✅ | — | ✅ | ✅ | — |

---

## Best Patterns (Standard Candidates)

### 1. Dual Verification (Response + DB)

Every success test checks the GraphQL response AND queries the database directly. Catches serialization/mapping bugs.

**Example**: `billing_test.rs::test_cash_payment_creates_cash_register_entry`

### 2. Cross-Domain Side Effect Testing

Tests verify that mutations in one domain create expected rows in another domain's tables.

**Examples**:
- `billing_test.rs` — cash payment creates `cash_register_entries` row
- `appointments_test.rs` — appointment creation fires dentist notification
- `inventory_test.rs` — low stock adjustment creates notification

### 3. Seed-via-GraphQL Pattern

Complex tests seed data through GraphQL mutations (not raw SQL), testing the full stack.

**Example**: `billing_test.rs` creates invoices via `CreateInvoice`, then tests payments against them.

### 4. Error Code Helper

`error_code(&resp)` extracts the GraphQL error code cleanly, avoiding brittle string matching.

**Usage**: `assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"))`

### 5. Compile-Time DB Assertions

175 of 179 DB verification queries use `sqlx::query!()` (compile-time checked). Only 4 use runtime `sqlx::query()` (for custom enum inserts in payroll seeding).

---

## Quality Issues

### 1. Seed Helper Duplication

`seed_user()` is copy-pasted into all 20 test files with 4 different signatures:

```
seed_user(pool, role)                          — 12 files
seed_user(pool, email, role)                   — 1 file
seed_user(pool, first, last, role)             — 4 files
seed_user(pool, first, last, email, role)      — 1 file
```

`KNOWN_HASH` constant is also duplicated 20 times.

**Fix**: Move to `tests/helpers/mod.rs` with a unified signature.

### 2. Inconsistent Anonymous Rejection Pattern

PHI queries use `require_auth_checked` which wraps errors without the `code` extension. Tests handle this two ways:

```rust
// Pattern A (non-PHI) — clean
assert_eq!(error_code(&resp).as_deref(), Some("UNAUTHORIZED"));

// Pattern B (PHI) — brittle
assert!(resp.errors[0].message.contains("Authorization"));
```

**Fix**: Add `assert_unauthorized()` helper that handles both paths.

### 3. Dashboard Tests Have Zero DB Verification

`dashboard_test.rs` checks only GraphQL response values — never queries the DB directly. Inconsistent with the standard set by billing/inventory.

### 4. Missing Audit Assertions

13 of 20 test files don't verify audit log entries despite all mutations calling `audit()`.

### 5. No Negative/Boundary Tests for Money

No test verifies behavior with `i64::MAX`, negative discounts, zero-total invoices, or commission on zero-collected amounts.

---

## Missing Tests (High Value)

### Money & Financial (Critical)

| Test | Domain | Risk |
|------|--------|------|
| Commission proportional calculation with partial payments | commission | Wrong dentist pay |
| Billing progressive lock (update after invoice, after payment) | billing + treatment_records | Data corruption |
| Payroll end-to-end (attendance × rate + commission) | payroll | Wrong salary |
| Petty cash overdraw (draw > balance) | cash_register | Negative fund |
| Invoice with discount + tax computation edge cases | billing | Wrong totals |

### Authorization (Security)

| Test | Domain | Risk |
|------|--------|------|
| Accept invite with expired token | auth | Stale access |
| Accept invite with already-used token | auth | Token reuse |
| Staff accessing another branch's inventory | inventory | Data leak |
| Owner self-deactivation | staff | Lockout |

### Validation & Edge Cases

| Test | Domain |
|------|--------|
| Invoice with zero-quantity line | billing |
| Appointment with 0-minute duration | appointments |
| Batch transfer with duplicate from_item_id | inventory |
| Treatment record with empty lines array | treatment_records |
| Patient search with special characters | patients |

### Cross-Domain Workflows

| Test | Domains |
|------|---------|
| Complete & Record flow (appointment → treatment record) | appointments + treatment_records |
| Cancel invoice → re-generate from same records | billing + treatment_records |
| Commission rate change mid-period → correct payroll | commission + payroll |

### Frontend

| Test | File |
|------|------|
| Pinia store actions (billing, cashRegister, attendance) | stores/*.js |
| Money formatting edge cases in views | views/*.vue |
| Form dirty tracking composable | composables/ |

---

## Findings by Module

### billing (Best File — Reference Standard)
- **Strong**: Cross-domain (cash register), multi-step workflows, server-side computation
- **Weak**: No progressive lock tests, no discount/tax edge cases
- **Risk**: High — money bugs affect real revenue

### auth
- **Strong**: 12 tests, rate limiting, session invalidation via `password_changed_at`
- **Weak**: No `acceptInvite` flow, no expired token test
- **Risk**: Medium — onboarding flow untested

### appointments
- **Strong**: Working hours validation (3 tests), conflict detection (2 tests), notification side effect
- **Weak**: No status transition enforcement test
- **Risk**: Low — conflicts are advisory only

### inventory
- **Strong**: Transfer creates destination item, low stock notification, stock floor at zero
- **Weak**: No batch transfer test, no same-item-different-branch edge case
- **Risk**: Medium — stock accuracy

### commission
- **Strong**: Rate history closure, validation (role, range)
- **Weak**: No proportional calculation test (the 80-line SQL query)
- **Risk**: High — wrong commission = wrong dentist pay

### consent
- **Strong**: Immutability (duplicate → CONFLICT), template versioning, denormalized body
- **Weak**: No multi-signer test (patient + dentist on same statement)
- **Risk**: Low — legal compliance

### payroll
- **Strong**: Half-day/leave multipliers, paid leave inclusion
- **Weak**: Uses runtime `sqlx::query()` for seeding (4 instances), no commission integration
- **Risk**: Medium — salary accuracy

### branches
- **No tests at all** — only domain gap
- **Risk**: Medium — branch CRUD is admin-only but untested

### dashboard
- **Strong**: Cross-domain aggregation tests
- **Weak**: No DB verification (response-only assertions)
- **Risk**: Low — read-only

### Frontend
- **Strong**: `usePhoneInput` has 7 edge case tests, `formatMoney` has 8
- **Weak**: No store tests, no component tests, no form validation tests
- **Risk**: High — UI regressions undetectable

---

## Refactoring Recommendations

### 1. Consolidate Seed Helpers

Move to `tests/helpers/mod.rs`:

```rust
pub const KNOWN_HASH: &str = "...";
pub const SEED_BRANCH_ID: &str = "00000000-0000-0000-0000-000000000001";
pub const SEED_TEMPLATE_ID: &str = "10000000-0000-0000-0000-000000000001";

pub async fn seed_user(pool: &PgPool, role: &str) -> Uuid { ... }
pub async fn seed_user_named(pool: &PgPool, first: &str, last: &str, role: &str) -> Uuid { ... }
pub async fn seed_patient(pool: &PgPool) -> Uuid { ... }
pub async fn seed_treatment(pool: &PgPool, name: &str, price: i64) -> Uuid { ... }
```

### 2. Add Unified Auth Assertion Helper

```rust
pub fn assert_unauthorized(resp: &async_graphql::Response) {
    assert!(!resp.errors.is_empty());
    let is_code = error_code(resp).as_deref() == Some("UNAUTHORIZED");
    let is_msg = resp.errors[0].message.contains("Authorization");
    assert!(is_code || is_msg, "Expected UNAUTHORIZED, got: {:?}", resp.errors);
}
```

### 3. Add Audit Assertion Helper

```rust
pub async fn assert_audit_logged(pool: &PgPool, resource_type: &str, action: &str) {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM audit_logs WHERE resource_type = $1 AND action = $2",
        resource_type, action
    ).fetch_one(pool).await.unwrap().unwrap_or(0);
    assert!(count >= 1, "Expected audit log: {} {}", action, resource_type);
}
```

### 4. Extract Shared GraphQL Query Constants

For queries reused across test files (e.g. `CreateInvoice`, `AddPayment`):

```rust
// tests/helpers/queries.rs
pub const CREATE_INVOICE: &str = r#"mutation CreateInvoice($input: CreateInvoiceInput!) { ... }"#;
```

---

## Proposed Test Standard

### Naming
`test_{mutation_name}_{expected_behavior}`

### Structure
Every test uses `// Arrange`, `// Act`, `// Assert` comments.

### Required Categories Per Mutation

| Category | Required | Example |
|----------|----------|---------|
| Success + DB verify | ✅ Always | `test_create_invoice_computes_totals_server_side` |
| Permission (wrong role) | ✅ Always | `test_cancel_invoice_requires_admin` |
| Anonymous (no token) | ✅ Always | `test_anonymous_cannot_create_invoice` |
| Validation (bad input) | When applicable | `test_cash_out_rejects_zero_amount` |
| Not Found (bad ID) | When applicable | `test_update_nonexistent_appointment_returns_not_found` |
| Audit log | ✅ Always | `test_create_appointment_writes_audit_log` |
| Cross-domain side effect | When applicable | `test_cash_payment_creates_cash_register_entry` |

### Assertion Rules
- Verify GraphQL response AND at least one DB column
- Use `error_code()` for error type assertions
- Use `sqlx::query!()` (compile-time) for DB assertions
- Cross-domain side effects must be verified in the triggering test

### Don'ts
- Don't duplicate seed helpers — use `tests/helpers/mod.rs`
- Don't assert only on response — always verify DB state
- Don't use `message.contains()` for error type — use `error_code()` or `assert_unauthorized()`
- Don't depend on seed data without documenting the assumption in a comment

---

## Prioritized Action Plan

### Quick Wins (1–2 hours)

| # | Action | Impact |
|---|--------|--------|
| 1 | Move `KNOWN_HASH` + seed helpers to `helpers/mod.rs` | Eliminates 20× duplication |
| 2 | Add `assert_unauthorized()` helper | Fixes inconsistency in 8 PHI tests |
| 3 | Add `branches_test.rs` (~6 tests) | Closes only domain gap |

### Medium Improvements (half day)

| # | Action | Impact |
|---|--------|--------|
| 4 | Add audit assertions to 13 files missing them | Consistent HIPAA verification |
| 5 | Add DB verification to `dashboard_test.rs` | Matches standard |
| 6 | Add `acceptInvite` tests (success + expired) to `auth_test.rs` | Onboarding flow coverage |
| 7 | Add petty cash overdraw test | Fund balance integrity |

### High Impact Changes (1–2 days)

| # | Action | Impact |
|---|--------|--------|
| 8 | Commission proportional calculation test | Correct dentist pay |
| 9 | Billing progressive lock tests | Data integrity |
| 10 | Frontend store tests (billing, cashRegister, attendance) | UI regression detection |
| 11 | End-to-end financial workflow test | Full chain verification |
