# Spec 03: Commission Calculation Engine

## Purpose

Define the complete lifecycle of commission calculation — from the triggering event (invoice fully paid) through rule matching, staff attribution, formula application, and ledger entry creation.

---

## 1. Trigger: Invoice Fully Paid

### When to Fire

The commission engine is invoked when an invoice transitions to fully-paid status:

```
Condition: SUM(invoice_payments.amount_cents) >= invoice.total_cents
           AND invoice.status is updated to 'paid'
```

### Integration Point

The engine is called from the `addInvoicePayment` mutation, **after** the payment is persisted and the invoice status is updated. It runs within the same database transaction to ensure atomicity.

```rust
// Pseudocode in add_invoice_payment mutation:
insert_payment(&tx, input).await?;
let new_paid = recalculate_paid_total(&tx, invoice_id).await?;

if new_paid >= invoice.total_cents {
    update_invoice_status(&tx, invoice_id, InvoiceStatus::Paid).await?;
    // ← Commission engine fires here
    compute_commissions(&tx, invoice_id, now).await?;
}
```

### Idempotency Guard

Before computing, check if commissions already exist for this invoice:

```sql
SELECT COUNT(*) FROM commission_ledger
WHERE invoice_id = $1 AND status != 'voided'
```

If count > 0, skip computation (already processed). This prevents duplicates if the payment mutation is retried or if the invoice status is set to paid multiple times.

---

## 2. Step 1: Resolve Treatment Records

Find all treatment records linked to the paid invoice:

```sql
SELECT * FROM treatment_records
WHERE invoice_id = $1
```

An invoice may link to one or more treatment records (though typically one).

---

## 3. Step 2: Load Treatment Record Lines

For each treatment record, load all procedure lines:

```sql
SELECT
    trl.*,
    t.name AS treatment_name,
    t.category AS treatment_category
FROM treatment_record_lines trl
LEFT JOIN treatments t ON t.id = trl.treatment_id
WHERE trl.record_id = $1
ORDER BY trl.sort_order
```

---

## 4. Step 3: Load Staff Assignments

For each treatment record, load all assigned staff:

```sql
SELECT * FROM treatment_record_staff
WHERE record_id = $1
```

Group by role type:
- **Dentists**: `role IN ('primary', 'assisting')` — subject to split
- **Assistants**: `role = 'assistant'`
- **2nd Assistants**: `role = 'assistant_2'`
- **Receptionists**: `role = 'receptionist'`

---

## 5. Step 4: Rule Matching

For each treatment record line, find applicable commission rules.

### Matching Algorithm

```
For each line:
  For each clinical_role that has staff assigned:
    1. Try exact match: rule.treatment_id = line.treatment_id AND rule.clinical_role = role
    2. If no match, try pattern: rule.procedure_match ILIKE line.procedure_name AND rule.clinical_role = role
    3. If no match, try category: rule.category = treatment.category AND rule.clinical_role = role
    4. If no match at any level → no commission for this role on this line
```

### Filter Conditions

Only consider rules where:
- `is_active = TRUE`
- `clinical_role` matches the staff member's role on this record

### Caching

Load all active commission rules once at the start of computation (they're a small dataset). Match in application code rather than per-line queries.

---

## 6. Step 5: Formula Application

### Standard Fixed

```rust
fn compute_fixed(rule: &CommissionRule, line: &TreatmentRecordLine) -> i64 {
    let unit_count = match rule.per_unit_type {
        "procedure" => 1,
        "surface" | "tooth" | "canal" | "arch" | "unit" => line.quantity,
        _ => 1,
    };
    rule.rate_value * unit_count as i64
}
```

### Standard Percent

```rust
fn compute_percent(rule: &CommissionRule, line: &TreatmentRecordLine) -> i64 {
    // rate_value is in basis points (3000 = 30%)
    let commission = (line.amount_charged_cents * rule.rate_value) / 10_000;
    commission
}
```

### Denture Formula

```rust
fn compute_denture(line: &TreatmentRecordLine) -> i64 {
    let lab_fee = line.lab_fee_cents.unwrap_or(0);
    let base = lab_fee + 100_000; // lab fee + ₱1,000
    (base * 3000) / 10_000       // × 30%
}
```

If `lab_fee_cents` is NULL for a denture line, the commission is computed with lab_fee = 0 (resulting in ₱1,000 × 30% = ₱300). A warning should be logged.

---

## 7. Step 6: Dentist Split

After computing the raw commission for a line:

```rust
fn apply_dentist_split(raw_commission: i64, dentist_count: usize) -> i64 {
    if dentist_count == 0 { return 0; }
    raw_commission / dentist_count as i64  // floor division
}
```

Rules:
- Only applies to `clinical_role IN ('primary', 'assisting')`
- `dentist_count` = number of staff with role 'primary' or 'assisting' on the record
- Assistants and receptionists are **not** split — they each get their full computed amount
- If only 1 dentist, no split occurs (÷ 1)

---

## 8. Step 7: Threshold Checks

### Record-Level Threshold (Assistant Restoration)

```rust
fn check_record_threshold(
    rule: &CommissionRule,
    lines: &[TreatmentRecordLine],
) -> bool {
    if rule.threshold_cents.is_none() { return true; }

    let threshold = rule.threshold_cents.unwrap();

    match rule.threshold_scope.as_deref() {
        Some("record") => {
            // Sum all lines matching this rule's category/treatment in the record
            let total: i64 = lines.iter()
                .filter(|l| matches_rule_criteria(rule, l))
                .map(|l| l.amount_charged_cents)
                .sum();
            total > threshold
        }
        Some("line") => {
            // Evaluated per-line (each line must exceed threshold individually)
            // Handled in the per-line loop
            true
        }
        _ => true,
    }
}
```

For the assistant restoration rule:
- Sum all restoration lines in the treatment record
- If total > ₱4,000 (400_000 cents) → assistant earns ₱100 (once per record, not per line)
- The commission is created with `treatment_record_line_id = NULL` (record-level)

---

## 9. Step 8: Rate Snapshotting

When creating a ledger entry, snapshot the rule details:

```rust
let rule_snapshot = json!({
    "rule_id": rule.id,
    "treatment_id": rule.treatment_id,
    "category": rule.category,
    "procedure_match": rule.procedure_match,
    "clinical_role": rule.clinical_role,
    "rate_type": rule.rate_type,
    "rate_value": rule.rate_value,
    "per_unit_type": rule.per_unit_type,
    "threshold_cents": rule.threshold_cents,
    "formula": rule.formula,
});

let computation_details = json!({
    "line_amount_charged_cents": line.amount_charged_cents,
    "unit_count": unit_count,
    "raw_commission_cents": raw_commission,
    "dentist_count": dentist_count,
    "split_applied": dentist_count > 1,
    "final_per_dentist_cents": split_commission,
    "lab_fee_cents": line.lab_fee_cents,  // for denture formula
});
```

This ensures:
- The exact rule and calculation can be audited later
- Rule changes don't retroactively affect past commissions
- Disputes can be resolved by examining the snapshot

---

## 10. Step 9: Ledger Entry Creation

For each (staff_member, line) combination that earns commission:

```sql
INSERT INTO commission_ledger (
    user_id, clinical_role,
    treatment_record_id, treatment_record_line_id, invoice_id,
    rule_id, rule_snapshot,
    computed_amount_cents, final_amount_cents,
    computation_details,
    status, earned_at
) VALUES (
    $1, $2, $3, $4, $5, $6, $7, $8, $8, $9, 'earned', $10
)
ON CONFLICT (user_id, treatment_record_line_id, clinical_role)
    WHERE status != 'voided'
DO NOTHING;  -- idempotency: skip if already exists
```

The `ON CONFLICT DO NOTHING` ensures the engine is safe to re-run without creating duplicates.

---

## 11. Complete Algorithm (Pseudocode)

```rust
async fn compute_commissions(tx: &mut Transaction, invoice_id: Uuid, now: DateTime<Utc>) -> Result<()> {
    // Idempotency check
    let existing = count_ledger_entries(tx, invoice_id).await?;
    if existing > 0 { return Ok(()); }

    // Load all active rules (small dataset, cache in memory)
    let rules = load_active_commission_rules(tx).await?;

    // Find treatment records for this invoice
    let records = find_treatment_records_by_invoice(tx, invoice_id).await?;

    for record in &records {
        let lines = load_record_lines(tx, record.id).await?;
        let staff = load_record_staff(tx, record.id).await?;

        let dentists: Vec<_> = staff.iter()
            .filter(|s| s.role == "primary" || s.role == "assisting")
            .collect();
        let dentist_count = dentists.len();

        // ── Per-line commissions ──────────────────────────────────────────
        for line in &lines {
            // For each role type, find matching rule and compute
            for role in &["primary", "assisting", "assistant", "assistant_2", "receptionist"] {
                let staff_with_role: Vec<_> = staff.iter()
                    .filter(|s| &s.role.as_str() == role)
                    .collect();

                if staff_with_role.is_empty() { continue; }

                let rule = match_rule(&rules, &line, role);
                if rule.is_none() { continue; }
                let rule = rule.unwrap();

                // Skip if line-level threshold not met
                if rule.threshold_scope == Some("line") {
                    if line.amount_charged_cents <= rule.threshold_cents.unwrap_or(0) {
                        continue;
                    }
                }

                // Compute raw commission
                let raw = match rule.formula.as_deref() {
                    Some("denture") => compute_denture(&line),
                    _ => match rule.rate_type.as_str() {
                        "fixed" => compute_fixed(&rule, &line),
                        "percent" => compute_percent(&rule, &line),
                        _ => 0,
                    },
                };

                if raw == 0 { continue; }

                // Apply dentist split (only for dentist roles)
                let is_dentist_role = *role == "primary" || *role == "assisting";
                let per_person = if is_dentist_role && dentist_count > 1 {
                    raw / dentist_count as i64
                } else {
                    raw
                };

                // Create ledger entry for each staff member with this role
                for person in &staff_with_role {
                    insert_ledger_entry(tx, LedgerEntry {
                        user_id: person.user_id,
                        clinical_role: role.to_string(),
                        treatment_record_id: record.id,
                        treatment_record_line_id: Some(line.id),
                        invoice_id,
                        rule_id: Some(rule.id),
                        rule_snapshot: snapshot_rule(&rule),
                        computed_amount_cents: per_person,
                        final_amount_cents: per_person,
                        computation_details: build_details(&line, &rule, raw, dentist_count, per_person),
                        status: "earned",
                        earned_at: now,
                    }).await?;
                }
            }
        }

        // ── Record-level threshold commissions ────────────────────────────
        // (e.g., assistant restoration > ₱4,000)
        for rule in rules.iter().filter(|r| r.threshold_scope == Some("record".into())) {
            let staff_with_role: Vec<_> = staff.iter()
                .filter(|s| s.role == rule.clinical_role)
                .collect();

            if staff_with_role.is_empty() { continue; }

            if check_record_threshold(&rule, &lines) {
                let commission = match rule.rate_type.as_str() {
                    "fixed" => rule.rate_value,
                    "percent" => {
                        let total: i64 = lines.iter()
                            .filter(|l| matches_rule_criteria(&rule, l))
                            .map(|l| l.amount_charged_cents)
                            .sum();
                        (total * rule.rate_value) / 10_000
                    }
                    _ => 0,
                };

                for person in &staff_with_role {
                    insert_ledger_entry(tx, LedgerEntry {
                        user_id: person.user_id,
                        clinical_role: rule.clinical_role.clone(),
                        treatment_record_id: record.id,
                        treatment_record_line_id: None,  // record-level
                        invoice_id,
                        rule_id: Some(rule.id),
                        rule_snapshot: snapshot_rule(&rule),
                        computed_amount_cents: commission,
                        final_amount_cents: commission,
                        computation_details: json!({ "threshold_met": true, "record_total": total }),
                        status: "earned",
                        earned_at: now,
                    }).await?;
                }
            }
        }
    }

    Ok(())
}
```

---

## 12. Voiding Commissions (Invoice Cancelled)

When an invoice is cancelled after commissions have been earned:

```rust
async fn void_commissions_for_invoice(tx: &mut Transaction, invoice_id: Uuid, reason: &str, now: DateTime<Utc>) -> Result<()> {
    sqlx::query!(
        r#"UPDATE commission_ledger
           SET status = 'voided', voided_at = $2, voided_reason = $3, updated_at = $2
           WHERE invoice_id = $1 AND status IN ('earned', 'overridden')"#,
        invoice_id, now, reason
    )
    .execute(tx)
    .await?;

    Ok(())
}
```

This is called from the `cancelInvoice` mutation.

---

## 13. Error Handling

| Scenario | Behavior |
|----------|----------|
| No treatment record linked to invoice | Skip silently (not all invoices have treatment records) |
| No staff assigned to treatment record | Skip silently (no one to pay) |
| No matching rule for a line/role | Skip that line/role (₱0 commission) |
| Lab fee NULL on denture line | Compute with lab_fee = 0, log warning |
| Database constraint violation (duplicate) | `ON CONFLICT DO NOTHING` — idempotent |
| Rule matching ambiguity (multiple matches) | Use first by `created_at ASC`, log warning |

---

## 14. Performance Considerations

- Commission rules are a small dataset (<100 rows) — load all into memory once per computation
- Each invoice typically links to 1 treatment record with 1–10 lines and 1–4 staff
- The computation is O(lines × staff × rules) which is negligible
- The engine runs within the payment transaction — keep it fast (no external calls)
- Index on `commission_ledger(invoice_id)` ensures the idempotency check is fast
