# Spec 02: Commission Data Model

## Purpose

Define the database schema changes required to support the commissions feature, including new tables, altered tables, constraints, and indexes.

---

## 1. New Table: `commission_rules`

Stores the active commission rate configuration. Single active set (no date ranges for MVP).

```sql
CREATE TABLE commission_rules (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Matching criteria (at least one must be set)
    treatment_id     UUID        REFERENCES treatments (id) ON DELETE SET NULL,
    category         TEXT,                    -- matches treatments.category
    procedure_match  TEXT,                    -- regex or ILIKE pattern for procedure_name

    -- Who earns this commission
    clinical_role    TEXT        NOT NULL,    -- 'primary' | 'assisting' | 'assistant' | 'assistant_2' | 'receptionist'

    -- Rate definition
    rate_type        TEXT        NOT NULL CHECK (rate_type IN ('percent', 'fixed')),
    rate_value       BIGINT      NOT NULL,    -- cents for fixed; basis points (3000 = 30%) for percent
    per_unit_type    TEXT        NOT NULL DEFAULT 'procedure'
                                CHECK (per_unit_type IN ('procedure', 'surface', 'canal', 'tooth', 'arch', 'unit')),

    -- Optional threshold (e.g., assistant restoration > ₱4,000)
    threshold_cents  BIGINT,                  -- minimum amount_charged sum to qualify
    threshold_scope  TEXT CHECK (threshold_scope IN ('line', 'record')),  -- evaluate per line or per record

    -- Special formula flag
    formula          TEXT CHECK (formula IN ('standard', 'denture')),  -- 'denture' = (lab_fee + 1000) × 30%

    -- State
    is_active        BOOLEAN     NOT NULL DEFAULT TRUE,
    notes            TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_commission_rules_treatment ON commission_rules (treatment_id) WHERE treatment_id IS NOT NULL;
CREATE INDEX idx_commission_rules_category  ON commission_rules (category) WHERE category IS NOT NULL;
CREATE INDEX idx_commission_rules_active    ON commission_rules (is_active);
CREATE INDEX idx_commission_rules_role      ON commission_rules (clinical_role);

CREATE TRIGGER trg_commission_rules_updated_at
    BEFORE UPDATE ON commission_rules
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
```

### Matching Priority

When multiple rules could match a treatment record line, use this priority:

1. Exact `treatment_id` match (most specific)
2. `procedure_match` pattern match
3. `category` match (least specific)

If multiple rules match at the same priority level for the same clinical_role, the system should log a warning and use the first match (by `created_at` ASC).

### Rate Value Encoding

- **`rate_type = 'fixed'`**: `rate_value` is in centavos. Example: ₱1,500 = `150000`
- **`rate_type = 'percent'`**: `rate_value` is in basis points. Example: 30% = `3000`

---

## 2. New Table: `commission_ledger`

Stores computed commission entries. One row per (staff member × treatment record line) that earns commission.

```sql
CREATE TABLE commission_ledger (
    id                        UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Who
    user_id                   UUID        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    clinical_role             TEXT        NOT NULL,

    -- What
    treatment_record_id       UUID        NOT NULL REFERENCES treatment_records (id) ON DELETE CASCADE,
    treatment_record_line_id  UUID        REFERENCES treatment_record_lines (id) ON DELETE SET NULL,
    invoice_id                UUID        NOT NULL REFERENCES invoices (id) ON DELETE CASCADE,

    -- Rule snapshot (denormalized for audit trail)
    rule_id                   UUID        REFERENCES commission_rules (id) ON DELETE SET NULL,
    rule_snapshot             JSONB       NOT NULL,  -- full rule details at time of computation

    -- Amounts
    computed_amount_cents     BIGINT      NOT NULL,  -- system-calculated amount
    override_amount_cents     BIGINT,                -- admin override (NULL = no override)
    final_amount_cents        BIGINT      NOT NULL,  -- = COALESCE(override_amount_cents, computed_amount_cents)

    -- Computation details (for transparency)
    computation_details       JSONB,      -- { unit_count, rate_applied, base_amount, split_count, etc. }

    -- Status
    status                    TEXT        NOT NULL DEFAULT 'earned'
                              CHECK (status IN ('earned', 'overridden', 'voided')),
    earned_at                 TIMESTAMPTZ NOT NULL,  -- when invoice became fully paid
    voided_at                 TIMESTAMPTZ,
    voided_reason             TEXT,

    -- Override audit
    overridden_by             UUID        REFERENCES users (id) ON DELETE SET NULL,
    overridden_at             TIMESTAMPTZ,
    override_reason           TEXT,

    created_at                TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Idempotency: prevent duplicate commission for same user + line
CREATE UNIQUE INDEX idx_commission_ledger_unique
    ON commission_ledger (user_id, treatment_record_line_id, clinical_role)
    WHERE status != 'voided';

-- Query patterns
CREATE INDEX idx_commission_ledger_user       ON commission_ledger (user_id);
CREATE INDEX idx_commission_ledger_record     ON commission_ledger (treatment_record_id);
CREATE INDEX idx_commission_ledger_invoice    ON commission_ledger (invoice_id);
CREATE INDEX idx_commission_ledger_earned_at  ON commission_ledger (earned_at);
CREATE INDEX idx_commission_ledger_status     ON commission_ledger (status);
CREATE INDEX idx_commission_ledger_period     ON commission_ledger (user_id, earned_at)
    WHERE status IN ('earned', 'overridden');

CREATE TRIGGER trg_commission_ledger_updated_at
    BEFORE UPDATE ON commission_ledger
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
```

### Idempotency Constraint

The unique index `(user_id, treatment_record_line_id, clinical_role) WHERE status != 'voided'` ensures:
- The commission engine cannot create duplicate entries for the same person + line
- Voided entries don't block re-computation (if an invoice is un-cancelled and re-paid)
- A user can have at most one active commission per line per role

### Status Transitions

```
earned → overridden  (admin sets override_amount_cents)
earned → voided      (invoice cancelled)
overridden → voided  (invoice cancelled after override)
```

No transition back from `voided` to `earned`. If the situation is corrected, a new entry is created.

---

## 3. Altered Table: `treatment_record_dentists` → Extended to `treatment_record_staff`

### Option: Rename + Extend (Preferred)

Rename the existing table and add support for non-dentist roles:

```sql
-- Rename table
ALTER TABLE treatment_record_dentists RENAME TO treatment_record_staff;

-- Rename indexes
ALTER INDEX idx_tr_dentists_record RENAME TO idx_tr_staff_record;
ALTER INDEX idx_tr_dentists_user   RENAME TO idx_tr_staff_user;

-- The existing 'role' column already exists with values 'primary' | 'assisting'
-- Expand to include: 'assistant' | 'assistant_2' | 'receptionist'
-- No CHECK constraint change needed (it's a TEXT column)

-- Update primary key to allow multiple roles per user per record
-- Current PK: (record_id, dentist_name) — this already supports multiple staff
-- Rename column for clarity:
ALTER TABLE treatment_record_staff RENAME COLUMN dentist_name TO staff_name;
```

### Updated Schema

```sql
CREATE TABLE treatment_record_staff (
    record_id    UUID NOT NULL REFERENCES treatment_records (id) ON DELETE CASCADE,
    user_id      UUID REFERENCES users (id) ON DELETE SET NULL,
    staff_name   TEXT NOT NULL,       -- denormalized, survives user deletion
    role         TEXT NOT NULL DEFAULT 'primary',
                 -- 'primary' | 'assisting' | 'assistant' | 'assistant_2' | 'receptionist'
    PRIMARY KEY (record_id, staff_name)
);
```

### Backward Compatibility

- All existing data has `role IN ('primary', 'assisting')` — no data migration needed
- Backend code referencing `treatment_record_dentists` must be updated to use `treatment_record_staff`
- The `TreatmentRecordDentist` model becomes `TreatmentRecordStaff` (with alias for backward compat in GraphQL if needed)

---

## 4. Altered Table: `treatment_record_lines` — Add `lab_fee_cents`

```sql
ALTER TABLE treatment_record_lines
    ADD COLUMN lab_fee_cents BIGINT;  -- NULL for non-denture procedures
```

- Only populated for denture procedures where the lab fee is known
- Used in the denture commission formula: `(lab_fee_cents + 100_000) × 0.30`
- NULL means "not applicable" (not zero)

---

## 5. Altered Table: `treatment_record_lines` — Add `quantity`

```sql
ALTER TABLE treatment_record_lines
    ADD COLUMN quantity INT NOT NULL DEFAULT 1;  -- unit count for commission calculation
```

- Represents the number of units (surfaces, canals, teeth, arches, prosthetic units)
- Default 1 for simple procedures
- Used by the commission engine as the multiplier for fixed-rate commissions
- Existing rows default to 1 (backward compatible)

---

## 6. Field Definitions & Constraints Summary

### `commission_rules`

| Field | Type | Nullable | Description |
|-------|------|----------|-------------|
| `id` | UUID | No | PK |
| `treatment_id` | UUID | Yes | Exact treatment match |
| `category` | TEXT | Yes | Category match (e.g., "Orthodontics") |
| `procedure_match` | TEXT | Yes | Pattern match on procedure_name |
| `clinical_role` | TEXT | No | Who earns: primary, assisting, assistant, assistant_2, receptionist |
| `rate_type` | TEXT | No | 'percent' or 'fixed' |
| `rate_value` | BIGINT | No | Cents (fixed) or basis points (percent) |
| `per_unit_type` | TEXT | No | Unit multiplier type |
| `threshold_cents` | BIGINT | Yes | Minimum amount to qualify |
| `threshold_scope` | TEXT | Yes | 'line' or 'record' |
| `formula` | TEXT | Yes | 'standard' (default) or 'denture' |
| `is_active` | BOOLEAN | No | Soft toggle |
| `notes` | TEXT | Yes | Admin notes |

### `commission_ledger`

| Field | Type | Nullable | Description |
|-------|------|----------|-------------|
| `id` | UUID | No | PK |
| `user_id` | UUID | No | Staff member earning commission |
| `clinical_role` | TEXT | No | Role on this specific record |
| `treatment_record_id` | UUID | No | Source treatment record |
| `treatment_record_line_id` | UUID | Yes | Specific line (NULL for record-level threshold commissions) |
| `invoice_id` | UUID | No | Invoice that triggered earning |
| `rule_id` | UUID | Yes | Rule used (NULL if manually created) |
| `rule_snapshot` | JSONB | No | Full rule at computation time |
| `computed_amount_cents` | BIGINT | No | System-calculated |
| `override_amount_cents` | BIGINT | Yes | Admin override |
| `final_amount_cents` | BIGINT | No | Effective amount |
| `computation_details` | JSONB | Yes | Breakdown for transparency |
| `status` | TEXT | No | earned, overridden, voided |
| `earned_at` | TIMESTAMPTZ | No | When invoice became fully paid |
| `voided_at` | TIMESTAMPTZ | Yes | When voided |
| `voided_reason` | TEXT | Yes | Why voided |
| `overridden_by` | UUID | Yes | Admin who overrode |
| `overridden_at` | TIMESTAMPTZ | Yes | When overridden |
| `override_reason` | TEXT | Yes | Why overridden |

---

## 7. Audit Trail

All commission mutations are audit-logged per existing system conventions:

| Action | Audit Event |
|--------|-------------|
| Commission earned (auto) | `commission.earned` |
| Commission overridden | `commission.overridden` |
| Commission voided | `commission.voided` |
| Commission rule created | `commission_rule.created` |
| Commission rule updated | `commission_rule.updated` |
| Commission rule deactivated | `commission_rule.deactivated` |

The `rule_snapshot` JSONB field on `commission_ledger` provides a permanent record of the exact rule applied, even if the rule is later modified or deleted.

---

## 8. Seed Data

The migration should include a seed script that populates `commission_rules` with all rates from the stakeholder-provided rate table (see [README.md](./README.md)). This ensures the system is immediately functional after deployment.
