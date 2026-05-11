# Tasks — Commissions

## Phase 1: Database Migration

- [x] 1. Rename `treatment_record_dentists` table to `treatment_record_staff`; rename `dentist_name` column to `staff_name`; rename indexes accordingly — _Req: 10_
- [x] 2. Add `lab_fee_cents BIGINT` column to `treatment_record_lines` (nullable) — _Req: 13_
- [x] 3. Add `quantity INT NOT NULL DEFAULT 1` column to `treatment_record_lines` — _Req: 14_
- [x] 4. Create `commission_rules` table with all columns, indexes, and trigger — _Req: 1, 2, 3, 4, 5, 6, 7, 9_
- [x] 5. Create `commission_ledger` table with all columns, unique constraint, indexes, and trigger — _Req: 26, 27, 28_
- [x] 6. Seed `commission_rules` with all stakeholder-provided rates (dentist, assistant, assistant_2, receptionist) — _Req: 1_
- [x] 7. Run `cargo sqlx prepare --workspace` to update .sqlx/ cache — _Non-negotiable rule_

## Phase 2: Backend — Treatment Record Staff Extension

- [x] 8. Rename `TreatmentRecordDentist` model to `TreatmentRecordStaff`; update `dentist_name` → `staff_name` field; extend role values documentation — _Req: 10, 12_
- [x] 9. Update `TreatmentRecordDentistInput` → `TreatmentRecordStaffInput`; accept roles: primary, assisting, assistant, assistant_2, receptionist — _Req: 10, 11_
- [x] 10. Update `createTreatmentRecord` mutation to use new table name and accept extended roles — _Req: 10, 11_
- [x] 11. Update `updateTreatmentRecord` mutation to use new table name and accept extended roles — _Req: 10, 11_
- [x] 12. Update treatment record queries to read from `treatment_record_staff` with new column names — _Req: 10_
- [x] 13. Add `lab_fee_cents` and `quantity` to `TreatmentRecordLine` model and `TreatmentRecordLineInput` — _Req: 13, 14_
- [x] 14. Update treatment record line insert/update queries to persist `lab_fee_cents` and `quantity` — _Req: 13, 14_
- [x] 15. Maintain backward-compatible GraphQL field aliases if needed (`dentists` → `staff` with deprecation notice or keep both) — _Req: 10_

## Phase 3: Backend — Commission Rules Domain

- [x] 16. Create `src/domains/commissions/mod.rs` — module registration — _Req: 1_
- [x] 17. Create `src/domains/commissions/model.rs` — CommissionRule, CommissionLedgerEntry, input/output types — _Req: 1, 26_
- [x] 18. Create `src/domains/commissions/query.rs` — `commissionRules` (admin), `commissionBreakdown` (admin), `myCommissions` (self) — _Req: 8, 41, 42, 43_
- [x] 19. Create `src/domains/commissions/mutation.rs` — `createCommissionRule`, `updateCommissionRule`, `deactivateCommissionRule`, `overrideCommission` — _Req: 8, 31, 32, 33_
- [x] 20. Register commissions domain in `src/domains/mod.rs` (add to query/mutation root) — _Req: 1_
- [x] 21. Implement audit logging for all commission rule mutations and override — _Req: 44, 45_

## Phase 4: Backend — Commission Calculation Engine

- [x] 22. Create `src/domains/commissions/engine.rs` — core `compute_commissions(tx, invoice_id, now)` function — _Req: 15, 16, 18_
- [x] 23. Implement idempotency check: skip if non-voided entries already exist for invoice — _Req: 24, 27_
- [x] 24. Implement rule loading: fetch all active rules into memory — _Req: 7, 49_
- [x] 25. Implement rule matching: treatment_id > procedure_match > category priority — _Req: 7_
- [x] 26. Implement standard fixed formula: `rate_value × quantity` — _Req: 3, 4_
- [x] 27. Implement standard percent formula: `(amount_charged_cents × rate_value) / 10_000` — _Req: 3_
- [x] 28. Implement denture formula: `(lab_fee_cents + 100_000) × 3000 / 10_000` — _Req: 6, 22_
- [x] 29. Implement dentist split: `floor(raw / dentist_count)` for primary/assisting roles only — _Req: 19, 20_
- [x] 30. Implement record-level threshold evaluation: sum qualifying lines, compare to threshold_cents — _Req: 5, 21_
- [x] 31. Implement rule snapshotting: serialize rule + computation details to JSONB — _Req: 23, 46, 47_
- [x] 32. Implement ledger entry insertion with `ON CONFLICT DO NOTHING` — _Req: 24, 27_
- [x] 33. Implement commission voiding: `void_commissions_for_invoice(tx, invoice_id, reason, now)` — _Req: 29_

## Phase 5: Backend — Billing Integration

- [x] 34. Modify `addInvoicePayment` mutation: after setting status to 'paid', call `compute_commissions` — _Req: 15_
- [x] 35. Modify `cancelInvoice` mutation: call `void_commissions_for_invoice` before/after status change — _Req: 29_
- [x] 36. Add audit log entries for commission.earned and commission.voided events — _Req: 44_

## Phase 6: Backend — Payroll Integration

- [x] 37. Extend `PayrollEntry` model: add `commission_cents: i64`, `commission_count: i32` — _Req: 35_
- [x] 38. Extend `PayrollSummary` model: add `total_commission_cents: i64` — _Req: 39_
- [x] 39. Update `total_pay_cents` computation: `base_salary_cents + commission_cents` — _Req: 36_
- [x] 40. Update `total_payroll_cents` computation: `total_base_salary_cents + total_commission_cents` — _Req: 39_
- [x] 41. Add commission aggregation subquery to `payroll_summary`: SUM(final_amount_cents) grouped by user_id WHERE earned_at in period AND status IN ('earned', 'overridden') — _Req: 38_
- [x] 42. Verify payroll query handles the dual pay period correctly (frontend sends appropriate dates) — _Req: 37_

## Phase 7: Frontend — Payroll View Updates

- [x] 43. Update `stores/payroll.js` PAYROLL_SUMMARY_QUERY to include `commissionCents`, `commissionCount`, `totalCommissionCents` — _Req: 35, 39_
- [x] 44. Add "Dentist Payroll" / "Staff Payroll" toggle to PayrollView period selector — _Req: 37_
- [x] 45. Update period options: Dentist = "5th–19th" / "20th–4th"; Staff = "1st–15th" / "16th–End" — _Req: 37_
- [x] 46. Add "Commission" column to payroll table between "Base Salary" and "Total Pay" — _Req: 40_
- [x] 47. Add "Total Commissions" KPI card to payroll summary — _Req: 39_
- [x] 48. Update "Total Payroll" KPI card to reflect base + commission — _Req: 36_
- [x] 49. Make commission cell clickable to open CommissionBreakdownModal — _Req: 41_

## Phase 8: Frontend — Commission Breakdown & Override

- [x] 50. Create `stores/commissions.js` — fetchBreakdown, fetchMyCommissions, overrideCommission — _Req: 41, 31_
- [x] 51. Create `CommissionBreakdownModal.vue` — table of commission entries for a user/period with procedure name, amount, status — _Req: 42_
- [x] 52. Create `CommissionOverrideModal.vue` — admin form: computed amount (read-only), override amount input, reason (required), save — _Req: 31, 32, 33_
- [x] 53. Wire override modal from breakdown modal (admin-only button per entry) — _Req: 31_

## Phase 9: Frontend — Treatment Record Staff Extension

- [x] 54. Update TreatmentRecordModal to allow adding assistant, assistant_2, and receptionist staff — _Req: 11, 12_
- [x] 55. Add lab_fee_cents input field (shown conditionally for denture procedures) — _Req: 13_
- [x] 56. Add quantity input field (shown when per-unit type is not 'procedure') — _Req: 14_

## Phase 10: Frontend — Commission Rules Admin UI (Safeguards Refactor)

- [x] 64. Add `commissionRules` list query and `createCommissionRule`, `updateCommissionRule`, `deactivateCommissionRule` actions to `stores/commissions.js` — _Req: 51, 52_
- [x] 65. Create `components/settings/CommissionRulesTab.vue` — grouped-by-category table with collapsible sections, Expand All/Collapse All, loading/empty/error states — _Req: 52, 53, 58, 69_
- [x] 66. Create `components/settings/CommissionRuleModal.vue` — create/edit form with validation — _Req: 54, 55, 57_
- [x] 67. Add deactivation confirmation and action to CommissionRulesTab — _Req: 56_
- [x] 68. Register "Commission Rules" tab in `SettingsView.vue` (admin-only) and render CommissionRulesTab — _Req: 51, 59_
- [x] 69. Run `npm run build` — verify frontend builds — _Non-negotiable rule_
- [x] 70. Refactor CommissionRuleModal to use treatment selection as primary method — add treatment picker (select from catalogue), auto-populate category from treatment — _Req: 60, 68_
- [x] 71. Add "Advanced: Pattern Match" toggle in CommissionRuleModal — show procedure_match field only when toggled, clearly labeled as advanced fallback — _Req: 61_
- [x] 72. Replace free-text category input with controlled dropdown populated from treatment catalogue categories — _Req: 62_
- [x] 73. Add duplicate/conflict validation to `createCommissionRule` and `updateCommissionRule` backend mutations — check for existing active rule with same treatment_id + clinical_role — _Req: 63_
- [x] 74. Add overlap warning query: when saving a pattern-based rule, return list of existing rules whose procedure_match could overlap — _Req: 64_
- [x] 75. Add preview panel to CommissionRuleModal — show matched treatments, formula description, sample commission calculation — _Req: 65_
- [x] 76. Fix denture formula UX — hide rate fields when denture selected, show formula as read-only text — _Req: 66_
- [x] 77. Make threshold_scope required when threshold is set — add validation, no hidden default — _Req: 67_
- [x] 78. Update CommissionRulesTab grouping to use explicit category field from rules (populated from treatment catalogue) instead of inferring from procedure_match — _Req: 68_
- [x] 79. Run `npm run build` — verify frontend builds — _Non-negotiable rule_
- [x] 80. Run `cargo check` — verify backend compiles — _Non-negotiable rule_
- [x] 81. Run `cargo sqlx prepare --workspace` — verify .sqlx/ cache is current (if queries changed) — _Non-negotiable rule_

## Phase 11: Verification & Cleanup

- [x] 57. Run `cargo check` — verify backend compiles — _Non-negotiable rule_
- [x] 58. Run `npm run build` — verify frontend builds — _Non-negotiable rule_
- [x] 59. Run `cargo sqlx prepare --workspace` — verify .sqlx/ cache is current — _Non-negotiable rule_
- [x] 60. Verify commission engine idempotency: calling compute_commissions twice for same invoice produces no duplicates — _Req: 24_
- [x] 61. Verify void flow: cancel invoice → all commission entries voided — _Req: 29_
- [x] 62. Verify override flow: admin override → final_amount updated, computed preserved — _Req: 31, 32_
- [x] 63. Verify payroll integration: commission_cents appears correctly in payroll summary — _Req: 35, 36_

## Phase 12: Treatment Catalogue Expansion & Rule Linking

- [x] 82. Expand treatment catalogue seed in `bootstrap.sh` — add all specific procedure variants required by commission rules (restorations, ortho packages, crown types, retainers, etc.) — _Req: 70, 71_
- [x] 83. Create migration to link existing seeded commission rules to their corresponding `treatment_id` — UPDATE commission_rules SET treatment_id = (SELECT id FROM treatments WHERE name = ...) — _Req: 72_
- [x] 84. Create migration to add CHECK constraint on `treatment_record_staff.role` — _Req: 74_
- [ ] 85. Run `./migrate.sh` and `./bootstrap.sh` to verify seed data is consistent — _Req: 70_
- [x] 86. Run `cargo sqlx prepare --workspace` — _Non-negotiable rule_
- [x] 87. Run `cargo check` — _Non-negotiable rule_

## Phase 13: Frontend — Clinical Role Validation & Coverage Report

- [x] 88. Add soft validation warning in TreatmentRecordModal when clinical role doesn't match user's system role — _Req: 75, 76_
- [x] 89. Create `CommissionCoveragePanel.vue` — summary panel showing treatments with/without rules, pattern-only rules, conflicts — _Req: 77, 78_
- [x] 90. Integrate coverage panel into CommissionRulesTab as a collapsible summary section — _Req: 78_
- [x] 91. Run `npm run build` — verify frontend builds — _Non-negotiable rule_

## Acceptance Criteria

### Commission Rules
- [x] Admin can create, update, and deactivate commission rules
- [x] Rules are seeded with all stakeholder-provided rates
- [x] Rule matching follows priority: treatment_id > procedure_match > category

### Commission Calculation
- [x] Commission is computed only when invoice is fully paid (not on partial payment)
- [x] No duplicate ledger entries are created (idempotency)
- [x] Dentist commission is split equally when multiple dentists are on a record
- [x] Assistant/receptionist commissions are not affected by dentist split
- [x] Denture formula correctly uses lab_fee_cents + ₱1,000 × 30%
- [x] Record-level thresholds are evaluated correctly (assistant restoration > ₱4,000)
- [x] Rule snapshot is stored on each ledger entry

### Commission Ledger
- [x] Entries have status: earned, overridden, or voided
- [x] Voiding an invoice voids all related commission entries
- [x] Admin can override any earned entry with a reason
- [x] Override preserves original computed amount

### Payroll Integration
- [x] Commission column appears in payroll table
- [x] total_pay = base_salary + commission
- [x] Dentist pay periods: 5th–19th, 20th–4th
- [x] Staff pay periods: 1st–15th, 16th–end
- [x] Total Commissions KPI card shows correct sum

### Staff Self-View
- [x] Staff can view their own commission breakdown
- [x] Staff cannot view other staff's commissions
- [x] Breakdown shows procedure name, amount, status, earned date

### Audit
- [x] All commission events are audit-logged (earned, overridden, voided)
- [x] All rule changes are audit-logged (created, updated, deactivated)
- [x] rule_snapshot JSONB captures exact rule at computation time

## Notes

- All tasks are pending — implementation has not started
- Migration must not be run until specs are reviewed and approved
- The table rename (treatment_record_dentists → treatment_record_staff) requires updating all backend references — grep for all occurrences
- GraphQL backward compatibility: consider keeping `dentists` field as an alias for `staff` filtered to primary/assisting roles
- Commission seed data should match the rate tables in `docs/commissions/README.md` exactly
