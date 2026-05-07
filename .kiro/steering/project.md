# GC Dental System — Project Quick Reference

Auto-included in every session. For detailed rules, use the steering files listed at the bottom.

---

## Stack & Compliance

- **What**: Dental clinic management system (Philippine clinics)
- **Compliance**: PH Data Privacy Act (RA 10173) baseline; HIPAA-ready for future US deployment
- **Backend**: Rust + async-graphql 7 + sqlx 0.8 + PostgreSQL, deployed as AWS Lambda
- **Frontend**: Vue 3.5 (`<script setup>`) + Pinia + Tabler 1.4.0, built with Vite 6
- **Recursion limit**: `#![recursion_limit = "512"]` in both `main.rs` and `server.rs`

---

## Essential Commands

```bash
./migrate.sh                        # Drop+recreate DB, run migrations
./seed.sh                           # Seed dev data (full profile)
./serve.sh                          # Local backend server (Axum)
npm run dev                         # Frontend dev server (Vite)
cargo sqlx prepare --workspace      # Regenerate .sqlx/ offline cache
cargo check                         # Verify backend compiles
npm run build                       # Verify frontend builds
```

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

For full workflows and domain constraints, see `#product.md`.

### Billing
- Treatment records: editable → procedures lock after invoice → fully locked after first payment
- Payment methods: Cash, Transfer, GCash, Credit/Debit

### Cash Register
- Auto cash-in on cash payments; manual cash-out entries
- "Cash to God" = cash_in − cash_out for a period
- Petty cash fund with balance tracking and admin-only reconciliation

### Attendance & Payroll
- One entry per (user, date); statuses: present (1.0×), half_day (0.5×), absent (0×), paid_leave (1.0×), unpaid_leave (0×)
- Bi-monthly payroll: 1st–15th and 16th–end; `total_pay = days_worked × daily_rate`

### Appointments
- Status flow: `pending → confirmed → completed | no_show | cancelled`
- "Complete & Record" creates treatment record + marks appointment completed

---

## Related Steering Files

- `#product.md` — Product goals, roles, workflows, business context
- `#tech.md` — Full technology stack and architecture
- `#structure.md` — Folder structure and naming conventions
- `#api-standards.md` — GraphQL/API contract
- `#backend-standards.md` — Resolver/backend implementation rules
- `#frontend-standards.md` — Vue, stores, forms, frontend behavior
- `#ui-standards.md` — General UI/visual standards
- `#tabler-1.4.0.md` — Tabler-specific UI patterns
- `#security-compliance.md` — RA 10173, HIPAA safeguards, security rules
- `#database.md` — PostgreSQL, SQLx, migrations, seeds, money, soft deletes
- `#testing-standards.md` — Testing requirements
- `#unit-testing.md` — Unit test patterns
