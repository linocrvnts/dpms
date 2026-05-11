# Spec 04: Payroll Integration

## Purpose

Define how earned commissions are surfaced in the payroll system, including period alignment, query logic, admin overrides, and the interaction between commission status and payroll finalization.

---

## 1. Pay Period Definitions

### Dentists (clinical_role: primary, assisting)

| Period | Date Range | Example (May 2026) |
|--------|-----------|---------------------|
| First half | 5th – 19th of current month | May 5 – May 19 |
| Second half | 20th of current month – 4th of next month | May 20 – Jun 4 |

### General Staff (clinical_role: assistant, assistant_2, receptionist)

| Period | Date Range | Example (May 2026) |
|--------|-----------|---------------------|
| First half | 1st – 15th of current month | May 1 – May 15 |
| Second half | 16th – last day of current month | May 16 – May 31 |

### Period Assignment

A commission entry belongs to the period containing its `earned_at` date:

```sql
-- For dentists:
WHERE earned_at::date BETWEEN '2026-05-05' AND '2026-05-19'

-- For general staff:
WHERE earned_at::date BETWEEN '2026-05-01' AND '2026-05-15'
```

---

## 2. Payroll Query Extension

### Current PayrollEntry Model

```rust
pub struct PayrollEntry {
    pub user_id:           Uuid,
    pub staff_name:        String,
    pub role:              String,
    pub days_worked:       f64,
    pub days_absent:       i64,
    pub days_paid_leave:   i64,
    pub days_unpaid_leave: i64,
    pub payable_days:      f64,
    pub daily_rate_cents:  i64,
    pub base_salary_cents: i64,
    pub total_pay_cents:   i64,  // currently = base_salary_cents
}
```

### Extended PayrollEntry Model

```rust
pub struct PayrollEntry {
    pub user_id:              Uuid,
    pub staff_name:           String,
    pub role:                 String,
    pub days_worked:          f64,
    pub days_absent:          i64,
    pub days_paid_leave:      i64,
    pub days_unpaid_leave:    i64,
    pub payable_days:         f64,
    pub daily_rate_cents:     i64,
    pub base_salary_cents:    i64,
    // ── New fields ──
    pub commission_cents:     i64,    // SUM of final_amount_cents for the period
    pub commission_count:     i32,    // number of commission entries (for transparency)
    // ── Updated ──
    pub total_pay_cents:      i64,    // = base_salary_cents + commission_cents
}
```

### Extended PayrollSummary Model

```rust
pub struct PayrollSummary {
    pub period_from:              NaiveDate,
    pub period_to:                NaiveDate,
    pub entries:                  Vec<PayrollEntry>,
    pub total_base_salary_cents:  i64,
    pub total_commission_cents:   i64,   // NEW
    pub total_payroll_cents:      i64,   // = total_base + total_commission
}
```

---

## 3. Commission Aggregation Query

```sql
SELECT
    cl.user_id,
    COALESCE(SUM(cl.final_amount_cents), 0)::BIGINT AS commission_cents,
    COUNT(cl.id)::INT AS commission_count
FROM commission_ledger cl
WHERE cl.user_id = $1
  AND cl.status IN ('earned', 'overridden')
  AND cl.earned_at::date BETWEEN $2 AND $3
GROUP BY cl.user_id
```

This is joined to the existing attendance-based payroll query via `user_id`.

---

## 4. Dual Period Handling

The payroll query currently accepts `date_from` and `date_to` parameters. The frontend will need to compute the correct period dates based on the staff type.

### Frontend Period Selector Changes

The existing period selector (year + month + half) needs to be aware of the role-based period difference:

```javascript
function periodDates(role, year, month, half) {
    if (role === 'dentist') {
        if (half === '1') {
            return { from: `${year}-${month}-05`, to: `${year}-${month}-19` }
        } else {
            // 20th to 4th of next month
            const nextMonth = month === 12 ? 1 : month + 1
            const nextYear = month === 12 ? year + 1 : year
            return {
                from: `${year}-${month}-20`,
                to: `${nextYear}-${String(nextMonth).padStart(2, '0')}-04`
            }
        }
    } else {
        // General staff: 1st-15th, 16th-end (existing logic)
        if (half === '1') {
            return { from: `${year}-${month}-01`, to: `${year}-${month}-15` }
        } else {
            const lastDay = new Date(year, month, 0).getDate()
            return { from: `${year}-${month}-16`, to: `${year}-${month}-${lastDay}` }
        }
    }
}
```

### Backend Approach

The backend payroll query will accept `date_from` and `date_to` as before. The **frontend** is responsible for sending the correct period based on the selected view (dentist vs. staff). Alternatively, the backend can accept a `period_type` parameter and compute dates internally.

**Recommended**: Add a `period_type` enum parameter to the payroll query:

```rust
enum PayrollPeriodType {
    Dentist,    // 5th-19th, 20th-4th
    Staff,      // 1st-15th, 16th-end
}
```

The backend then:
1. Uses the dentist period dates for attendance of dentist-role users
2. Uses the staff period dates for attendance of non-dentist users
3. Uses the respective period for commission aggregation

**Or simpler for MVP**: Keep the existing `date_from`/`date_to` approach and let the frontend send the right dates. The payroll view gets a toggle: "Dentist Payroll" vs. "Staff Payroll" with different period options.

---

## 5. Payroll View UI Changes

### Payroll Tab — Updated Table Columns

| Column | Description |
|--------|-------------|
| Staff Member | Name |
| Role | Badge |
| Days Worked | From attendance |
| Absent | Count |
| Paid Leave | Count |
| Payable Days | Computed |
| Daily Rate | From staff_daily_rates |
| Base Salary | payable_days × daily_rate |
| **Commission** | **NEW — sum of earned commissions for period** |
| **Total Pay** | **Updated — base_salary + commission** |

### KPI Cards — Updated

| Card | Value |
|------|-------|
| Total Base Salary | Sum of base_salary_cents |
| **Total Commissions** | **NEW — sum of commission_cents** |
| Total Payroll | base + commissions |

### Period Selector — Updated

Add a "Payroll Type" toggle above or beside the period selector:

```
[Dentist Payroll] [Staff Payroll]

Year: [2026]  Month: [May]  Period: [5th – 19th ▼]
```

When "Dentist Payroll" is selected:
- Period options: "5th – 19th" and "20th – 4th"
- Only shows users with role = 'dentist'

When "Staff Payroll" is selected:
- Period options: "1st – 15th" and "16th – End" (existing)
- Shows users with role IN ('admin', 'staff')

---

## 6. Admin Override Flow

### Override from Payroll View

Admin can click on a commission amount in the payroll table to see the breakdown and apply overrides.

### Override Modal

```
┌─────────────────────────────────────────────────────┐
│ Commission Override — Dr. Santos                     │
│─────────────────────────────────────────────────────│
│                                                     │
│ Period: May 5 – May 19, 2026                        │
│                                                     │
│ ┌─────────────────────────────────────────────────┐ │
│ │ Procedure        │ Computed  │ Override │ Final  │ │
│ │──────────────────│──────────│─────────│────────│ │
│ │ Oral Prophylaxis │ ₱450     │ [    ]  │ ₱450   │ │
│ │ RCT (2 canals)  │ ₱3,000   │ [2500]  │ ₱2,500 │ │
│ │ Extraction       │ ₱600     │ [    ]  │ ₱600   │ │
│ └─────────────────────────────────────────────────┘ │
│                                                     │
│ Override Reason: [Required field                   ] │
│                                                     │
│ Total Commission: ₱3,550                            │
│                                                     │
│              [Cancel]  [Save Override]               │
└─────────────────────────────────────────────────────┘
```

### Override Mutation

```graphql
mutation OverrideCommission($input: OverrideCommissionInput!) {
    overrideCommission(input: $input) {
        id
        finalAmountCents
        status
    }
}

input OverrideCommissionInput {
    ledgerEntryId: UUID!
    overrideAmountCents: Int!
    reason: String!
}
```

### Override Logic

```rust
async fn override_commission(tx, input, admin_user_id, now) {
    let entry = get_ledger_entry(tx, input.ledger_entry_id).await?;

    // Validate
    if entry.status == "voided" { return Err("Cannot override voided commission"); }

    // Update
    sqlx::query!(
        r#"UPDATE commission_ledger
           SET override_amount_cents = $2,
               final_amount_cents = $2,
               status = 'overridden',
               overridden_by = $3,
               overridden_at = $4,
               override_reason = $5,
               updated_at = $4
           WHERE id = $1"#,
        input.ledger_entry_id,
        input.override_amount_cents,
        admin_user_id,
        now,
        input.reason,
    ).execute(tx).await?;

    // Audit log
    audit_log(tx, "commission.overridden", admin_user_id, ...).await?;
}
```

---

## 7. Staff Self-View

Non-admin staff can view their own commissions:

### Query (Staff Self-Service)

```graphql
query MyCommissions($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
    myCommissions(dateFrom: $dateFrom, dateTo: $dateTo) {
        entries {
            id
            treatmentRecordId
            procedureName
            patientName
            computedAmountCents
            finalAmountCents
            status
            earnedAt
        }
        totalCents
    }
}
```

### Authorization

- Staff can only see their own commissions (`user_id = current_user.id`)
- They can see computed vs. final amounts (transparency)
- They cannot see other staff's commissions
- They cannot modify or override

---

## 8. Locked/Voided Commission Behavior in Payroll

### Voided Commissions

- Voided entries (`status = 'voided'`) are **excluded** from payroll sums
- If a commission is voided after payroll has been "viewed" (no formal lock in MVP), the next payroll generation will reflect the updated total
- No formal payroll lock mechanism in MVP — payroll is always computed on-the-fly

### Overridden Commissions

- Overridden entries use `final_amount_cents` (which equals `override_amount_cents`)
- They appear in payroll with the overridden amount
- The original `computed_amount_cents` is preserved for audit

### Future: Payroll Finalization (Post-MVP)

For a future release, consider:
- A "Finalize Payroll" action that snapshots the period's totals
- Once finalized, commissions in that period cannot be voided or overridden without admin unlock
- This prevents retroactive changes to already-disbursed payroll

---

## 9. GraphQL Schema Changes

### Extended PayrollEntry Type

```graphql
type PayrollEntry {
    userId: UUID!
    staffName: String!
    role: String!
    daysWorked: Float!
    daysAbsent: Int!
    daysPaidLeave: Int!
    daysUnpaidLeave: Int!
    payableDays: Float!
    dailyRateCents: Int!
    baseSalaryCents: Int!
    commissionCents: Int!       # NEW
    commissionCount: Int!       # NEW
    totalPayCents: Int!         # UPDATED: base + commission
}

type PayrollSummary {
    periodFrom: NaiveDate!
    periodTo: NaiveDate!
    entries: [PayrollEntry!]!
    totalBaseSalaryCents: Int!
    totalCommissionCents: Int!  # NEW
    totalPayrollCents: Int!     # UPDATED: base + commission
}
```

### New Commission Queries

```graphql
type Query {
    # Admin: commission breakdown for a user in a period
    commissionBreakdown(userId: UUID!, dateFrom: NaiveDate!, dateTo: NaiveDate!): CommissionBreakdown!

    # Self-service: my commissions
    myCommissions(dateFrom: NaiveDate!, dateTo: NaiveDate!): CommissionBreakdown!
}

type CommissionBreakdown {
    entries: [CommissionEntry!]!
    totalComputedCents: Int!
    totalFinalCents: Int!
}

type CommissionEntry {
    id: UUID!
    clinicalRole: String!
    treatmentRecordId: UUID!
    treatmentRecordLineId: UUID
    procedureName: String
    patientName: String
    computedAmountCents: Int!
    overrideAmountCents: Int
    finalAmountCents: Int!
    status: String!
    earnedAt: DateTime!
    computationDetails: JSON
}
```

### New Commission Mutations

```graphql
type Mutation {
    # Admin only
    overrideCommission(input: OverrideCommissionInput!): CommissionEntry!
}

input OverrideCommissionInput {
    ledgerEntryId: UUID!
    overrideAmountCents: Int!
    reason: String!
}
```

---

## 10. Migration Path for Existing Payroll

### No Breaking Changes

- The payroll query continues to work as before for the attendance/salary portion
- Commission is additive — `commission_cents` defaults to 0 for periods with no earned commissions
- `total_pay_cents` formula changes from `base_salary` to `base_salary + commission`
- Frontend adds the commission column; existing columns remain unchanged

### Rollout

1. Deploy migration (new tables, altered columns)
2. Deploy backend (extended payroll query, commission engine)
3. Deploy frontend (updated payroll view)
4. Seed commission rules
5. From this point forward, new fully-paid invoices trigger commission computation
6. Historical records are unaffected (going forward only, per stakeholder decision)
