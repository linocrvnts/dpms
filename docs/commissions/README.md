# Commissions Feature — Summary & Impact Assessment

## Overview

The stakeholder has requested a **staff commissions system** as the final feature for the MVP internal release. Commissions are earned by Dentists, Assistants, and Receptionists based on procedures performed, with rates varying by procedure type, staff role, and calculation method (percentage or fixed amount).

---

## Commission Rate Summary

### Dentist Commissions

#### General Services

| Procedure | Commission |
|-----------|-----------|
| Oral Prophylaxis | 30% |
| Tooth Restoration — Posterior (₱800) | ₱150/surface |
| Tooth Restoration — Anterior (₱1,000) | ₱200/surface |
| Onlay/Inlay | ₱1,000 |
| Fluoride Application | ₱200 |
| Tooth Extraction | 30% |
| Odontectomy | 30% |
| Direct Veneers | 30% |
| Consultation & Dental Cert | 30% |
| X-ray & Anesthesia | No commission |

#### Orthodontics

| Procedure | Commission |
|-----------|-----------|
| Metal Braces — Package 1 | ₱800 |
| Metal Braces — Package 2 | ₱1,600 |
| Metal Braces — Package 3 | ₱3,000 |
| Metal Braces — Adjustments | ₱150 |
| Metal Braces — Upper/Lower Only | ₱100 |
| Ceramic Braces — Installation | ₱2,000 |
| Ceramic Braces — Adjustments | ₱300 |
| Sapphire Braces — Installation | ₱3,000 |
| Sapphire Braces — Adjustments | ₱300 |
| Local/Ceramic Self-Ligating — Installation | ₱2,000 |
| Local/Ceramic Self-Ligating — Adjustments | ₱300 |
| Damon Self-Ligating — Installation | ₱3,000 |
| Damon Self-Ligating — Adjustments | ₱300 |
| Rebracket | ₱100 |
| Removals | 30% |

#### RCT & Others

| Procedure | Commission |
|-----------|-----------|
| RCT | ₱1,500/canal |
| Post & Core | ₱500 each |
| Teeth Whitening | ₱1,000 |
| Gingivectomy | ₱200/tooth |
| Lip Reposition | 30% |
| Frenectomy | 30% |
| Hawley | ₱500/arch |
| Invisible | ₱500/arch |
| Lingual | ₱1,000/arch |
| Splint | 30% |
| TMJ Adjustments | ₱300 |
| Other Appliance | 30% |

#### Crowns & Dentures

| Procedure | Commission |
|-----------|-----------|
| Dentures | (Lab Fee + ₱1,000) × 30% |
| PFM | ₱1,200/unit |
| Ceramage/Ti-Lite | ₱1,400/unit |
| E-max | ₱2,500/unit |
| Zirconia | ₱3,000/unit |

#### Referrals

| Procedure | Commission |
|-----------|-----------|
| TMJ | ₱1,000 |
| Implant | ₱3,000 |

---

### Assistant & Receptionist Commissions

#### Orthodontics

| Procedure | Assistant | Receptionist |
|-----------|-----------|--------------|
| Metal Braces — Package 1 | ₱100 | ₱50 |
| Metal Braces — Package 2 | ₱200 | ₱100 |
| Metal Braces — Package 3 | ₱350 | ₱200 |
| Ceramic Braces | ₱100 | ₱50 |
| Sapphire Braces | ₱200 | ₱100 |
| Local/Ceramic Self-Ligating | ₱200 | ₱100 |
| Damon Self-Ligating | ₱200 | ₱100 |
| Upper/Lower Only — Metal | ₱50 | ₱25 |
| Upper/Lower Only — Ceramic | ₱50 | ₱25 |
| Upper/Lower Only — Sapphire | ₱50 | ₱25 |

#### General Dentistry

| Procedure | Assistant | Receptionist |
|-----------|-----------|--------------|
| FPD/Crown (per prep procedure) | ₱100 | — |
| Odontectomy (per tooth) | ₱100 (2nd assistant: ₱50) | — |
| Restoration (>₱4,000/patient) | ₱100 | — |
| X-ray | ₱50 | — |

---

## Current System State

### What Exists

| Component | Status | Relevance |
|-----------|--------|-----------|
| `treatment_record_dentists` table | ✅ Exists | Tracks which dentist performed each procedure (with role: primary/assisting) |
| `treatment_record_lines` table | ✅ Exists | Has `treatment_id`, `procedure_name`, `amount_charged_cents` per procedure |
| `treatments` catalogue | ✅ Exists | Has `name`, `category`, `base_price_cents` |
| `staff_daily_rates` table | ✅ Exists | Provides pattern for time-ranged rate configuration |
| `PayrollEntry.total_pay_cents` | ✅ Exists | Already separate from `base_salary_cents` — designed for additions |
| `invoice_payments` | ✅ Exists | Tracks partial payments with `payment_method` and `payment_date` |

### What Does NOT Exist

- No commission tables, domain, or any related code
- No commission rate fields on any existing table
- No assistant/receptionist tracking on treatment records (only dentists are tracked)
- No lab fee field for denture commission calculation
- No commission column in the payroll UI

---

## Impact Assessment

### Complexity: Medium-High

| Factor | Challenge |
|--------|-----------|
| Mixed rate types | Some procedures use percentage (30%), others use fixed amounts (₱150–₱3,000) |
| Per-unit multipliers | Some rates are per canal, per tooth, per arch, per surface, per unit |
| Role-based rates | Dentist, Assistant, and Receptionist have different rates for the same procedure |
| Procedure-specific | Rates vary per treatment — not a flat rate per staff member |
| Denture formula | `(Lab Fee + ₱1,000) × 30%` requires a lab fee input that doesn't exist today |
| Threshold rules | Assistant restoration commission only applies when patient total > ₱4,000 |
| No commission items | X-ray & Anesthesia explicitly earn nothing for dentists |
| Multi-dentist records | A treatment record can have multiple dentists — commission attribution unclear |
| Partial payments | Commission accrual timing relative to payment collection is undefined |

### Estimated Effort

| Layer | Work Required | Effort |
|-------|---------------|--------|
| Database migration | New `commission_rules` table, possibly `commission_ledger` | Small |
| Backend domain | New `domains/commissions/` — model, query, mutation | Medium |
| Commission calculation engine | Complex formula logic (percent/fixed/per-unit/threshold) | Medium-High |
| Payroll integration | Extend payroll query + model with commission totals | Medium |
| Frontend: rules management | Admin UI to configure commission rates | Medium |
| Frontend: payroll display | Add commission column to payroll table | Small |
| Frontend: commission report | Per-staff, per-procedure breakdown view | Medium |
| **Total estimate** | | **3–5 days** |

---

## Stakeholder Decisions

### Business Logic

| # | Question | Decision |
|---|----------|----------|
| 1 | When does commission accrue? | **On invoice payment** — only when the invoice is fully paid |
| 2 | Multi-dentist records — split or full? | **Split** between dentists on the record |
| 3 | Dentures lab fee source? | Lab fee comes from the **invoice of the lab** given once the lab completes the dentures. Needs a `lab_fee_cents` field on the treatment record line or a linked lab invoice. |
| 4 | Retroactive calculation? | **Going forward only** — no backfill of past records |
| 5 | Partial payments — proportional commission? | **No** — commission is only earned once the procedure is fully paid |

### Staff Tracking

| # | Question | Decision |
|---|----------|----------|
| 6 | How to track assistant/receptionist? | **Extend `treatment_record_dentists`** to include all staff roles (effectively rename to `treatment_record_staff`) |
| 7 | How to distinguish 2nd assistant? | **Role designation**: 1st assistant = "assistant" (suctions, surgeon's right hand), 2nd assistant = "assistant_2" (roving assistant) |

### Rate Management

| # | Question | Decision |
|---|----------|----------|
| 8 | Rate changes on in-progress treatments? | **Old rate applies** — the rate at the time the treatment was recorded |
| 9 | Admin override capability? | **Yes** — admin can manually adjust commission for a specific record |
| 10 | Effective date ranges on rules? | **Single active set** for MVP — no date ranges needed |

### Reporting

| # | Question | Decision |
|---|----------|----------|
| 11 | Commission visibility? | **Staff can see their own commissions** (not admin-only) |
| 12 | Pay period alignment? | **Dentists**: 5th–19th and 20th–4th (next month). **General staff**: 1st–15th and 16th–end |
| 13 | Where do commissions appear? | **Integrated into the Payroll tab** as a column |

---

## Refined Architecture

### Key Design Constraints (from decisions)

1. **Commission triggers on full payment only** — no partial accrual
2. **Split between dentists** — if 2 dentists on a record, commission is divided
3. **Staff tracking extended** — `treatment_record_dentists` becomes `treatment_record_staff` (includes assistants, receptionists)
4. **Rate snapshot at record time** — old rate applies to in-progress treatments
5. **Admin override** — manual adjustment capability per record
6. **Different pay periods** — Dentists (5th–19th, 20th–4th) vs. Staff (1st–15th, 16th–end)

### Data Model

```
┌─────────────────────────────────────────────────────────┐
│ commission_rules (config — single active set)           │
│ ─────────────────────────────────────────────────────── │
│ id, treatment_id?, category?, procedure_match?,         │
│ staff_role (dentist|assistant|assistant_2|receptionist),│
│ rate_type (percent|fixed),                              │
│ rate_value_cents (fixed amt or basis points for %),     │
│ per_unit_type (procedure|canal|tooth|arch|surface|unit),│
│ threshold_cents? (e.g. assistant restoration > ₱4,000), │
│ is_active                                               │
└─────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────┐
│ treatment_record_staff (renamed from _dentists)         │
│ ─────────────────────────────────────────────────────── │
│ record_id, user_id, staff_name,                         │
│ role (primary|assisting|assistant|assistant_2|           │
│       receptionist)                                     │
└─────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────┐
│ commission_ledger (computed/snapshotted entries)         │
│ ─────────────────────────────────────────────────────── │
│ id, user_id, treatment_record_id, treatment_record_line_id, │
│ invoice_id, rule_id?,                                   │
│ computed_amount_cents, override_amount_cents?,           │
│ final_amount_cents,                                     │
│ status (pending|earned|overridden|voided),              │
│ earned_at (when invoice fully paid),                    │
│ notes?, created_at                                      │
└─────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────┐
│ treatment_record_lines (existing — add field)           │
│ + lab_fee_cents (for denture commission calculation)    │
└─────────────────────────────────────────────────────────┘
```

### Commission Calculation Flow

```
Invoice fully paid (all payments sum to total_cents)
  │
  ▼
Find linked treatment_record via invoice_id
  │
  ▼
For each treatment_record_line:
  │
  ├─ Match line's treatment/category to commission_rules
  ├─ Identify staff on the record (from treatment_record_staff)
  ├─ Apply rate (percent of amount_charged or fixed per unit)
  ├─ Split between dentists if multiple (÷ dentist count)
  ├─ Check threshold rules (e.g. assistant restoration > ₱4,000)
  │
  ▼
Insert into commission_ledger with status = 'earned'
```

### Payroll Integration

```
Payroll query (period-based):
  │
  ├─ Dentist periods: 5th–19th, 20th–4th (next month)
  ├─ Staff periods: 1st–15th, 16th–end
  │
  ▼
PayrollEntry (extended):
  + commission_cents (SUM from commission_ledger WHERE earned_at IN period)
  + total_pay_cents = base_salary_cents + commission_cents
```

### Frontend Changes

- Payroll table: add "Commission" column between "Base Salary" and "Total Pay"
- KPI cards: add "Total Commissions" card
- Staff self-service: staff can view their own commission breakdown
- Admin: override modal for manual commission adjustments

---

## Implementation Plan

| Phase | Scope | Dependencies |
|-------|-------|--------------|
| 1. Migration | Rename `treatment_record_dentists` → `treatment_record_staff`, add roles; add `lab_fee_cents` to lines; create `commission_rules` + `commission_ledger` tables | None |
| 2. Backend: Commission Rules | CRUD for `commission_rules` (admin-only mutations, seeded with provided rates) | Phase 1 |
| 3. Backend: Staff Tracking | Update treatment record mutations to accept assistant/receptionist roles | Phase 1 |
| 4. Backend: Commission Engine | Trigger on invoice full payment → compute and insert ledger entries | Phases 1–3 |
| 5. Backend: Payroll Extension | Extend payroll query with commission sums, handle dual pay periods | Phase 4 |
| 6. Frontend: Payroll UI | Add commission column, KPI card, staff self-view | Phase 5 |
| 7. Frontend: Admin Overrides | Override modal for manual adjustments | Phase 4 |
| 8. Frontend: Commission Rules UI | Settings page for managing rates | Phase 2 |

---

## Next Steps

1. Review this document for any corrections
2. Begin implementation starting with Phase 1 (migration + schema changes)
