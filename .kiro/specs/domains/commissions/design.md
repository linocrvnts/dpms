# Design — Commissions

## Overview

A commission engine that triggers on invoice full payment, matches treatment record lines against configurable rules, computes per-staff commissions (with dentist splitting, thresholds, and special formulas), and writes immutable ledger entries. Commissions are surfaced in the payroll view with admin override support.

## Scope

**In scope:**
- Commission rules CRUD (admin)
- Staff tracking extension on treatment records (assistant, assistant_2, receptionist roles)
- Commission calculation engine (triggered on invoice full payment)
- Commission ledger (earned, overridden, voided entries)
- Payroll integration (commission column, dual pay periods)
- Staff self-view of own commissions
- Admin override with audit trail
- Lab fee field for denture commission calculation
- Quantity field for per-unit commission calculation

**Out of scope:**
- Payroll finalization/lock (post-MVP)
- Commission reports beyond payroll integration
- Retroactive calculation for historical records
- Refund handling
- Effective date ranges on rules

## Architecture

### Backend

- New domain: `domains/commissions/` — model, query, mutation, engine
- Modified domain: `domains/billing/` — trigger commission engine in `addInvoicePayment`, void commissions in `cancelInvoice`
- Modified domain: `domains/treatment_records/` — rename table, extend roles, add fields

### Frontend

- Modified view: `views/PayrollView.vue` — add commission column, dual period selector
- Modified view: `views/SettingsView.vue` — add "Commission Rules" admin-only tab
- New component: `components/commissions/CommissionBreakdownModal.vue` — detail view
- New component: `components/commissions/CommissionOverrideModal.vue` — admin override
- New component: `components/settings/CommissionRulesTab.vue` — admin CRUD for commission rules
- New component: `components/settings/CommissionRuleModal.vue` — create/edit rule form
- Modified store: `stores/payroll.js` — extended query fields
- New store: `stores/commissions.js` — rules CRUD, breakdown queries, override mutation

### Data Flow

```
Invoice Payment Added
  → addInvoicePayment mutation
  → Check: sum(payments) >= total_cents?
  → YES: update invoice status to 'paid'
  → Call compute_commissions(invoice_id)
    → Load treatment records for invoice
    → Load lines + staff for each record
    → Load all active commission rules
    → For each (line × role): match rule, compute amount, apply split
    → Insert commission_ledger entries (ON CONFLICT DO NOTHING)
  → Transaction commits (payment + status + commissions atomically)
```

## Data Model

### New Table: `commission_rules`

| Column | Type | Nullable | Description |
|--------|------|----------|-------------|
| id | UUID PK | No | |
| treatment_id | UUID FK→treatments | Yes | Exact treatment match (highest priority) |
| category | TEXT | Yes | Category match (lowest priority) |
| procedure_match | TEXT | Yes | ILIKE pattern match (medium priority) |
| clinical_role | TEXT | No | primary, assisting, assistant, assistant_2, receptionist |
| rate_type | TEXT | No | 'percent' or 'fixed' |
| rate_value | BIGINT | No | Cents (fixed) or basis points (percent: 3000 = 30%) |
| per_unit_type | TEXT | No | procedure, surface, canal, tooth, arch, unit |
| threshold_cents | BIGINT | Yes | Minimum qualifying amount |
| threshold_scope | TEXT | Yes | 'line' or 'record' |
| formula | TEXT | Yes | 'standard' (default) or 'denture' |
| is_active | BOOLEAN | No | Soft toggle |
| notes | TEXT | Yes | Admin notes |
| created_at | TIMESTAMPTZ | No | |
| updated_at | TIMESTAMPTZ | No | |

**Indexes:** treatment_id (where not null), category (where not null), is_active, clinical_role

### New Table: `commission_ledger`

| Column | Type | Nullable | Description |
|--------|------|----------|-------------|
| id | UUID PK | No | |
| user_id | UUID FK→users | No | Staff member earning commission |
| clinical_role | TEXT | No | Role on this specific record |
| treatment_record_id | UUID FK→treatment_records | No | Source record |
| treatment_record_line_id | UUID FK→treatment_record_lines | Yes | Specific line (NULL for record-level) |
| invoice_id | UUID FK→invoices | No | Triggering invoice |
| rule_id | UUID FK→commission_rules | Yes | Rule used (NULL if manual) |
| rule_snapshot | JSONB | No | Full rule at computation time |
| computed_amount_cents | BIGINT | No | System-calculated |
| override_amount_cents | BIGINT | Yes | Admin override |
| final_amount_cents | BIGINT | No | = COALESCE(override, computed) |
| computation_details | JSONB | Yes | Calculation breakdown |
| status | TEXT | No | earned, overridden, voided |
| earned_at | TIMESTAMPTZ | No | When invoice became fully paid |
| voided_at | TIMESTAMPTZ | Yes | When voided |
| voided_reason | TEXT | Yes | Why voided |
| overridden_by | UUID FK→users | Yes | Admin who overrode |
| overridden_at | TIMESTAMPTZ | Yes | When overridden |
| override_reason | TEXT | Yes | Why overridden |
| created_at | TIMESTAMPTZ | No | |
| updated_at | TIMESTAMPTZ | No | |

**Unique constraint:** `(user_id, treatment_record_line_id, clinical_role) WHERE status != 'voided'`

**Indexes:** user_id, treatment_record_id, invoice_id, earned_at, status, (user_id + earned_at for payroll)

### Altered Table: `treatment_record_dentists` → `treatment_record_staff`

| Change | Details |
|--------|---------|
| Rename table | `treatment_record_dentists` → `treatment_record_staff` |
| Rename column | `dentist_name` → `staff_name` |
| Extend role values | Add: `assistant`, `assistant_2`, `receptionist` |
| Rename indexes | `idx_tr_dentists_*` → `idx_tr_staff_*` |

### Altered Table: `treatment_record_lines`

| Change | Details |
|--------|---------|
| Add column | `lab_fee_cents BIGINT` — nullable, for denture procedures |
| Add column | `quantity INT NOT NULL DEFAULT 1` — unit count for commission |

### Extended Model: `PayrollEntry`

| New Field | Type | Description |
|-----------|------|-------------|
| commission_cents | i64 | Sum of final_amount_cents for the period |
| commission_count | i32 | Number of commission entries |

`total_pay_cents` updated: `base_salary_cents + commission_cents`

### Extended Model: `PayrollSummary`

| New Field | Type | Description |
|-----------|------|-------------|
| total_commission_cents | i64 | Sum across all entries |

`total_payroll_cents` updated: `total_base_salary_cents + total_commission_cents`

## API Design

### Commission Rules (Admin)

| Operation | Auth | Notes |
|-----------|------|-------|
| `commissionRules` | admin | List all rules (active + inactive) |
| `createCommissionRule(input)` | admin | Create new rule |
| `updateCommissionRule(id, input)` | admin | Update rule fields |
| `deactivateCommissionRule(id)` | admin | Set is_active = false |

### Commission Queries

| Operation | Auth | Notes |
|-----------|------|-------|
| `commissionBreakdown(userId, dateFrom, dateTo)` | admin | Full breakdown for any user |
| `myCommissions(dateFrom, dateTo)` | auth | Self-service — own commissions only |

### Commission Mutations

| Operation | Auth | Notes |
|-----------|------|-------|
| `overrideCommission(input)` | admin | Set override amount + reason |

### Extended Payroll Query

| Operation | Change |
|-----------|--------|
| `payrollSummary(dateFrom, dateTo)` | Returns commission_cents, commission_count per entry |

## Commission Calculation Algorithm

### Rule Matching Priority

1. **Exact treatment_id** — rule.treatment_id = line.treatment_id
2. **Procedure pattern** — rule.procedure_match ILIKE line.procedure_name
3. **Category** — rule.category = treatment.category

First match wins. If no match at any level → no commission.

### Formulas

| Formula | Calculation |
|---------|-------------|
| Standard Fixed | `rate_value × quantity` |
| Standard Percent | `(amount_charged_cents × rate_value) / 10_000` |
| Denture | `(lab_fee_cents + 100_000) × 3000 / 10_000` |

### Dentist Split

```
per_dentist = floor(raw_commission / dentist_count)
```

Only applies to clinical_role IN ('primary', 'assisting'). Assistants and receptionists are unaffected.

### Threshold Evaluation

For `threshold_scope = 'record'`:
- Sum `amount_charged_cents` of all lines matching the rule's criteria within the same treatment record
- If sum > threshold_cents → commission earned (once per record, line_id = NULL)

### Idempotency

- Check `SELECT COUNT(*) FROM commission_ledger WHERE invoice_id = $1 AND status != 'voided'`
- If > 0, skip computation entirely
- Additionally, `ON CONFLICT DO NOTHING` on the unique index as a safety net

## Pay Period Logic

### Dentists (clinical_role: primary, assisting)

| Half | Period |
|------|--------|
| 1st | 5th – 19th of current month |
| 2nd | 20th of current month – 4th of next month |

### General Staff (clinical_role: assistant, assistant_2, receptionist)

| Half | Period |
|------|--------|
| 1st | 1st – 15th of current month |
| 2nd | 16th – last day of current month |

Commission entries are assigned to the period containing their `earned_at` date.

## Voiding Flow

```
cancelInvoice(invoice_id)
  → UPDATE commission_ledger
    SET status = 'voided', voided_at = NOW(), voided_reason = 'Invoice cancelled'
    WHERE invoice_id = $1 AND status IN ('earned', 'overridden')
```

## Permissions / Authorization

| Operation | Required Role |
|-----------|---------------|
| Commission rules CRUD | admin |
| Override commission | admin |
| View all commissions (breakdown) | admin |
| View own commissions (myCommissions) | any authenticated |
| Payroll with commissions | admin (existing payroll auth) |

## Error Handling

| Error | Trigger |
|-------|---------|
| NotFound | Rule/ledger entry UUID not found |
| Forbidden | Non-admin attempting rule change or override |
| BadRequest | Override on voided entry, invalid rate_type, missing required fields |
| Conflict | Duplicate commission (handled silently via ON CONFLICT DO NOTHING) |

## Testing Strategy

### Unit Tests

- Rule matching: verify priority (treatment_id > procedure_match > category)
- Formula computation: fixed, percent, denture — with various unit counts
- Dentist split: 1 dentist, 2 dentists, 3 dentists, odd amounts
- Threshold evaluation: below threshold (no commission), at threshold (no commission), above threshold (commission)
- Idempotency: second computation produces no new entries

### Integration Tests

- Full flow: create treatment record → generate invoice → add payments → verify ledger entries
- Void flow: earn commission → cancel invoice → verify entries voided
- Override flow: earn commission → admin override → verify final_amount updated
- Payroll aggregation: verify commission_cents sums correctly for a period

### Correctness Properties

- **P1: Full payment only** — commission_ledger entries exist only for invoices where sum(payments) >= total_cents
- **P2: No duplicates** — for any (user_id, line_id, clinical_role), at most one non-voided entry exists
- **P3: Split integrity** — sum of all dentist commissions for a line ≤ raw commission (floor division may lose remainder)
- **P4: Snapshot immutability** — changing a commission rule does not alter existing ledger entries
- **P5: Void completeness** — after cancelInvoice, zero non-voided entries exist for that invoice
- **P6: Override preservation** — after override, computed_amount_cents is unchanged; final_amount_cents = override_amount_cents
- **P7: Payroll accuracy** — PayrollEntry.commission_cents = SUM(final_amount_cents) for entries with earned_at in period and status IN (earned, overridden)

## Risks / Tradeoffs

| Risk | Mitigation |
|------|-----------|
| Commission computation adds latency to payment mutation | Rules are small (<200 rows), loaded once; typical computation is O(10 lines × 5 roles × 200 rules) — negligible |
| Rule matching ambiguity (multiple rules match same priority) | Use first by created_at ASC, log warning; admin should avoid overlapping rules |
| Dentist split loses centavos (floor division) | Acceptable — max loss is (dentist_count - 1) centavos per line |
| No payroll lock — commissions can be voided after payroll is "viewed" | MVP limitation; post-MVP adds finalization |
| Table rename (treatment_record_dentists → treatment_record_staff) | Requires updating all backend references; migration handles rename atomically |
| Lab fee may be unknown at record creation time | Allow NULL; commission computed with 0 + warning; admin can override later |

## Affected Components

### Backend Files (New)

- `src/domains/commissions/mod.rs`
- `src/domains/commissions/model.rs`
- `src/domains/commissions/query.rs`
- `src/domains/commissions/mutation.rs`
- `src/domains/commissions/engine.rs` — core calculation logic

### Backend Files (Modified)

- `src/domains/billing/mutation.rs` — trigger engine on full payment, void on cancel
- `src/domains/treatment_records/model.rs` — rename types, add fields
- `src/domains/treatment_records/mutation.rs` — accept new roles
- `src/domains/treatment_records/query.rs` — return new fields
- `src/domains/payroll/model.rs` — extend PayrollEntry/PayrollSummary
- `src/domains/payroll/query.rs` — join commission_ledger in payroll query
- `src/domains/mod.rs` — register commissions domain

### Frontend Files (New)

- `src/stores/commissions.js`
- `src/components/commissions/CommissionBreakdownModal.vue`
- `src/components/commissions/CommissionOverrideModal.vue`
- `src/components/settings/CommissionRulesTab.vue`
- `src/components/settings/CommissionRuleModal.vue`

### Frontend Files (Modified)

- `src/views/PayrollView.vue` — commission column, dual period selector, KPI card
- `src/views/SettingsView.vue` — add "Commission Rules" admin-only tab
- `src/stores/payroll.js` — extended query fields
- `src/stores/commissions.js` — add rules list, create, update, deactivate actions
- `src/components/patients/TreatmentRecordModal.vue` — staff role selection (assistant, receptionist)

### Migration

- New migration file (after `20260419000001_initial_schema.sql`)
