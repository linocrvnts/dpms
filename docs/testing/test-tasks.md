# Test Improvement Tasks — GC Dental System

---

## Quick Wins

### QW-1: Migrate remaining 19 test files to shared seed helpers

**Description**: `billing_test.rs` and `branches_test.rs` already use the consolidated helpers in `tests/helpers/mod.rs`. The remaining 19 test files still declare their own `KNOWN_HASH`, `seed_user`, `seed_patient`, and `seed_treatment`. Remove the local copies and import from helpers.

**Scope**: All files in `backend/tests/*_test.rs` except `billing_test.rs` and `branches_test.rs`

**Acceptance Criteria**:
- No test file contains a local `const KNOWN_HASH`
- No test file contains a local `async fn seed_user`
- No test file contains a local `async fn seed_patient` or `async fn seed_treatment`
- All 235 tests pass
- `cargo test` produces no "unused" warnings for helpers

**Effort**: S (1–2 hours, mechanical find-and-replace)
**Priority**: High

---

### QW-2: Replace all anonymous rejection patterns with `assert_unauthorized`

**Description**: 8 PHI domain tests use `resp.errors[0].message.contains("Authorization")` while 12 others use `error_code()`. Standardize all anonymous rejection tests to use `assert_unauthorized(&resp)` from helpers.

**Scope**: `appointments_test.rs`, `dental_chart_test.rs`, `dental_history_test.rs`, `medical_history_test.rs`, `patients_test.rs`, `treatment_records_test.rs`

**Acceptance Criteria**:
- Zero occurrences of `.message.contains("Authorization")` in test files
- All anonymous rejection tests use `assert_unauthorized(&resp)`
- All tests pass

**Effort**: S (30 minutes)
**Priority**: High

---

### QW-3: Add `assert_audit_logged` to the 13 test files missing audit verification

**Description**: Only 7 of 21 test files verify audit log entries. Every mutation calls `audit()` — the tests should verify it. Add one `assert_audit_logged` call to each existing success test in the 13 files that lack it.

**Scope**: `attendance_test.rs`, `auth_test.rs`, `billing_test.rs` (partially done), `cash_register_test.rs`, `commission_test.rs`, `consent_test.rs`, `dashboard_test.rs`, `inventory_test.rs`, `notifications_test.rs`, `payroll_test.rs`, `treatments_test.rs`

**Acceptance Criteria**:
- Every test file with mutation success tests has at least one `assert_audit_logged` call
- All tests pass

**Effort**: S (1 hour)
**Priority**: Medium

---

## Medium Improvements

### MI-1: Add `acceptInvite` tests to auth domain

**Description**: The invite flow has `inviteUser` tested but `acceptInvite` has zero coverage. This is the onboarding path for new staff — if it breaks, no one can join.

**Scope**: `backend/tests/auth_test.rs`

**Acceptance Criteria**:
- `test_accept_invite_success` — invite user, accept with new password, verify token returned, `invite_token` cleared in DB, `must_change_password = false`
- `test_accept_invite_expired_token` — seed user with `invite_expires_at` in the past → UNAUTHORIZED
- `test_accept_invite_already_used_token` — accept once, try again → UNAUTHORIZED
- All tests pass

**Effort**: M (2–3 hours)
**Priority**: High

---

### MI-2: Add petty cash overdraw test

**Description**: No test verifies what happens when a petty cash draw exceeds the fund balance. The current code allows `balance_cents` to go negative — the test should document this behavior.

**Scope**: `backend/tests/cash_register_test.rs`

**Acceptance Criteria**:
- `test_petty_cash_draw_exceeding_balance_goes_negative` — reconcile to ₱200, draw ₱500, verify DB `balance_cents = -30000`
- Test passes (or if the code should reject this, the test documents the expected BAD_REQUEST)

**Effort**: S (30 minutes)
**Priority**: Medium

---

### MI-3: Add DB verification to dashboard tests

**Description**: `dashboard_test.rs` checks only GraphQL response values — never queries the DB directly. This is inconsistent with the standard. Add DB row count assertions to verify the seeded data matches the KPI outputs.

**Scope**: `backend/tests/dashboard_test.rs`

**Acceptance Criteria**:
- `test_dashboard_stats_counts_today_appointments` verifies appointment row count via `sqlx::query_scalar!`
- `test_dashboard_stats_billing_current_month` verifies invoice and payment rows in DB
- All tests pass

**Effort**: S (30 minutes)
**Priority**: Low

---

### MI-4: Add batch transfer test to inventory domain

**Description**: `batchTransferStock` mutation has zero test coverage. It's the only inventory mutation without tests.

**Scope**: `backend/tests/inventory_test.rs`

**Acceptance Criteria**:
- `test_batch_transfer_stock_success` — transfer 2 items in one call, verify source stock reduced, destination items created, `stock_transfers` rows exist
- `test_batch_transfer_rejects_zero_quantity` — line with quantity 0 → BAD_REQUEST
- `test_batch_transfer_rejects_insufficient_stock` — source has 3 units, request 10 → BAD_REQUEST
- All tests pass

**Effort**: M (1–2 hours)
**Priority**: Medium

---

### MI-5: Add status transition test to appointments domain

**Description**: The appointment status flow (`pending → confirmed → completed | no_show | cancelled`) is documented but not tested. Verify that `updateAppointment` correctly transitions between statuses.

**Scope**: `backend/tests/appointments_test.rs`

**Acceptance Criteria**:
- `test_update_appointment_confirms_pending` — pending → confirmed via status update
- `test_update_appointment_completes_confirmed` — confirmed → completed
- DB status column verified after each transition

**Effort**: S (1 hour)
**Priority**: Low

---

## High Impact Changes

### HI-1: Commission proportional calculation test

**Description**: The commission report query contains an 80-line SQL CTE that computes `commission = (collected/total) × rate` with proportional partial payments. This is the highest-risk untested code — wrong commission means wrong dentist pay.

**Scope**: `backend/tests/commission_test.rs`

**Acceptance Criteria**:
- `test_commission_report_proportional_calculation` — seed:
  - Commission rate: primary 40%
  - Treatment record with ₱10,000 charged, linked to invoice
  - Invoice partially paid (₱6,000 of ₱10,000)
  - Verify: `commissionReport` returns `totalCollectedCents = 6000`, `commissionCents = 2400` (6000 × 40%)
- `test_commission_report_zero_collected_returns_zero_commission` — invoice exists but no payments → commission = 0
- `test_commission_report_uses_rate_active_on_record_date` — rate changed mid-period, verify the rate active on the treatment record date is used
- All tests pass

**Effort**: L (3–4 hours — complex seed data across 5 tables)
**Priority**: High

---

### HI-2: Billing progressive lock tests

**Description**: Treatment records become progressively read-only as billing advances: editable → procedures locked after invoice → fully locked after payment (non-admin). This is documented in the business rules but has zero test coverage.

**Scope**: `backend/tests/billing_test.rs` or new `backend/tests/billing_lock_test.rs`

**Acceptance Criteria**:
- `test_treatment_record_editable_before_invoice` — update lines succeeds when no invoice linked
- `test_treatment_record_lines_locked_after_invoice` — generate invoice, try to update lines → verify behavior (currently the code may not enforce this — test documents actual behavior)
- `test_treatment_record_fully_locked_after_payment` — generate invoice, add payment, try to update → verify behavior for non-admin
- `test_admin_can_update_after_payment` — admin override succeeds
- All tests pass (or fail, documenting missing enforcement)

**Effort**: L (3–4 hours)
**Priority**: High

---

### HI-3: End-to-end financial workflow test

**Description**: Test the complete money flow: appointment → treatment record → invoice → payment → cash register entry → commission → payroll. This is the single most valuable test for catching cross-domain integration bugs.

**Scope**: New file `backend/tests/financial_workflow_test.rs`

**Acceptance Criteria**:
- Single test that:
  1. Seeds a dentist with daily rate + commission rate
  2. Creates an appointment
  3. Creates a treatment record with procedure lines and dentist assignment
  4. Generates an invoice from the treatment record
  5. Records a cash payment
  6. Verifies cash register entry created
  7. Queries commission report — verifies commission calculated correctly
  8. Seeds attendance for the period
  9. Queries payroll summary — verifies `totalPayCents = baseSalary + commission`
- All intermediate DB states verified
- Test passes

**Effort**: L (4–6 hours)
**Priority**: Medium

---

### HI-4: Frontend store tests

**Description**: All 10 Pinia stores have zero test coverage. The stores are thin GraphQL wrappers, but they manage loading/error state and transform responses. Start with the 3 highest-risk stores.

**Scope**: `frontend/src/stores/billing.test.js`, `frontend/src/stores/cashRegister.test.js`, `frontend/src/stores/attendance.test.js`

**Acceptance Criteria**:
- Each store test file mocks `gql()` and verifies:
  - `fetchX()` sets `loading = true` during call, `false` after
  - `fetchX()` populates the correct `ref` with response data
  - `fetchX()` sets `error` on failure
  - Mutation actions return the created/updated object
- At least 5 tests per store (15 total)
- `npm test` passes

**Effort**: L (4–6 hours)
**Priority**: Medium

---

### HI-5: Cancel-and-regenerate invoice workflow test

**Description**: The cancel → re-invoice flow is a critical business path: cancel an invoice, verify treatment records are unlinked, then generate a new invoice from the same records. This tests the full lifecycle.

**Scope**: `backend/tests/billing_test.rs`

**Acceptance Criteria**:
- `test_cancel_then_regenerate_invoice_from_same_records` — generate invoice from 2 records, cancel it, generate a new invoice from the same 2 records, verify new invoice has correct total and records are re-linked
- DB state verified at each step (linked → unlinked → re-linked)
- Test passes

**Effort**: M (1–2 hours)
**Priority**: Medium
