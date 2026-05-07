# Requirements — Billing & Treatment Records

## Goal

Treatment record management (visit header + procedure lines + dentist assignments) and invoice lifecycle (generation from records, partial payments, auto-status). This is the financial core — commission calculations depend on it.

## Actors / Roles

- **Any authenticated user** — can create/view treatment records, create invoices, record payments
- **Admin / Owner** — can cancel invoices, delete treatment records, edit amounts on existing records
- Treatment records are PHI — queries use `require_auth_checked`

## User Stories

- As a dentist, I want to record procedures performed during a visit with tooth numbers, procedure names, and amounts
- As staff, I want to generate an invoice from one or more treatment records for the same patient
- As staff, I want to record partial or full payments against an invoice
- As an admin, I want to cancel an invoice and unlink its treatment records so they can be re-invoiced

## Functional Requirements

### Treatment Records

1. WHEN `createTreatmentRecord` is called, THE SYSTEM SHALL create a record with patientId, date, optional appointmentId, dentists array, and lines array in a single transaction
2. WHEN `updateTreatmentRecord` is called, THE SYSTEM SHALL use COALESCE for date/procedureNotes/nextAppointmentDate; replace dentists and lines wholesale if provided
3. WHEN `updateTreatmentRecord` includes lines with non-zero amounts, THE SYSTEM SHALL require admin role
4. WHEN `deleteTreatmentRecord` is called, THE SYSTEM SHALL require admin role and hard-delete the record
5. `totalChargedCents` is computed server-side as the sum of all line `amount_charged_cents`
6. Dentists are ordered: primary first, then assisting, then alphabetical
7. Lines store `tooth_numbers` as JSONB array, `treatment_id` (optional FK), `procedure_name`, `amount_charged_cents`, `sort_order`

### Treatment Record Lock Rules

8. WHEN a treatment record has no invoice (`invoice_id IS NULL`), THE SYSTEM SHALL allow full editing
9. WHEN a treatment record has an invoice but no payments, THE SYSTEM SHALL lock procedures/amounts but allow editing dentists and notes
10. WHEN a treatment record has any payment recorded on its invoice, THE SYSTEM SHALL lock the entire record for non-admin users (including dentist assignments — commission basis)
11. Admin users can override all locks

### Invoice Generation

12. WHEN `generateInvoiceFromRecords` is called, THE SYSTEM SHALL validate all record IDs exist, belong to the same patient, and have no existing invoice
13. WHEN `generateInvoiceFromRecords` succeeds, THE SYSTEM SHALL copy procedure lines as invoice lines, compute totals server-side, generate invoice number (INV-YYYYMMDD-XXXX), and link records via `invoice_id`
14. WHEN records have no procedure lines, THE SYSTEM SHALL return BadRequest

### Invoice CRUD

15. WHEN `createInvoice` is called, THE SYSTEM SHALL compute subtotal from lines server-side (unit_price × quantity), apply discount/tax, and generate invoice number
16. Invoice number format: `INV-YYYYMMDD-XXXX` using a PostgreSQL sequence
17. WHEN `cancelInvoice` is called (admin), THE SYSTEM SHALL set status to cancelled and unlink all treatment records (`invoice_id = NULL`) so they can be re-invoiced

### Payments

18. WHEN `addInvoicePayment` is called, THE SYSTEM SHALL insert a payment row with amount, date (defaults to today), method, and notes
19. WHEN total payments reach or exceed invoice total, THE SYSTEM SHALL auto-set status to `paid` and `paid_at = NOW()`
20. Payment methods: Cash, Transfer, GCash, Credit/Debit
21. WHEN payment method is `cash`, THE SYSTEM SHALL auto-record a cash register entry (non-fatal)
22. Payment date defaults to today if not provided

### Billing Summary

23. WHEN `billingSummary` is queried with optional year/month, THE SYSTEM SHALL return totalBilledCents, totalCollectedCents, totalOutstandingCents
24. Outstanding = sum of (total - paid) for pending/overdue invoices only

### Frontend — Billing View

25. THE SYSTEM SHALL display summary KPI cards (billed, collected, outstanding) at the top
26. THE SYSTEM SHALL display an invoices table with filter bar (status select left, search right)
27. THE SYSTEM SHALL provide a "Generate Invoice" modal: select patient → show outstanding records → select → generate
28. THE SYSTEM SHALL provide a "Record Payment" modal with amount (defaults to balance), date (defaults to today), method, notes
29. THE SYSTEM SHALL provide an invoice detail modal with line items, payment history, balance summary, and print support

### Frontend — Treatment Record Modal

30. THE SYSTEM SHALL support create and edit modes with patient, date, dentists (multiple with role), procedure lines (tooth numbers, procedure, amount), notes, next appointment date
31. WHEN editing a record with an invoice, THE SYSTEM SHALL disable procedure fields (fieldset disabled)
32. WHEN editing a record with payments, THE SYSTEM SHALL disable all fields except for admin users
33. THE SYSTEM SHALL display lock notices explaining why fields are disabled

## Edge Cases

- Treatment record delete is a hard delete (not soft) — this is the only hard delete in the system
- Invoice cancellation unlinks treatment records — they become re-invoiceable
- Multiple treatment records can be consolidated into a single invoice
- `totalChargedCents` on TreatmentRecord is computed, not stored — always derived from lines
- Invoice `paid_cents` and `balance_cents` are computed from `invoice_payments` sum, not stored columns

## Open Questions

1. Should treatment record deletion be changed to soft delete for consistency?
2. Should invoice cancellation require confirmation of no payments (currently allows cancelling paid invoices)?
3. Should the lock rules be enforced server-side (currently frontend-only for the invoiced/paid checks)?
