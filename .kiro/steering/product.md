---
inclusion: manual
---

# Product Overview

## Summary

GC Dental System is a dental clinic management system built for Philippine dental practices. It covers the full operational lifecycle: patient intake (6-step wizard with medical/dental history, informed consent, and FDI odontogram), appointment scheduling, treatment recording, invoicing with partial payments, cash register management, attendance, and bi-monthly payroll. The system enforces Philippine Data Privacy Act (RA 10173) compliance and HIPAA-readiness for future US deployment through audit logging, session invalidation, Argon2id hashing, and soft deletes. Multi-branch support allows a single deployment to serve clinic chains.

## Primary Users / Roles

- **Owner** — full access, top of hierarchy
- **Admin** — manages staff, payroll, audit logs, daily rates, cash register reconciliation
- **Dentist** — clinical workflows (appointments, treatment records, dental charts)
- **Staff** — front-desk operations (scheduling, patient intake, billing); also serves as dental assistant role in treatment records

Role hierarchy: `staff < dentist < admin < owner`. Higher roles inherit all lower permissions.

## Core Workflows

- **Patient registration** — 6-step wizard: personal info → medical history → dental history → informed consent (immutable signature) → dental chart (FDI odontogram, 11 conditions) → summary
- **Appointment lifecycle** — `pending → confirmed → completed | no_show | cancelled`; "Complete & Record" creates treatment record and marks done in one action
- **Treatment → Billing** — treatment records list procedures + dentist assignments (primary/assisting); records lock progressively (editable → procedures locked after invoice → fully locked after first payment)
- **Invoicing & payments** — consolidate multiple treatment records per patient; partial payments across Cash, GCash, Transfer, Card
- **Cash register** — tracks physical cash drawer; auto-records cash payments; manual cash-out entries; petty cash fund with balance, draws, and reconciliation ("Cash to God" = net cash)
- **Attendance & payroll** — weekly timesheet grid (present/half-day/absent/paid-leave/unpaid-leave); bi-monthly payroll = days_worked × daily_rate
- **Inventory** — central warehouse + branch stock; transfers between locations; low-stock alerts on dashboard

## Key Capabilities

- Multi-branch scoping for appointments, inventory, and staff
- Per-user daily rates with effective date history
- Revenue reports with year/month filtering
- Daily summary report: collections by payment method, expenses, net cash
- HIPAA audit log with action/resource filtering, 6-year retention
- Dashboard KPIs: today's appointments, active patients, monthly billed/collected/outstanding, pending invoices, low stock
- Invite-based staff onboarding with forced password change
- Procedure catalogue management

## Business Goals (Inferred)

- Replace paper-based or spreadsheet clinic operations with a single integrated system
- Ensure financial accuracy through cent-based money storage and progressive record locking
- Meet Philippine Data Privacy Act (RA 10173) compliance for patient data handling; maintain HIPAA-readiness for potential US market expansion
- Support owner visibility into daily cash flow, staff productivity, and revenue trends
- Enable multi-location clinic management from one interface

## Domain Constraints

- All money stored as integer cents (BIGINT) — no floating-point currency
- PHI access must be audit-logged; audit retention minimum 6 years
- Informed consent signatures are immutable and denormalized for legal permanence
- Treatment records become progressively read-only as billing advances
- Payroll periods are fixed: 1st–15th and 16th–end of month

## Open Questions

- Two-factor authentication has a UI toggle but no backend implementation
- Email/SMS notifications are not implemented (in-app only)
- Batch stock transfers have a frontend route but backend completeness is unclear
- Staff specialization and bio fields exist in the database but have no UI exposure
- Dental/medical history structured data (JSONB) lacks selection UI — appears to be free-form only
