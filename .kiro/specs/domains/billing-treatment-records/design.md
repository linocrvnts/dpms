# Design — Billing & Treatment Records

## Overview

Two tightly coupled domains: treatment records (clinical visit data) and billing (invoices + payments). Treatment records feed into invoices via `generateInvoiceFromRecords`. Lock rules govern editability based on invoice/payment state.

## Scope

**In scope:** Treatment record CRUD, invoice generation/CRUD, partial payments, auto-status, billing summary, lock rules, frontend modals.

**Out of scope:** Commission calculation (commission spec), appointment status changes (appointments spec).

## Architecture

- Backend: two domain modules
  - `treatment_records/` — CRUD with dentist + line sub-tables
  - `billing/` — invoice CRUD, payments, summary, generate-from-records
- Frontend: `views/BillingView.vue` (invoices), `components/patients/TreatmentRecordModal.vue` (shared modal used from appointments + patient edit)
- Store: `stores/billing.js` — Pinia for invoices, records, summary, payments

## Data Model

### `treatment_records`
| Column | Type | Notes |
|---|---|---|
| id | UUID PK | |
| patient_id | UUID FK→patients NOT NULL | |
| appointment_id | UUID FK→appointments | nullable |
| invoice_id | UUID FK→invoices | nullable — set when invoiced |
| date | DATE NOT NULL | |
| procedure_notes, next_appointment_date | TEXT, DATE | nullable |

### `treatment_record_dentists`
| Column | Type | Notes |
|---|---|---|
| record_id | UUID FK→treatment_records | composite PK with dentist_name |
| user_id | UUID FK→users | nullable |
| dentist_name | TEXT NOT NULL | denormalized |
| role | TEXT | 'primary' or 'assisting' |

### `treatment_record_lines`
| Column | Type | Notes |
|---|---|---|
| id | UUID PK | |
| record_id | UUID FK | |
| tooth_numbers | JSONB | array of FDI numbers |
| treatment_id | UUID FK→treatments | nullable |
| procedure_name | TEXT | nullable |
| amount_charged_cents | BIGINT | |
| sort_order | INT | |

### `invoices`
| Column | Type | Notes |
|---|---|---|
| id | UUID PK | |
| invoice_number | TEXT | INV-YYYYMMDD-XXXX (sequence) |
| patient_id | UUID FK | |
| subtotal/discount/tax/total_cents | BIGINT | all server-computed |
| status | invoice_status enum | draft/pending/paid/overdue/cancelled |
| paid_at | TIMESTAMPTZ | set when fully paid |

### `invoice_lines`
- id, invoice_id, treatment_id, quantity, unit_price_cents, line_total_cents

### `invoice_payments`
- id, invoice_id, amount_cents, payment_date, payment_method, notes, created_by, created_at

## API Design

### Treatment Records
| Operation | Auth | Notes |
|---|---|---|
| `treatmentRecords(filter)` | auth_checked | Paginated; filters: patient, appointment, dateFrom/To |
| `treatmentRecord(id)` | auth_checked | Audit logged |
| `createTreatmentRecord(input)` | auth | Transaction: header + dentists + lines |
| `updateTreatmentRecord(id, input)` | auth (admin for amount changes) | COALESCE header; replace dentists/lines |
| `deleteTreatmentRecord(id)` | admin | Hard delete |

### Billing
| Operation | Auth | Notes |
|---|---|---|
| `invoices(filter)` | auth | Paginated; filters: patient, status, dateFrom/To |
| `invoice(id)` | auth | Full object with lines + payments |
| `createInvoice(input)` | auth | Server-computed totals |
| `generateInvoiceFromRecords(recordIds)` | auth | Same-patient validation; links records |
| `addInvoicePayment(input)` | auth | Auto-status to paid when balance=0 |
| `cancelInvoice(id)` | admin | Unlinks treatment records |
| `billingSummary(year, month)` | auth | Aggregated totals |

## Validation Rules

- All monetary totals computed server-side — never trust client amounts
- `generateInvoiceFromRecords`: all records must belong to same patient, have no existing invoice, and have at least one line
- Invoice number generated via PostgreSQL sequence — guaranteed unique
- Payment amount must be > 0
- Treatment record lines: `amount_charged_cents` stored as BIGINT cents

## Permissions / Authorization

- Treatment record queries: `require_auth_checked` (PHI)
- Treatment record mutations: `require_auth`; admin required for amount changes and deletion
- Invoice queries/mutations: `require_auth`; admin required for cancellation
- Lock rules enforced frontend-only (see Risks)

## Error Handling

| Error | Trigger |
|---|---|
| NotFound | Record/invoice UUID not found |
| BadRequest | Empty record IDs, no lines, records from different patients, record already invoiced |
| Forbidden | Non-admin attempting amount change, deletion, or invoice cancellation |

## Testing Strategy

- Create treatment record with dentists + lines → verify totalChargedCents computed correctly
- Generate invoice from records → verify lines copied, records linked, totals match
- Add payment → verify paid_cents updated, auto-status to paid when balance=0
- Cancel invoice → verify records unlinked (invoice_id = NULL)
- Lock rules: verify frontend disables correct fields based on invoice/payment state

### Correctness Properties

- **P1: Total integrity** — `totalChargedCents` always equals sum of line `amount_charged_cents`
- **P2: Invoice balance** — `balance_cents` = `total_cents` - sum of `invoice_payments.amount_cents`
- **P3: Auto-paid status** — when sum(payments) >= total_cents, status is 'paid' and paid_at is set
- **P4: Generate-from-records atomicity** — after generateInvoiceFromRecords, all selected records have invoice_id set to the new invoice
- **P5: Cancel unlinks** — after cancelInvoice, all previously linked records have invoice_id = NULL

## Risks / Tradeoffs

- Treatment record deletion is a hard delete — inconsistent with soft-delete policy elsewhere; audit log entry is the only trace
- Lock rules (invoiced → lock procedures; paid → lock everything) are enforced only in the frontend modal — the backend does not reject updates to locked fields
- Invoice cancellation does not check for existing payments — a paid invoice can be cancelled, which may create accounting inconsistencies
- `paid_cents` and `balance_cents` are computed on every query, not stored — acceptable for current scale but may need materialization later

## Open Questions

1. Should lock rules be enforced server-side?
2. Should treatment record deletion be soft delete?
3. Should invoice cancellation be blocked if payments exist?
4. Should `paid_cents` be materialized as a stored column for performance?
