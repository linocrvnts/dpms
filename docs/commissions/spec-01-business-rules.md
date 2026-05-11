# Spec 01: Commission Business Rules

## Purpose

Define the complete set of business rules governing how commissions are earned, calculated, and attributed to staff in the Cervantiq system.

---

## 1. Commissionable Roles

| Role | Description | Earns Commission On |
|------|-------------|---------------------|
| `dentist` | Primary or assisting dentist performing the procedure | Most procedures (see rate tables) |
| `assistant` | 1st dental assistant — suctions, surgeon's right hand | Select orthodontic installations + general dentistry procedures |
| `assistant_2` | 2nd dental assistant — roving assistant | Odontectomy only (reduced rate) |
| `receptionist` | Front desk staff | Select orthodontic installations only |

### Role Distinction

- **`staff_role`** = the person's system role (from `users.role`: owner, admin, dentist, staff)
- **`clinical_role`** = the role they played on a specific treatment record (primary, assisting, assistant, assistant_2, receptionist)

Commission rules are matched by **clinical_role**, not system role. A user with `staff_role = staff` may have `clinical_role = assistant` on one record and `clinical_role = receptionist` on another.

---

## 2. Rate Types

| Type | Description | Example |
|------|-------------|---------|
| `percent` | Percentage of the procedure's `amount_charged_cents` | Oral Prophylaxis: 30% |
| `fixed` | Fixed peso amount per unit | RCT: ₱1,500/canal |

---

## 3. Unit Types (Per-Unit Multiplier)

| Unit Type | Description | Example |
|-----------|-------------|---------|
| `procedure` | One commission per procedure line (default) | Onlay/Inlay: ₱1,000 per procedure |
| `surface` | Per surface treated | Restoration Posterior: ₱150/surface |
| `canal` | Per root canal treated | RCT: ₱1,500/canal |
| `tooth` | Per tooth treated | Gingivectomy: ₱200/tooth |
| `arch` | Per dental arch | Hawley: ₱500/arch |
| `unit` | Per prosthetic unit (crown/bridge) | PFM: ₱1,200/unit |

### Unit Count Source

The unit count comes from the treatment record line:
- **`surface`**, **`tooth`**: derived from `tooth_numbers` JSON array length (or explicit quantity field)
- **`canal`**, **`arch`**, **`unit`**: derived from `quantity` (to be added to treatment_record_lines if not already captured by the line's implicit count)
- **`procedure`**: always 1 per line

> **Design note**: For MVP, the unit count will be captured as a `quantity` field on the treatment record line. The person creating the record enters the number of surfaces/canals/teeth/arches/units.

---

## 4. Commission Formulas

### Standard Fixed

```
commission = rate_value × unit_count
```

Example: RCT, 2 canals → ₱1,500 × 2 = ₱3,000

### Standard Percent

```
commission = amount_charged_cents × (rate_percent / 100)
```

Example: Oral Prophylaxis charged ₱1,500 → ₱1,500 × 0.30 = ₱450

### Denture Formula (Special Case)

```
commission = (lab_fee_cents + 100_000) × 0.30
```

Where:
- `lab_fee_cents` = cost from the dental lab invoice (stored on the treatment record line)
- `100_000` = ₱1,000 in cents (fixed markup)
- `0.30` = 30%

Example: Lab fee ₱5,000 → (₱5,000 + ₱1,000) × 30% = ₱1,800

---

## 5. No-Commission Procedures

The following procedures earn **zero commission** for dentists:

- X-ray
- Anesthesia

These are explicitly excluded. If a commission rule does not exist for a procedure/role combination, the commission is ₱0.

---

## 6. Threshold Rules

| Rule | Condition | Commission |
|------|-----------|-----------|
| Assistant — Restoration | Only if patient's total restoration charges in the same treatment record exceed ₱4,000 | ₱100 flat (once per record, not per line) |

### Threshold Evaluation

- Sum all restoration lines (`treatment_id` matching restoration category) within the same `treatment_record`
- If sum > threshold → assistant earns the commission
- The commission is earned **once per record**, not per line

---

## 7. Dentist Split Logic

When multiple dentists are assigned to a treatment record:

```
dentist_commission = total_line_commission ÷ dentist_count
```

Rules:
- Only users with `clinical_role IN ('primary', 'assisting')` are counted as dentists for splitting
- The split is **equal** — no weighting by primary vs. assisting
- Fractional centavos are rounded down; remainder is discarded (floor division)
- Assistants and receptionists are **not** affected by the dentist split — they earn their full rate regardless of dentist count

Example: 2 dentists on a record, Oral Prophylaxis ₱1,500 × 30% = ₱450 → each dentist gets ₱225.

---

## 8. Full-Payment Earning Rule

Commission is earned **only when the linked invoice is fully paid**:

```
invoice.status = 'paid' AND paid_cents >= total_cents
```

Rules:
- Partial payments do **not** trigger partial commission
- Commission is computed and ledgered at the moment the final payment brings the invoice to fully-paid status
- If an invoice is later cancelled or refunded after commission is earned, the commission entry must be **voided** (not deleted)
- The `earned_at` timestamp is the moment the invoice transitions to fully paid

---

## 9. Commission Earning Lifecycle

```
Treatment Record Created (with staff assigned)
  │
  ▼
Invoice Created (linked to treatment record)
  │
  ▼
Payments received (partial — no commission yet)
  │
  ▼
Final payment received → Invoice status = 'paid'
  │
  ▼
Commission engine triggered:
  ├─ Match each line to commission rules
  ├─ Identify staff from treatment_record_staff
  ├─ Apply formulas (percent/fixed × units)
  ├─ Apply dentist split
  ├─ Check thresholds
  ├─ Insert commission_ledger entries (status = 'earned')
  │
  ▼
Commissions visible in payroll for the period containing earned_at
```

---

## 10. Edge Cases

| Scenario | Behavior |
|----------|----------|
| No commission rule exists for a procedure/role | Commission = ₱0, no ledger entry created |
| Treatment record has no linked invoice | No commission (nothing to trigger on) |
| Invoice cancelled after commission earned | Commission entries voided |
| Invoice refunded (partial) | No change — commission was earned on full payment; refund handling is out of MVP scope |
| Staff member deactivated after earning | Commission still appears in payroll for the earned period |
| Treatment record edited after commission earned | Commission is **not** recalculated — the snapshot at earn-time is final |
| Admin override applied | `override_amount_cents` replaces `computed_amount_cents` as `final_amount_cents` |
| Same invoice paid twice (idempotency) | Commission engine checks for existing ledger entries before creating — no duplicates |

---

## 11. Rate Table Reference

See [README.md](./README.md) for the complete rate tables as provided by the stakeholder.
