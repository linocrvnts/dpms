# Requirements — Settings

## Goal

The Settings domain provides clinic-wide configuration: clinic identity (name, contact info), physical branch management, and working hours. It also hosts the commission rates tab (documented in the commission spec). This is the first thing a clinic owner configures after onboarding.

## Actors / Roles

- **Any authenticated user** — can read clinic settings, branches, and working hours
- **Admin / Owner** — can modify clinic settings, create/update branches, update working hours
- `clinicSettings` query requires no auth (used on public-facing pages)

## User Stories

- As a clinic owner, I want to set my clinic's name, email, phone, website, and about text so patients and staff see accurate information
- As an admin, I want to create and manage branches so appointments and staff can be scoped to a location
- As an admin, I want to set working hours per day of the week so the schedule reflects when the clinic is open
- As any user, I want to view branches and hours so I know where and when the clinic operates

## Functional Requirements

### Clinic Info

1. WHEN `clinicSettings` is queried, THE SYSTEM SHALL return the single-row `clinic_settings` record (id=1) with fields: name, email, phone, website, about, updatedAt
2. WHEN `clinicSettings` is queried, THE SYSTEM SHALL NOT require authentication
3. WHEN `updateClinicSettings` is called, THE SYSTEM SHALL require at least admin role
4. WHEN `updateClinicSettings` is called, THE SYSTEM SHALL use COALESCE for `name` (never null) and direct assignment for email, phone, website, about (nullable — can be cleared)
5. WHEN `updateClinicSettings` succeeds, THE SYSTEM SHALL write an audit log entry with action "updated", resource_type "clinic"

### Branches

6. WHEN `branches` is queried with `activeOnly: true` (default), THE SYSTEM SHALL return only branches where `is_active = true`, ordered by name
7. WHEN `branches` is queried with `activeOnly: false`, THE SYSTEM SHALL return all branches regardless of status
8. WHEN `branch(id)` is queried with a non-existent UUID, THE SYSTEM SHALL return a NotFound error
9. WHEN `createBranch` is called, THE SYSTEM SHALL require at least admin role and create a branch with `is_active = true`
10. WHEN `updateBranch` is called, THE SYSTEM SHALL require at least admin role and use COALESCE for name and is_active; direct assignment for address, phone, email (nullable)
11. WHEN `updateBranch` is called with a non-existent UUID, THE SYSTEM SHALL return a NotFound error
12. WHEN a branch is created or updated, THE SYSTEM SHALL write an audit log entry
13. THE SYSTEM SHALL never hard-delete branches; deactivation sets `is_active = false`

### Working Hours

14. WHEN `clinicHours` is queried, THE SYSTEM SHALL return 7 rows (day_of_week 0–6, Sunday–Saturday) ordered by day_of_week
15. WHEN `updateClinicHours` is called, THE SYSTEM SHALL require at least admin role
16. WHEN `updateClinicHours` is called with fewer or more than 7 entries, THE SYSTEM SHALL return a BadRequest error
17. WHEN `updateClinicHours` is called, THE SYSTEM SHALL parse open_time and close_time as "HH:MM" format; return BadRequest on invalid format
18. WHEN `updateClinicHours` succeeds, THE SYSTEM SHALL update all 7 rows in a single transaction and return the updated hours

### Frontend — Settings View

19. THE SYSTEM SHALL display settings in a single-card layout with sidebar nav (Tabler settings pattern: `row g-0`, `border-end`, `list-group-transparent`)
20. THE SYSTEM SHALL show tabs: Clinic Info, Branches, Notifications, Working Hours, Commission Rates (admin only), Account, Security
21. WHEN the user switches tabs, THE SYSTEM SHALL clear all alert messages from the previous tab
22. WHEN the user modifies a form and switches tabs without saving, THE SYSTEM SHALL reload data from the server (no stale local state)
23. THE SYSTEM SHALL disable the Save button when the form is not dirty or is loading
24. THE SYSTEM SHALL show the Commission Rates tab only for admin/owner users

## Edge Cases

- `clinic_settings` is a single-row table (id=1, enforced by CHECK constraint) — there is no create, only update
- `clinicHours` rows are pre-seeded (0–6); the mutation updates existing rows, never inserts
- Branch deactivation does not cascade — appointments and staff referencing the branch retain their `branch_id`
- Frontend validates open/close times client-side (close > open, both required when day is open) before submitting

## Open Questions

- Should `clinicSettings` query require auth? Currently it does not, which means clinic name/contact is publicly accessible via GraphQL
- Should branch deactivation warn if active staff or future appointments reference it?
- Working hours are clinic-wide — should they be per-branch in the future?
