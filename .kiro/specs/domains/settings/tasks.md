# Tasks — Settings

## Database

- [x] 1. Create `clinic_settings` single-row table with CHECK(id=1), name NOT NULL, nullable email/phone/website/about, audit_retention_days DEFAULT 2190
- [x] 2. Create `branches` table with UUID PK, name NOT NULL, nullable address/phone/email, is_active DEFAULT true, timestamps with trigger
- [x] 3. Create `clinic_hours` table with day_of_week SMALLINT PK (CHECK 0–6), is_open, nullable open_time/close_time (TIME), timestamp with trigger
- [x] 4. Seed `clinic_settings` row (id=1, name='My Dental Clinic', audit_retention_days=2190) and 7 `clinic_hours` rows (0–6, all closed)

## Backend

- [x] 5. Implement `ClinicQuery::clinicSettings` — no auth, returns single row from clinic_settings
- [x] 6. Implement `ClinicMutation::updateClinicSettings` — admin required, COALESCE for name, direct assign for nullable fields, audit logged
- [x] 7. Implement `BranchQuery::branches(activeOnly)` — auth required, defaults activeOnly=true, ordered by name
- [x] 8. Implement `BranchQuery::branch(id)` — auth required, returns NotFound on miss
- [x] 9. Implement `BranchMutation::createBranch` — admin required, is_active=true, audit logged
- [x] 10. Implement `BranchMutation::updateBranch` — admin required, COALESCE for name/is_active, direct assign for nullable fields, NotFound on miss, audit logged
- [x] 11. Implement `ClinicHoursQuery::clinicHours` — no auth, returns 7 rows ordered by day_of_week
- [x] 12. Implement `ClinicHoursMutation::updateClinicHours` — admin required, validates exactly 7 entries, parses "HH:MM", single transaction, returns updated rows

## Frontend

- [x] 13. Implement SettingsView single-card layout with sidebar nav (`row g-0`, `border-end`, `list-group-transparent`) matching Tabler settings pattern
- [x] 14. Implement Clinic Info tab with form (name, phone, email, website, about), dirty tracking, and Save button
- [x] 15. Implement Branches tab with table, Add Branch modal, Edit Branch modal, and active/inactive badge
- [x] 16. Implement Working Hours tab with 7-row table (day toggle, open_time, close_time inputs), client-side close>open validation
- [x] 17. Implement Commission Rates tab visible only for admin/owner users (content from commission store)
- [x] 18. Implement Account tab with avatar, profile form, dirty tracking
- [x] 19. Implement Security tab with password change form, strength indicator, 2FA toggle
- [x] 20. Clear all alert messages when switching tabs; reload data from server on tab switch (no stale state)

## Security & Validation

- [x] 21. Verify `clinicSettings` and `clinicHours` queries work without auth header
- [x] 22. Verify all mutations reject non-admin callers with Forbidden error
- [x] 23. Verify `updateClinicHours` rejects arrays with != 7 entries and invalid "HH:MM" format

## Testing

- [ ] 24. Write property test: `clinicSettings` always returns exactly one row with non-null name (P1: singleton invariant)
- [ ] 25. Write property test: `branches(activeOnly: true)` results are a subset of `branches(activeOnly: false)` and all have `is_active=true` (P2: filter invariant)

## Notes

- Tasks 1–23 are complete (retrospective)
- Tasks 24–25 are pending property-based tests
- Open: consider adding server-side close_time > open_time validation (currently frontend-only)
