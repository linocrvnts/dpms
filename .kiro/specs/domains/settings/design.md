# Design — Settings

## Overview

Settings is the clinic onboarding entry point. After first login, the owner configures clinic identity, creates branches, and sets working hours. Three backend domains (`clinic`, `branches`, `clinic/hours`) serve a single frontend view using Tabler's single-card settings layout.

## Scope

**In scope:** Clinic info CRUD, branch CRUD, working hours CRUD, commission rates tab (UI only — logic in commission spec), account/security tabs (UI only — logic in auth-staff spec).

**Out of scope:** Notifications tab (placeholder), audit log viewer, patient-facing pages.

## Architecture

- Backend: three domain modules under `backend/src/domains/`
  - `clinic/` — `ClinicQuery`, `ClinicMutation` (single-row settings)
  - `clinic/hours.rs` — `ClinicHoursQuery`, `ClinicHoursMutation` (7-row schedule)
  - `branches/` — `BranchQuery`, `BranchMutation` (multi-row CRUD)
- Frontend: `views/SettingsView.vue` — single component, tab-switched content
  - Sidebar nav: `list-group list-group-transparent` inside `col-md-3 border-end`
  - Content: `col-md-9 d-flex flex-column` with `card-header` / `card-body` / `card-footer` per tab (no nested cards)
  - Tabs computed from role — commission rates tab hidden for non-admin
- Stores: `useBranchesStore` (Pinia), `useCommissionStore` (Pinia); clinic settings fetched inline via `gql()`

## Data Model

### `clinic_settings`
| Column | Type | Constraint | Notes |
|---|---|---|---|
| id | INT | PK, CHECK (id=1) | Single-row enforced |
| name | TEXT | NOT NULL, DEFAULT 'My Dental Clinic' | COALESCE on update — never null |
| email, phone, website, about | TEXT | nullable | Direct assignment on update — can be cleared to null |
| audit_retention_days | INT | NOT NULL, DEFAULT 2190 | 6 years HIPAA minimum |
| updated_at | TIMESTAMPTZ | trigger-managed | |

### `branches`
| Column | Type | Notes |
|---|---|---|
| id | UUID PK | gen_random_uuid() |
| name | TEXT NOT NULL | required on create |
| address, phone, email | TEXT nullable | direct assignment on update |
| is_active | BOOLEAN, DEFAULT true | soft delete only |
| created_at, updated_at | TIMESTAMPTZ | trigger-managed |

### `clinic_hours`
| Column | Type | Notes |
|---|---|---|
| day_of_week | SMALLINT PK | 0=Sunday … 6=Saturday, CHECK 0–6 |
| is_open | BOOLEAN, DEFAULT false | |
| open_time, close_time | TIME nullable | required when is_open=true (frontend-enforced) |
| updated_at | TIMESTAMPTZ | trigger-managed |

Pre-seeded: 7 rows (0–6) inserted by migration. Mutation updates only, never inserts.

## API Design

### Clinic Info
| Operation | Auth | Behavior |
|---|---|---|
| `clinicSettings` query | **None** | Returns single row (id=1) |
| `updateClinicSettings(input)` mutation | admin | COALESCE for `name`; direct assign for nullable fields; audit logged |

### Branches
| Operation | Auth | Behavior |
|---|---|---|
| `branches(activeOnly)` query | Any | Defaults `activeOnly=true`; ordered by `name` |
| `branch(id)` query | Any | NotFound on miss |
| `createBranch(input)` mutation | admin | Sets `is_active=true`; audit logged |
| `updateBranch(id, input)` mutation | admin | COALESCE for `name`, `is_active`; direct assign for nullable fields; NotFound on miss; audit logged |

### Working Hours
| Operation | Auth | Behavior |
|---|---|---|
| `clinicHours` query | **None** | Returns 7 rows ordered by day_of_week |
| `updateClinicHours(hours)` mutation | admin | Requires exactly 7 entries; parses "HH:MM"; single transaction; returns updated rows |

**Design decision:** `clinicSettings` and `clinicHours` queries require no auth. This allows potential public-facing pages (e.g. clinic website widget) to read hours and contact info. All mutations require admin.

## Validation Rules

- **Clinic name**: cannot be set to null (COALESCE preserves existing value if input.name is None)
- **Branch name**: required on create (NOT NULL constraint)
- **Hours count**: exactly 7 entries required; BadRequest otherwise
- **Time format**: "HH:MM" parsed via `NaiveTime::parse_from_str`; BadRequest on invalid format
- **Time logic**: close_time > open_time validated client-side only (frontend `saveHours` checks before submit)
- **Branch deactivation**: no cascade check — staff and appointments retain their `branch_id` reference

## Permissions / Authorization

| Action | Required Role |
|---|---|
| Read clinic settings, hours | None |
| Read branches | Any authenticated |
| Create/update branches | admin or owner |
| Update clinic settings | admin or owner |
| Update working hours | admin or owner |
| View commission rates tab | admin or owner (frontend-gated via `isAdmin` computed) |

## Error Handling

| Error | Trigger |
|---|---|
| `BadRequest` | Invalid time format; hours array != 7 entries |
| `NotFound` | Branch UUID not found on query or update |
| `Forbidden` | Non-admin calling any mutation |

All errors propagate via `AppError` → `.gql()?`. Audit log writes are non-fatal (failures silently ignored).

## Testing Strategy

### Unit / Integration Tests
- `clinicSettings` query returns data without auth header
- `updateClinicSettings` rejects non-admin caller
- `updateClinicSettings` preserves name when input.name is None
- `updateClinicSettings` clears email when input.email is explicitly null
- `createBranch` returns `is_active=true` by default
- `updateBranch` returns NotFound for random UUID
- `branches(activeOnly: true)` excludes inactive branches
- `branches(activeOnly: false)` includes all branches
- `updateClinicHours` rejects array of 5 entries with BadRequest
- `updateClinicHours` rejects "25:00" with BadRequest
- `updateClinicHours` commits all 7 updates atomically (transaction)
- Audit log entries exist after each mutation

### Correctness Properties
- **P1: Clinic settings singleton** — `clinicSettings` always returns exactly one row; `name` is never null
- **P2: Branch activeOnly filter** — all results from `branches(activeOnly: true)` have `is_active=true`; `branches(activeOnly: false)` is a superset
- **P3: Hours completeness** — `clinicHours` always returns exactly 7 rows with distinct `day_of_week` values 0–6

## Risks / Tradeoffs

- **No server-side close > open validation**: a day could be saved with close_time before open_time. Frontend prevents this but the backend does not enforce it.
- **No auth on clinicSettings/clinicHours queries**: clinic contact info and schedule are accessible to anyone who can reach the GraphQL endpoint. Acceptable if introspection is disabled in production.
- **Branch deactivation has no cascade warning**: deactivating a branch doesn't warn about or reassign linked staff/appointments.

## Open Questions

1. Should `clinicSettings` and `clinicHours` queries require authentication?
2. Should the backend validate close_time > open_time, or is frontend validation sufficient?
3. Should branch deactivation check for active staff or future appointments and warn?
4. Should working hours support per-branch schedules in the future?
