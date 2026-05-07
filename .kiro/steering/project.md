# GC Dental System — Project Steering

Auto-included in every session. For detailed references, use `#product.md`, `#tech.md`, `#structure.md`, `#api-standards.md`, or `#security-standards.md`.

---

## Quick Reference

- **What**: Dental clinic management system (Philippine clinics, HIPAA-minimum)
- **Backend**: Rust + async-graphql 7 + sqlx 0.8 + PostgreSQL, deployed as AWS Lambda
- **Frontend**: Vue 3.5 (`<script setup>`) + Pinia + Tabler 1.4.0, built with Vite 6
- **Dev**: `./migrate.sh` (drop+recreate+seed), `./serve.sh` (local server), `npm run dev` (frontend)
- **Recursion limit**: `#![recursion_limit = "512"]` in both `main.rs` and `server.rs`

---

## Domain Overview

| Domain | Backend | Frontend | Notes |
|--------|---------|----------|-------|
| Auth | `domains/auth` | `stores/auth.js` | JWT, Argon2id, invite flow |
| Patients | `domains/patients` | `views/patients/` | 6-step wizard (add), tabbed edit |
| Medical History | `domains/medical_history` | Patient wizard step 2 | PHI — audit logged |
| Dental History | `domains/dental_history` | Patient wizard step 3 | |
| Informed Consent | `domains/consent` | Patient wizard step 4 | Immutable signatures |
| Dental Chart | `domains/dental_chart` | Patient wizard step 5 | FDI odontogram, 11 conditions |
| Appointments | `domains/appointments` | `views/AppointmentsView.vue` | Status: pending→confirmed→completed/no_show/cancelled |
| Treatment Records | `domains/treatment_records` | `components/patients/TreatmentRecordModal.vue` | Lines (procedures) + dentists |
| Billing | `domains/billing` | `views/BillingView.vue` | Invoices, partial payments, lock rules |
| Treatments | `domains/treatments` | `views/TreatmentsView.vue` | Procedure catalogue |
| Staff | `domains/staff` | `views/StaffView.vue` | Admin only |
| Inventory | `domains/inventory` | `views/InventoryView.vue` | Stock transfers |
| Cash Register | `domains/cash_register` | `views/CashRegisterView.vue`, `stores/cashRegister.js` | Daily cash in/out, petty cash fund, "Cash to God" |
| Attendance | `domains/attendance` | `views/AttendanceView.vue`, `stores/attendance.js` | Weekly timesheet grid, daily rates (per-user) |
| Payroll | `domains/payroll` | `views/PayrollView.vue`, `stores/payroll.js` | Daily summary report, bi-monthly payroll computation |
| Dashboard | `domains/dashboard` | `views/DashboardView.vue` | KPIs, revenue trend, schedule |
| Reports | — | `views/ReportsView.vue` | Revenue reports |
| Settings | — | `views/SettingsView.vue` | Clinic info, branches, hours, staff daily rates |
| Audit | `domains/audit` | `views/ActivityView.vue` | HIPAA audit log, admin only |
| Notifications | `domains/notifications` | — | In-app notifications |
| Branches | `domains/branches` | Settings > Branches | Multi-location support |
| Mailer | `domains/mailer` | — | Email delivery abstraction (sync SES / async S3→Lambda) |
| Uploads | `domains/uploads` | — | S3 presigned URL uploads, avatar management |

---

## Key Business Rules

### Billing & Invoices
- Treatment records editable until invoiced; procedures lock after invoice; fully locked after first payment
- Invoices consolidate multiple treatment records per patient
- Payment methods: Cash, Transfer, GCash, Credit/Debit

### Cash Register
- Auto-records cash-in when `payment_method = 'cash'` on invoice payments
- Cash-out categories: `emergency_purchase`, `utilities`, `food`, `petty_cash_draw`, `other`
- "Cash to God" = cash_in − cash_out for a period
- Petty cash fund: balance tracked, draws auto-deduct, reconciliation resets balance (admin only)

### Attendance & Daily Rates
- One entry per (user, date), upsert on conflict
- Statuses: `present` (1.0×), `half_day` (0.5×), `absent` (0×), `paid_leave` (1.0×), `unpaid_leave` (0×)
- Daily rates per-user with effective_from/effective_to history; configured in Settings
- Weekly timesheet grid UI with batch save

### Payroll
- Bi-monthly periods: 1st–15th and 16th–end of month
- `total_pay = days_worked × daily_rate`
- Daily summary report: collections by payment method, expenses, net cash

### Appointments
- Status flow: `pending → confirmed → completed | no_show | cancelled`
- "Complete & Record" creates treatment record + marks appointment completed
- Conflict detection is advisory only (multiple chairs allowed)

---

## Tabler UI Patterns

Verify against local reference at `/Users/lino/workspace-dossier/tabler-core-1.4.0`.

### Text Casing
- **Buttons**: Title Case — **Labels/Headers**: Sentence case — **Tabs/Card titles/Page headers**: Title Case

### Component Patterns
- **KPI cards**: `subheader` → `d-flex align-items-baseline` → `h1 mb-0 me-2`
- **Tables**: `table table-vcenter table-hover card-table` in `table-responsive`; actions: `btn btn-sm btn-ghost-secondary`
- **Filter bar**: `card-body border-bottom py-3`; filters left, search right
- **Tabs**: `nav nav-tabs card-header-tabs` in `card-header`; use `<a href="#">` not `<button>`
- **Badges**: `badge bg-{color}-lt`
- **Modals**: `AppModal` with `<template #footer-actions>`
- **Alerts**: `alert-dismissible` + `btn-close`, never auto-dismiss
- **Settings layout**: single card, `row g-0`, `col-md-3 border-end` sidebar + `col-md-9` content

### Forms
- Dirty tracking against snapshot; disable save when `!isDirty` or loading
- Reload from server on tab switch
- Money: `₱` prefix, `en-PH` locale, 2 decimals, `—` for null
- Phones: `+63 9XX XXX XXXX` via `usePhoneInput` composable

---

## Seed Data
- Owner: `owner@clinic.local` / `ChangeMe123!`
- Petty cash replenishment: ₱500.00
- Consent: PDA Informed Consent v1.0
