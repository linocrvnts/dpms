# Requirements — Commissions

## Goal

Implement a staff commission system that automatically computes commissions when invoices are fully paid, based on configurable per-procedure rates for dentists, assistants, and receptionists. Commissions integrate into the existing payroll view and support admin overrides.

## Actors / Roles

- **Dentist** — earns commission on procedures performed (clinical_role: primary, assisting)
- **Assistant** — earns commission on select procedures (clinical_role: assistant, assistant_2)
- **Receptionist** — earns commission on select orthodontic installations (clinical_role: receptionist)
- **Admin / Owner** — manages commission rules, views all commissions, applies overrides
- **Any authenticated staff** — can view their own earned commissions

## User Stories

- As a dentist, I want to see my earned commissions in my payroll summary so I know my total compensation
- As an assistant, I want to earn commissions on orthodontic installations and qualifying general dentistry procedures
- As an admin, I want to configure commission rates per procedure and role so the system calculates automatically
- As an admin, I want to override a commission amount when the standard calculation doesn't apply
- As an admin, I want commissions to appear in the payroll view alongside base salary
- As staff, I want to view a breakdown of my commissions for a pay period

## Functional Requirements

### Commission Rules (Configuration)

1. THE SYSTEM SHALL maintain a set of commission rules that define: target procedure (by treatment_id, category, or procedure name pattern), clinical role, rate type (percent or fixed), rate value, per-unit type, and optional threshold
2. THE SYSTEM SHALL support the following clinical roles for commission rules: `primary`, `assisting`, `assistant`, `assistant_2`, `receptionist`
3. THE SYSTEM SHALL support two rate types: `percent` (basis points, e.g. 3000 = 30%) and `fixed` (centavos)
4. THE SYSTEM SHALL support the following per-unit types: `procedure` (default), `surface`, `canal`, `tooth`, `arch`, `unit`
5. THE SYSTEM SHALL support a threshold condition where commission is only earned if the total charged for matching procedures in a record exceeds a specified amount
6. THE SYSTEM SHALL support a special `denture` formula: `(lab_fee_cents + 100_000) × 30%`
7. THE SYSTEM SHALL match rules by priority: exact treatment_id > procedure name pattern > category
8. THE SYSTEM SHALL allow admin to create, update, activate, and deactivate commission rules
9. THE SYSTEM SHALL use a single active rule set (no effective date ranges for MVP)

### Staff Tracking on Treatment Records

10. THE SYSTEM SHALL extend `treatment_record_dentists` (renamed to `treatment_record_staff`) to support roles: `primary`, `assisting`, `assistant`, `assistant_2`, `receptionist`
11. THE SYSTEM SHALL allow recording which assistant(s) and receptionist were present during a procedure
12. THE SYSTEM SHALL distinguish 1st assistant (suctions, surgeon's right hand) from 2nd assistant (roving) via the `assistant` vs `assistant_2` role values
13. THE SYSTEM SHALL add a `lab_fee_cents` field to `treatment_record_lines` for denture procedures
14. THE SYSTEM SHALL add a `quantity` field to `treatment_record_lines` to capture unit counts (surfaces, canals, teeth, arches, units) — defaults to 1

### Commission Calculation (Engine)

15. THE SYSTEM SHALL trigger commission calculation when an invoice transitions to fully-paid status (sum of payments >= total_cents)
16. THE SYSTEM SHALL NOT accrue partial commissions — commission is all-or-nothing on full payment
17. THE SYSTEM SHALL only compute commissions going forward from the feature deployment date — no retroactive calculation
18. THE SYSTEM SHALL resolve treatment records linked to the paid invoice, then for each line, match commission rules by clinical role and procedure
19. THE SYSTEM SHALL apply the dentist split: when multiple dentists (primary + assisting) are on a record, divide the dentist commission equally among them (floor division)
20. THE SYSTEM SHALL NOT split assistant or receptionist commissions — each earns their full rate regardless of dentist count
21. THE SYSTEM SHALL evaluate record-level thresholds (e.g., assistant restoration > ₱4,000) by summing all qualifying lines in the record
22. THE SYSTEM SHALL compute denture commissions using the formula `(lab_fee_cents + 100_000) × 0.30` — if lab_fee_cents is NULL, use 0 and log a warning
23. THE SYSTEM SHALL snapshot the commission rule details (rate, formula, unit type) at computation time into the ledger entry for auditability
24. THE SYSTEM SHALL be idempotent — if commissions already exist for an invoice, skip re-computation (no duplicate entries)
25. THE SYSTEM SHALL create zero commission entries for procedures with no matching rule (no ledger entry created)

### Commission Ledger

26. THE SYSTEM SHALL store each earned commission as a ledger entry with: user_id, clinical_role, treatment_record_id, line_id, invoice_id, rule snapshot, computed amount, final amount, status, earned_at
27. THE SYSTEM SHALL enforce a unique constraint on (user_id, treatment_record_line_id, clinical_role) for non-voided entries to prevent duplicates
28. THE SYSTEM SHALL support three statuses: `earned` (auto-computed), `overridden` (admin-adjusted), `voided` (invoice cancelled)
29. THE SYSTEM SHALL void all commission entries for an invoice when that invoice is cancelled
30. THE SYSTEM SHALL NOT allow voided entries to be un-voided — if the situation is corrected, new entries are created

### Admin Override

31. THE SYSTEM SHALL allow admin to override the commission amount for any earned entry, providing a reason
32. THE SYSTEM SHALL preserve the original computed amount when an override is applied
33. THE SYSTEM SHALL record who overrode, when, and why (audit trail)
34. THE SYSTEM SHALL use `final_amount_cents = COALESCE(override_amount_cents, computed_amount_cents)` for all payroll calculations

### Payroll Integration

35. THE SYSTEM SHALL add `commission_cents` and `commission_count` fields to the PayrollEntry model
36. THE SYSTEM SHALL compute `total_pay_cents = base_salary_cents + commission_cents`
37. THE SYSTEM SHALL use different pay periods for dentists vs. general staff:
    - Dentists: 5th–19th and 20th–4th (of next month)
    - General staff (assistant, receptionist): 1st–15th and 16th–end
38. THE SYSTEM SHALL aggregate commissions by `earned_at` date falling within the pay period
39. THE SYSTEM SHALL add a "Total Commissions" KPI card to the payroll summary
40. THE SYSTEM SHALL display a commission column in the payroll table between "Base Salary" and "Total Pay"

### Staff Self-View

41. THE SYSTEM SHALL allow any authenticated staff to query their own commission breakdown for a date range
42. THE SYSTEM SHALL show: procedure name, patient name (if authorized), computed amount, final amount, status, earned date
43. THE SYSTEM SHALL NOT allow staff to see other staff members' commissions (admin-only)

### Audit & Compliance

44. THE SYSTEM SHALL audit-log all commission events: earned, overridden, voided
45. THE SYSTEM SHALL audit-log all commission rule changes: created, updated, deactivated
46. THE SYSTEM SHALL store a `rule_snapshot` JSONB on each ledger entry capturing the exact rule applied
47. THE SYSTEM SHALL store `computation_details` JSONB with: line amount, unit count, raw commission, split count, final per-person amount

## Non-Functional Requirements

48. Commission computation runs within the payment transaction — must complete in <500ms for typical records (1–10 lines, 1–4 staff)
49. Commission rules are a small dataset (<200 rows) — loaded into memory once per computation
50. The commission ledger must support efficient queries by (user_id + earned_at range) for payroll aggregation

## Edge Cases

| Scenario | Expected Behavior |
|----------|-------------------|
| No commission rule exists for a procedure/role | No ledger entry created (₱0) |
| Treatment record has no linked invoice | No commission possible (nothing to trigger) |
| Invoice cancelled after commission earned | All entries voided with reason |
| Staff member deactivated after earning | Commission still appears in the earned period's payroll |
| Treatment record edited after commission earned | Commission is NOT recalculated — snapshot is final |
| Same invoice paid twice (idempotency) | Second computation skipped — existing entries detected |
| Lab fee NULL on denture line | Compute with lab_fee = 0, log warning |
| Zero dentists on record but rule matches 'primary' | No commission (no one to pay) |
| Admin overrides then invoice is cancelled | Override entry is voided (same as earned) |
| Multiple treatment records on one invoice | Each record processed independently |
| Dentist split with odd amount (e.g., ₱451 ÷ 2) | Floor division: each gets ₱225, ₱1 remainder discarded |

### Commission Rules Admin UI

51. THE SYSTEM SHALL provide a dedicated admin interface for managing commission rules within the Settings view (admin-only tab)
52. THE SYSTEM SHALL display all commission rules grouped by treatment category with collapsible sections, sub-grouped by procedure so that rules for the same procedure across different roles are visually adjacent
53. THE SYSTEM SHALL allow filtering commission rules by active/inactive status and by clinical role, defaulting to Active rules only
54. THE SYSTEM SHALL allow admin to create a new commission rule via a modal form with validation
55. THE SYSTEM SHALL allow admin to edit an existing commission rule via a modal form
56. THE SYSTEM SHALL allow admin to deactivate a commission rule with a confirmation prompt
57. THE SYSTEM SHALL validate commission rule inputs: required fields (clinical_role, rate_type, rate_value), percent values must be valid basis points (0–10000), fixed amounts must be non-negative, per_unit_type must be a valid option
58. THE SYSTEM SHALL display appropriate loading, empty, and error states in the commission rules admin view
59. THE SYSTEM SHALL NOT require GraphQL Playground or developer-only access for commission rule management — all CRUD operations must be accessible through the admin UI

### Commission Rules Safeguards (Error Prevention)

60. THE SYSTEM SHALL use treatment selection from the treatment catalogue as the primary method for creating commission rules — admins select a treatment by name, and the system stores the `treatment_id` and auto-populates the category from the treatment's category field
61. THE SYSTEM SHALL retain `procedure_match` (LIKE pattern) as an advanced fallback for rules that need to match multiple treatments (e.g., `%Braces%Adjust%`), clearly labeled as "Advanced: Pattern Match" in the UI
62. THE SYSTEM SHALL use a controlled dropdown for the `category` field, populated from the distinct categories in the treatment catalogue, rather than free-text input
63. THE SYSTEM SHALL validate for duplicate/conflicting rules on save: if an active rule already exists for the same `treatment_id + clinical_role` combination, block creation and show the conflicting rule
64. THE SYSTEM SHALL warn (but not block) when a `procedure_match` pattern overlaps with an existing active rule for the same clinical role — show which existing rules have overlapping matches
65. THE SYSTEM SHALL display a preview panel in the create/edit modal showing: (a) which treatment(s) the rule matches, (b) the calculation formula in plain language, (c) a sample commission amount based on the treatment's base price
66. THE SYSTEM SHALL hide rate type and rate value fields when the denture formula is selected, and instead display the formula as read-only text: "(Lab Fee + ₱1,000) × 30%"
67. THE SYSTEM SHALL require `threshold_scope` to be explicitly selected (Line or Record) whenever a threshold amount is set — no hidden default
68. THE SYSTEM SHALL populate the `category` field on commission rules from the linked treatment's category when a `treatment_id` is set, ensuring rules always have an explicit category for grouping
69. THE SYSTEM SHALL provide Expand All / Collapse All controls for the grouped rules table

## MVP Limitations

- No effective date ranges on commission rules (single active set)
- No payroll finalization/lock mechanism (payroll is always computed on-the-fly)
- No retroactive commission calculation for past records
- No commission on refunded invoices (refund handling out of scope)
- No automated commission rule suggestions based on treatment catalogue
- No commission reports beyond the payroll integration, self-view breakdown, and coverage report
- No batch override (one entry at a time)

## Treatment Catalogue Alignment

70. THE SYSTEM SHALL maintain a treatment catalogue granular enough to support direct `treatment_id` linking for all commission rules — each distinct procedure variant that has a unique commission rate must exist as a separate treatment entry
71. THE SYSTEM SHALL seed the treatment catalogue with specific variants for: restorations (anterior/posterior), orthodontic packages (Metal Braces Package 1/2/3, Ceramic, Sapphire, Damon, Self-Ligating), crown types (PFM, Ceramage, Ti-Lite, E-max, Zirconia), retainer types (Hawley, Invisible, Lingual), and all other procedures referenced by commission rules
72. THE SYSTEM SHALL link seeded commission rules to their corresponding `treatment_id` so that exact treatment matching is the primary mode, not pattern matching
73. THE SYSTEM SHALL use `procedure_match` only as an advanced fallback for rules that genuinely need to match multiple treatments (e.g., wildcard patterns across variants)

## Data Integrity Constraints

74. THE SYSTEM SHALL enforce a CHECK constraint on `treatment_record_staff.role` allowing only: `primary`, `assisting`, `assistant`, `assistant_2`, `receptionist`
75. THE SYSTEM SHALL warn (soft validation) in the frontend when assigning a user to a clinical role that does not match their system role (e.g., a `staff` user assigned as `primary` dentist) — admin override remains possible
76. THE SYSTEM SHALL NOT hard-block clinical role assignment mismatches — the warning is informational only

## Commission Rules Coverage Report

77. THE SYSTEM SHALL provide a coverage report view (admin-only) showing: (a) treatments with commission rules, (b) treatments without commission rules, (c) commission rules that are still pattern-only (no treatment_id), (d) duplicate or conflicting rules
78. THE SYSTEM SHALL display the coverage report within the Commission Rules admin tab as a secondary view or summary panel

## Future Enhancements (Post-MVP)

- Effective date ranges on commission rules (rate history)
- Payroll finalization: snapshot and lock a period's totals
- Commission reports: monthly summaries, year-to-date, export to CSV
- Batch override for multiple entries
- Commission projections (estimated commission on pending invoices)
- Weighted dentist split (primary gets more than assisting)
- Commission on referrals tracked via referral source field
