# Tasks — Billing & Treatment Records

## Database

- [x] 1. Create `treatment_records` table with patient_id, appointment_id, invoice_id (nullable), date, procedure_notes, next_appointment_date — _Req: 1, 8_
- [x] 2. Create `treatment_record_dentists` table with record_id, user_id, dentist_name, role; composite unique on (record_id, dentist_name) — _Req: 6_
- [x] 3. Create `treatment_record_lines` table with tooth_numbers JSONB, treatment_id, procedure_name, amount_charged_cents BIGINT, sort_order — _Req: 7_
- [x] 4. Create `invoices` table with invoice_number, patient_id, subtotal/discount/tax/total_cents BIGINT, status enum, due_date, paid_at — _Req: 15, 16_
- [x] 5. Create `invoice_lines` table with treatment_id, quantity, unit_price_cents, line_total_cents — _Req: 15_
- [x] 6. Create `invoice_payments` table with amount_cents, payment_date, payment_method, notes, created_by — _Req: 18_
- [x] 7. Create `invoice_number_seq` PostgreSQL sequence for INV-YYYYMMDD-XXXX generation — _Req: 16_

## Backend — Treatment Records

- [x] 8. Implement `createTreatmentRecord` mutation: transaction with header + save_dentists + save_lines, audit logged — _Req: 1_
- [x] 9. Implement `updateTreatmentRecord` mutation: COALESCE header, replace dentists/lines if provided, require admin for amount changes — _Req: 2, 3_
- [x] 10. Implement `deleteTreatmentRecord` mutation: admin required, hard delete, audit logged — _Req: 4_
- [x] 11. Implement `treatmentRecords` / `treatmentRecord` queries: auth_checked, paginated, filterable, audit logged — _Req: 5, 6_

## Backend — Billing

- [x] 12. Implement `generateInvoiceFromRecords` mutation: validate same patient + no existing invoice + has lines, copy lines, link records, transaction — _Req: 12, 13, 14_
- [x] 13. Implement `createInvoice` mutation: server-computed totals, generate invoice number, transaction — _Req: 15, 16_
- [x] 14. Implement `addInvoicePayment` mutation: insert payment, auto-set status to paid when balance=0, auto cash register entry — _Req: 18, 19, 20, 21, 22_
- [x] 15. Implement `cancelInvoice` mutation: admin, set cancelled, unlink treatment records — _Req: 17_
- [x] 16. Implement `invoices` / `invoice` queries: paginated, filterable, build with payments + lines — _Req: 15_
- [x] 17. Implement `billingSummary` query: aggregated billed/collected/outstanding by year/month — _Req: 23, 24_

## Frontend

- [x] 18. Implement BillingView: summary KPI cards, invoices table with status filter, pagination — _Req: 25, 26_
- [x] 19. Implement Generate Invoice modal: patient select → outstanding records → select → generate — _Req: 27_
- [x] 20. Implement Record Payment modal: amount (defaults to balance), date (defaults to today), method, notes — _Req: 28_
- [x] 21. Implement Invoice Detail modal: line items, payment history, balance summary, print support — _Req: 29_
- [x] 22. Implement TreatmentRecordModal: create/edit, dentists with roles, procedure lines, lock notices based on invoice/payment state — _Req: 30, 31, 32, 33_
- [x] 23. Implement billing Pinia store: fetchRecords, fetchInvoices, generateInvoice, recordPayment, cancelInvoice, fetchSummary — _Req: 25_

## Security & Validation

- [x] 24. Verify treatment record queries use `require_auth_checked` and audit log PHI access — _Req: 11_
- [x] 25. Verify all monetary totals computed server-side (subtotal, total, paid_cents, balance_cents) — _Req: 5, 15_

## Property-Based Tests

- [ ] 26. Write PBT: total integrity (P1), invoice balance (P2), auto-paid status (P3), generate atomicity (P4), cancel unlinks (P5)

## Notes

- Tasks 1–25 are complete (retrospective)
- Task 26 is pending — property-based tests not yet written
- Lock rules are frontend-only — server-side enforcement is an open question
