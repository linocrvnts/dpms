---
inclusion: manual
---

# Database Standards

PostgreSQL conventions, migration workflow, seeding, SQLx usage, and schema design rules.

---

## PostgreSQL Setup

- **Extensions**: `uuid-ossp`, `pgcrypto` (created in migration)
- **Connection pool**: max 5 connections, min 0, 5s acquire timeout, 60s idle timeout (tuned for Lambda)
- **App user**: `dental_app` with `CREATEDB` privilege (required for `sqlx::test`)
- **Dev workflow**: `./migrate.sh` runs migrations; `./seed.sh` seeds data (see Seeding below)

---

## Schema Conventions

### Primary Keys

All tables use UUID v4 primary keys:
```sql
id UUID PRIMARY KEY DEFAULT gen_random_uuid()
```

### Timestamps

Every table includes:
```sql
created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
```

All mutable tables have the `set_updated_at()` trigger:
```sql
CREATE TRIGGER trg_{table}_updated_at
    BEFORE UPDATE ON {table}
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
```

### Naming

| Element | Convention | Example |
|---------|-----------|---------|
| Tables | `snake_case`, plural | `treatment_records`, `staff_daily_rates` |
| Columns | `snake_case` | `first_name`, `total_cents`, `is_active` |
| Enums | `snake_case` type name | `appointment_status`, `invoice_status` |
| Enum values | `snake_case` | `'no_show'`, `'low_stock'`, `'paid_leave'` |
| Indexes | `idx_{table}_{column(s)}` | `idx_users_email`, `idx_appointments_date_branch` |
| Unique indexes | `idx_{table}_{column}_unique` or descriptive | `idx_users_invite_token_hash` |
| Triggers | `trg_{table}_{purpose}` | `trg_users_updated_at` |
| Foreign keys | Implicit (inline `REFERENCES`) | `patient_id UUID REFERENCES patients(id)` |
| Check constraints | Inline or named `chk_{table}_{rule}` | `CHECK (amount_cents > 0)` |

### Money

- Store as `BIGINT` cents — never `DECIMAL`, never floats
- Column suffix: `_cents` (e.g., `total_cents`, `amount_cents`, `balance_cents`)
- Server computes all derived monetary values (subtotals, line totals)
- Never trust client-submitted totals

### Soft Deletes

- Never hard-delete clinical or financial records
- Use `is_active BOOLEAN NOT NULL DEFAULT TRUE` for simple on/off
- Use `status` enum columns for lifecycle states (e.g., `invoice_status`)
- Use `deleted_at TIMESTAMPTZ` when deletion timestamp matters
- Index soft-delete columns: `CREATE INDEX idx_{table}_active ON {table} (is_active)`

### Custom Enums

Define PostgreSQL enums for fixed-set columns:
```sql
CREATE TYPE appointment_status AS ENUM ('pending', 'confirmed', 'completed', 'cancelled', 'no_show');
```

Use enums for: statuses, roles, categories, notification types, audit actions. Do not use enums for user-editable lists (use a lookup table instead).

### Boolean Columns

- Prefix with `is_` or `has_`: `is_active`, `is_open`, `has_insurance`
- Always `NOT NULL DEFAULT` (never nullable booleans)

### Text Columns

- Use `TEXT` (not `VARCHAR(n)`) — length validation belongs in the application layer
- Exception: fixed-format codes where DB-level enforcement is desired

---

## Indexing

### Required Indexes

- Every foreign key column (PostgreSQL does not auto-index FK columns)
- Columns used in `WHERE` clauses of paginated queries
- Columns used in `ORDER BY` for sorted listings
- Soft-delete/status columns used in filters

### Partial Indexes

Use partial indexes for sparse data:
```sql
CREATE UNIQUE INDEX idx_users_invite_token_hash
    ON users (invite_token_hash) WHERE invite_token_hash IS NOT NULL;
```

### Composite Indexes

For multi-column lookups, order columns by selectivity (most selective first):
```sql
CREATE INDEX idx_appointments_date_branch
    ON appointments (appointment_date, branch_id);
```

### Do Not Over-Index

- Do not index columns only used in rare admin queries
- Do not create redundant indexes (a composite index on `(a, b)` covers queries on `a` alone)

---

## Migration Rules

### Single Migration File

All schema changes go in the single migration file:
```
backend/migrations/20260419000001_initial_schema.sql
```

There are no incremental migration files. Every schema change modifies this file.

### Workflow

```bash
# After modifying the migration file:
./migrate.sh              # Runs sqlx migrate run
./seed.sh                 # Seeds required + dev data

# After modifying any sqlx query! / query_as! call:
cargo sqlx prepare --workspace   # Regenerates .sqlx/ offline cache
```

### Rules

- Run `./migrate.sh` after any schema change
- Run `cargo sqlx prepare --workspace` after any migration or query change
- The `.sqlx/` directory must be committed — CI and Lambda builds use `SQLX_OFFLINE=true`
- PRs that modify migrations or checked SQLx queries are incomplete if `.sqlx/` is not updated
- Never add separate migration files — modify the single file
- Drop+recreate is the dev workflow; production uses a different migration strategy (manual, versioned)

---

## Seeding

### Required Seed Data (Bootstrap)

Data the application requires to start without runtime errors:
- `clinic_settings` (singleton row, id=1)
- `clinic_hours` (7 rows, one per day)
- `branches` (at least one: "Main Branch" with well-known UUID)
- `petty_cash_fund` (global fund row)
- `consent_templates` + `consent_statements` (PDA Informed Consent v1.0)
- `privacy_notices` (patient-facing privacy notice v1.0)
- `processing_purposes` (RA 10173 §12 declared purposes)

### Dev Seed Data

Additional data for development/testing (created by `./seed.sh`):
- Owner account: `owner@clinic.local` / `ChangeMe123!`
- Sample patients, treatments, appointments, etc.

### Seeding Rules

- Required seed data is idempotent (uses `INSERT ... WHERE NOT EXISTS` or `ON CONFLICT DO NOTHING`)
- Dev seed data uses the Rust binary (`cargo run --bin seed`)
- Seed profiles: `full` (default), `minimal` (required data only)
- `./seed.sh --reset` truncates all tables and re-seeds (prompts for confirmation)
- Tests seed their own data via helpers (`seed_user`, `seed_patient`, etc.) — never depend on migration seed data

---

## SQLx Usage

### Compile-Time Checked Queries (Default)

Use `sqlx::query!` and `sqlx::query_as!` for all standard queries:
```rust
let row = sqlx::query_as!(Patient, "SELECT * FROM patients WHERE id = $1", id)
    .fetch_one(pool).await
    .map_err(AppError::Database).gql()?;
```

### Unchecked Queries (Exception)

Use `query_as_unchecked!` only when checked macros cannot represent the query safely:
- Custom PostgreSQL enums (sqlx can't type-check enum casts)
- Nullable columns from LEFT JOIN (type inference fails)
- Complex conditional expressions

Always document the reason:
```rust
// query_as_unchecked: LEFT JOIN makes all appointment columns nullable
let rows = sqlx::query_as_unchecked!(AppointmentWithPatient, r#"..."#, ...)
```

### DECIMAL Columns

Cast `DECIMAL` columns to `FLOAT8` in SQL to avoid sqlx type mismatch:
```sql
SELECT amount::FLOAT8 AS amount FROM ...
```

### Offline Cache

- The `.sqlx/` directory stores offline query metadata for CI/Lambda builds
- Regenerate after any query or migration change: `cargo sqlx prepare --workspace`
- CI and Lambda set `SQLX_OFFLINE=true` — they never connect to a live database
- The `.sqlx/` directory must be committed to version control

---

## Transactions

Multi-step writes must use explicit transactions:
```rust
let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

// ... multiple queries using &mut *tx ...

tx.commit().await.map_err(AppError::Database).gql()?;
```

Rules:
- Use transactions when a mutation touches multiple tables
- Use transactions for read-then-write patterns (prevent race conditions)
- Audit log entry is written after `tx.commit()` succeeds (not inside the transaction)
- Keep transactions short — do not hold them across external calls (S3, SES)

---

## Audit Log Table

The `audit_logs` table records all mutations and SPI access:

```sql
-- Columns: id, user_id, user_name, action, resource_type, resource_id, resource_name, details, created_at
```

- `action` uses the `audit_action` enum
- `details` is optional JSONB for additional context
- Retention: configurable via `clinic_settings.audit_retention_days` (default 2190 = 6 years)
- Purge: `purgeOldAuditLogs` mutation (admin only)
- Writes are non-fatal: `let _ = audit(...).await`

---

## Connection Pool (Lambda)

```
max_connections: 5
min_connections: 0
acquire_timeout: 5s
idle_timeout: 60s
```

- Lambda cold starts create the pool during init (eager connect)
- 5 connections is the ceiling — Lambda concurrency × 5 must not exceed RDS `max_connections`
- Idle timeout ensures connections are released between invocations

---

## Rules Summary

1. All PKs are UUID v4 with `gen_random_uuid()`
2. All timestamps are `TIMESTAMPTZ NOT NULL DEFAULT NOW()`
3. All mutable tables have `set_updated_at()` trigger
4. Money is `BIGINT` cents — never DECIMAL or float
5. Never hard-delete clinical or financial records
6. Single migration file — no incremental migrations
7. Run `cargo sqlx prepare --workspace` after any query/migration change
8. Commit the `.sqlx/` directory
9. Index all foreign key columns and filter/sort columns
10. Use explicit transactions for multi-table writes
11. Audit log writes are non-fatal and happen after commit
12. Tests seed their own data — never depend on migration seed data
