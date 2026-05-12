# Cervantiq — Backend

Rust AWS Lambda function serving a **GraphQL API** backed by **PostgreSQL**.

---

## Table of Contents

1. [Architecture](#architecture)
2. [Project Structure](#project-structure)
3. [Prerequisites](#prerequisites)
4. [Environment Variables](#environment-variables)
5. [Database Setup](#database-setup)
6. [Migrations](#migrations)
7. [Local Development](#local-development)
8. [Deployment](#deployment)
9. [GraphQL API Reference](#graphql-api-reference)
10. [Authentication](#authentication)
11. [Domain Reference](#domain-reference)
12. [Split Deployment](#split-deployment)
13. [Design Decisions](#design-decisions)

---

## Architecture

```
Client (Vue 3 frontend)
    │
    │  HTTPS  POST /graphql
    ▼
API Gateway (HTTP API)
    │
    ▼
AWS Lambda  (provided.al2023 · arm64)
    │
    │  main()  ← cold start: load config, connect pool, build schema
    │  handler() ← warm: parse JWT, execute GraphQL, return response
    ▼
async-graphql Schema
    ├── auth        → login · invite · change password · profile
    ├── patients    → CRUD · pagination · full-text search
    ├── appointments → CRUD · date / dentist / status filters
    ├── staff       → user profiles · specializations
    ├── treatments  → service catalog
    ├── billing     → invoices · line items · summary stats
    └── inventory   → stock items · adjustments · audit log
    │
    ▼
PostgreSQL  (via sqlx — compile-time checked queries)
```

### Cold start vs. warm invocation

| Phase | What happens |
|-------|-------------|
| **Cold start** | `main()` runs once: tracing init → config load → DB pool connect → schema build |
| **Warm invocation** | `handler()` runs: JWT parse → GraphQL execute → response. No reconnection. |

The `PgPool` and `Arc<Config>` are initialized once and shared across all warm invocations via `Arc` clones — O(1) pointer copies, not allocations.

---

## Project Structure

```
backend/
├── Cargo.toml                  # dependencies and release profile
├── deploy.sh                   # build + AWS Lambda deploy script
├── migrations/
│   ├── 20240419000001_initial_schema.sql   # tables, enums, indexes, triggers
│   └── 20240419000002_seed_data.sql        # admin user + sample data
└── src/
    ├── main.rs         # Lambda entry point, routing, GraphQL playground
    ├── config.rs       # environment variable loading
    ├── db.rs           # PgPool creation with Lambda-tuned settings
    ├── context.rs      # per-request AppContext, JWT helpers
    ├── error.rs        # AppError enum → GraphQL error with code extension
    ├── schema.rs       # MergedObject root query/mutation
    └── domains/
        ├── auth/           model · query · mutation · jwt
        ├── patients/       model · query · mutation
        ├── appointments/   model · query · mutation
        ├── staff/          model · query · mutation
        ├── treatments/     model · query · mutation
        ├── billing/        model · query · mutation
        └── inventory/      model · query · mutation
```

Each domain follows the same three-file pattern:

| File | Purpose |
|------|---------|
| `model.rs` | DB row structs (`FromRow`), GraphQL output types (`SimpleObject`), input types (`InputObject`), enums |
| `query.rs` | Read resolvers — fetching and filtering |
| `mutation.rs` | Write resolvers — create, update, delete |

---

## Prerequisites

| Tool | Version | Install |
|------|---------|---------|
| Rust | stable | `rustup update stable` |
| cargo-lambda | latest | `cargo install cargo-lambda` |
| sqlx-cli | latest | `cargo install sqlx-cli --no-default-features --features postgres` |
| AWS CLI | v2 | [Installation guide](https://docs.aws.amazon.com/cli/latest/userguide/install-cliv2.html) |
| Docker | any | For local PostgreSQL (optional) |

---

## Environment Variables

| Variable | Required | Default | Description |
|----------|----------|---------|-------------|
| `DATABASE_URL` | ✅ | — | Full PostgreSQL connection string |
| `JWT_SECRET` | ✅ | — | Secret key for signing JWTs. Use a long random string in production. |
| `JWT_EXPIRY_SECS` | — | `86400` | Token lifetime in seconds (default: 24 h) |
| `AUTH_COOKIE_MODE` | — | `false` | Set `true` in production. Moves the JWT from the response body into an `HttpOnly` cookie. |
| `CORS_ORIGIN` | — | `*` | Allowed CORS origin. **Must be set explicitly in cookie mode** — browsers reject credentialed requests to `*`. Example: `https://app.gcdentalcare.ph` |
| `ENABLED_DOMAINS` | — | *(all)* | Comma-separated list of active domains. Empty = monolithic mode. |

### `DATABASE_URL` format

```
postgres://<user>:<password>@<host>:<port>/<database>
```

Example:
```
postgres://dental_app:s3cr3t@10.0.1.5:5432/dental
```

> **Note:** The database itself must already exist before the Lambda starts.
> See [Database Setup](#database-setup) below.

---

## Auth Modes

The backend and frontend both support two token storage strategies, controlled by a single flag each.

### Local development — `localStorage`

| Layer | Setting | Behaviour |
|-------|---------|-----------|
| Backend | `AUTH_COOKIE_MODE=false` (default) | Returns `{ token, user }` in the GraphQL body |
| Frontend | `VITE_AUTH_MODE=local` (`.env.development`) | Stores token in `localStorage`, sends `Authorization: Bearer` header |

### Production — `HttpOnly` cookie

| Layer | Setting | Behaviour |
|-------|---------|-----------|
| Backend | `AUTH_COOKIE_MODE=true` | Intercepts the login response, moves the token into `Set-Cookie: token=...; HttpOnly; Secure; SameSite=Strict`, blanks it in the JSON body |
| Frontend | `VITE_AUTH_MODE=cookie` (`.env.production`) | Never reads or stores the token — browser attaches the cookie automatically |

**Why this is secure in production:**
- `HttpOnly` — JavaScript cannot read the cookie. XSS cannot steal the token.
- `Secure` — only sent over HTTPS.
- `SameSite=Strict` — not sent on cross-site requests, neutralising CSRF.
- `CORS_ORIGIN` must be set to your exact CloudFront URL — browsers block credentialed requests to `*`.

**Logout in cookie mode:**
The frontend calls `POST /auth/logout`. The backend responds with `Set-Cookie: token=; Max-Age=0` which instructs the browser to delete the cookie immediately.

```js
// frontend — logout in cookie mode
async function logout() {
  await fetch(`${import.meta.env.VITE_API_URL}/auth/logout`, {
    method: 'POST',
    credentials: 'include',   // required for cookies
  })
  auth.logout()               // clears the user profile from sessionStorage
  router.push({ name: 'sign-in' })
}
```

---

## Database Setup

Database *creation* is infrastructure work — done once when provisioning the environment, not by the application. The application only connects to an existing database and runs migrations.

### Option A — Local Docker (development)

```bash
docker run -d \
  --name dental-db \
  -e POSTGRES_DB=dental \
  -e POSTGRES_USER=dental_app \
  -e POSTGRES_PASSWORD=dental \
  -p 5432:5432 \
  postgres:16-alpine
```

### Option B — AWS RDS / Aurora (production)

Provision via Terraform, CDK, or the AWS Console. After the instance is ready, connect as the master user and run:

```sql
-- Connect as master user (e.g. postgres)
CREATE DATABASE dental;
CREATE USER dental_app WITH PASSWORD 'your-strong-password';
GRANT ALL PRIVILEGES ON DATABASE dental TO dental_app;

\c dental
GRANT ALL ON SCHEMA public TO dental_app;
```

Store the credentials in AWS Secrets Manager or Parameter Store, then pass them to the Lambda as `DATABASE_URL`.

> The Lambda must be in the same VPC as the RDS instance, with a security group rule allowing port 5432 inbound from the Lambda's security group.

---

## Migrations

Migrations are plain SQL files managed by **sqlx-cli**. They live in `backend/migrations/` and are named with a timestamp prefix that sqlx generates automatically.

### Run migrations

```bash
# From the backend/ directory
export DATABASE_URL="postgres://dental_app:dental@localhost:5432/dental"
sqlx migrate run
```

sqlx tracks applied migrations in a `_sqlx_migrations` table it creates automatically. Running the command again is safe — already-applied migrations are skipped.

### Create a new migration

```bash
sqlx migrate add <description>
# e.g.
sqlx migrate add add_patient_notes_column
```

This creates `migrations/<timestamp>_add_patient_notes_column.sql`. Write your SQL in that file, then run `sqlx migrate run`.

### Revert (down migrations)

sqlx supports reversible migrations with paired `.up.sql` / `.down.sql` files:

```bash
sqlx migrate add --reversible add_patient_notes_column
# creates:
#   migrations/<timestamp>_add_patient_notes_column.up.sql
#   migrations/<timestamp>_add_patient_notes_column.down.sql

sqlx migrate revert   # rolls back the last applied migration
```

### Seed data

`20240419000002_seed_data.sql` inserts:
- One owner account: `owner@clinic.local` / `ChangeMe123!` — **replace with real owner details before production**
- Six sample treatments
- Five sample inventory items

> **Change the admin password immediately after first login in any non-local environment.**

---

## Local Development

There are two ways to run the backend locally. The dev server is simpler and recommended for day-to-day work.

### Option A — Dev server (recommended)

A plain Axum HTTP server. No AWS tooling required. Reads `.env` automatically.

#### 1. Start PostgreSQL

```bash
docker run -d \
  --name dental-db \
  -e POSTGRES_DB=dental \
  -e POSTGRES_USER=dental_app \
  -e POSTGRES_PASSWORD=dental \
  -p 5432:5432 \
  postgres:16-alpine
```

#### 2. Configure `.env`

A `.env` file is already provided in `backend/`. Edit it if needed:

```
DATABASE_URL=postgres://dental_app:dental@localhost:5432/dental
JWT_SECRET=local-dev-secret-change-in-production
PORT=8080
```

#### 3. Run migrations

```bash
cd backend
sqlx migrate run
```

#### 4. Start the server

```bash
cd backend
cargo run --bin server
```

The `local-server` feature is on by default, so this just works. The Lambda deploy script passes `--no-default-features` so `axum`, `tower-http`, and `async-graphql-axum` are never compiled into the production binary.

The server starts at **http://localhost:8080**.

| Endpoint | Description |
|----------|-------------|
| `GET  /graphql` | GraphiQL playground (open in browser) |
| `POST /graphql` | GraphQL API |
| `GET  /health`  | Health check |
| `POST /auth/logout` | Clear session |

#### 5. Open GraphiQL

Navigate to **http://localhost:8080/graphql** in your browser. Full autocomplete, schema explorer, and query history included.

---

### Option B — Lambda emulator (cargo-lambda)

Use this when you need to test the exact Lambda event format (API Gateway payloads, cookie handling, etc.).

Requires `cargo install cargo-lambda`.

```bash
cd backend
cargo lambda watch
```

The function is available at:
```
http://localhost:9000/lambda-url/dental-backend/
```

> `cargo lambda watch` does not read `.env` files. Export variables in your shell first:
> ```bash
> export DATABASE_URL="postgres://dental_app:dental@localhost:5432/dental"
> export JWT_SECRET="local-dev-secret"
> cargo lambda watch
> ```

---

## Deployment

Edit `deploy.sh` and fill in your AWS account values:

```bash
IAM_ROLE="arn:aws:iam::YOUR_ACCOUNT_ID:role/dental-lambda-role"
SUBNET_IDS="subnet-xxxxxxxxxxxxxxxxx,subnet-yyyyyyyyyyyyyyyyy"
SECURITY_GROUP_IDS="sg-xxxxxxxxxxxxxxxxx"
```

The IAM role needs:
- `AWSLambdaBasicExecutionRole`
- `AWSLambdaVPCAccessExecutionRole`

### Deploy (monolithic — all domains)

```bash
cd backend
DATABASE_URL="postgres://..." JWT_SECRET="..." ./deploy.sh
```

### Deploy with migrations

```bash
cd backend
RUN_MIGRATIONS=true DATABASE_URL="postgres://..." JWT_SECRET="..." ./deploy.sh
```

### Deploy to a specific region

```bash
REGION=ap-southeast-1 DATABASE_URL="..." JWT_SECRET="..." ./deploy.sh
```

### What the script does

1. `cargo lambda build --release --arm64` — compiles to a stripped arm64 binary
2. Zips the `bootstrap` binary
3. Creates or updates the Lambda function
4. Applies environment variables and VPC config
5. Optionally runs `sqlx migrate run` if `RUN_MIGRATIONS=true`

---

## GraphQL API Reference

All requests go to `POST /graphql` with `Content-Type: application/json`.

Request body:
```json
{
  "query": "...",
  "variables": { }
}
```

Authenticated requests require the header:
```
Authorization: Bearer <token>
```

### Health check

```
GET /health
```
Returns `{"status":"ok"}` — no auth required. Use this for load balancer health checks.

### GraphQL playground

```
GET /graphql
```
Opens GraphiQL in the browser — useful during development.

---

## Authentication

### Login

```graphql
mutation Login($input: LoginInput!) {
  login(input: $input) {
    token
    user {
      id
      firstName
      lastName
      email
      role
    }
  }
}
```

Variables:
```json
{
  "input": {
    "email": "owner@clinic.local",
    "password": "ChangeMe123!"
  }
}
```

The returned `token` is a JWT. Pass it as `Authorization: Bearer <token>` on all subsequent requests.

### Get current user

```graphql
query {
  me {
    id firstName lastName email role isActive createdAt
  }
}
```

### Invite a new user (admin only)

```graphql
mutation {
  inviteUser(input: {
    firstName: "James"
    lastName: "Chen"
    email: "j.chen@clinic.com"
    role: "dentist"
    tempPassword: "Temp1234!"
  }) {
    id email role
  }
}
```

### Change password

```graphql
mutation {
  changePassword(input: {
    currentPassword: "ChangeMe123!"
    newPassword: "NewSecure456!"
  })
}
```

### Update profile

```graphql
mutation {
  updateProfile(input: {
    firstName: "Maria"
    lastName: "Santos"
  }) {
    id firstName lastName email
  }
}
```

### Roles

| Role | Access |
|------|--------|
| `admin` | Full access to all mutations and queries |
| `dentist` | Read/write own appointments, read patients and treatments |
| `staff` | Read/write appointments and patients, read treatments |

---

## Domain Reference

### Patients

**Query — list with filters**
```graphql
query {
  patients(filter: {
    search: "john"
    status: ACTIVE
    page: 1
    pageSize: 20
  }) {
    total
    page
    pageSize
    items {
      id firstName lastName email phone
      dateOfBirth gender status
      lastVisit: updatedAt
    }
  }
}
```

**Query — single patient**
```graphql
query {
  patient(id: "uuid") {
    id firstName lastName email phone
    dateOfBirth gender address
    emergencyContactName emergencyContactPhone
    allergies medicalNotes status
    createdAt updatedAt
  }
}
```

**Mutation — create**
```graphql
mutation {
  createPatient(input: {
    firstName: "John"
    lastName: "Doe"
    email: "john.doe@email.com"
    phone: "+1 555 123 4567"
    dateOfBirth: "1985-03-15"
    gender: MALE
  }) {
    id status createdAt
  }
}
```

**Mutation — update**
```graphql
mutation {
  updatePatient(id: "uuid", input: {
    phone: "+1 555 999 0000"
    status: INACTIVE
  }) {
    id phone status updatedAt
  }
}
```

**Mutation — archive (admin only)**
```graphql
mutation {
  archivePatient(id: "uuid")
}
```

Patient status values: `ACTIVE` · `INACTIVE` · `ARCHIVED`

---

### Appointments

**Query — list with filters**
```graphql
query {
  appointments(filter: {
    date: "2026-05-01"
    dentistId: "uuid"
    status: CONFIRMED
    page: 1
    pageSize: 50
  }) {
    total
    items {
      id date startTime durationMinutes status
      patientName dentistName treatmentName notes
    }
  }
}
```

**Mutation — create**
```graphql
mutation {
  createAppointment(input: {
    patientId: "uuid"
    dentistId: "uuid"
    treatmentId: "uuid"
    date: "2026-05-01"
    startTime: "09:00:00"
    durationMinutes: 45
    notes: "First visit"
  }) {
    id status patientName dentistName
  }
}
```

**Mutation — update status**
```graphql
mutation {
  updateAppointment(id: "uuid", input: {
    status: CONFIRMED
  }) {
    id status updatedAt
  }
}
```

**Mutation — cancel**
```graphql
mutation {
  cancelAppointment(id: "uuid")
}
```

Appointment status values: `PENDING` · `CONFIRMED` · `COMPLETED` · `CANCELLED` · `NO_SHOW`

---

### Staff

**Query — list all active staff**
```graphql
query {
  staff {
    id firstName lastName email role
    specialization phone bio yearsExperience
    isActive createdAt
  }
}
```

**Mutation — update profile (admin only)**
```graphql
mutation {
  updateStaff(id: "uuid", input: {
    specialization: "Endodontics"
    phone: "+1 555 000 1234"
    bio: "Specialist in root canal therapy."
    yearsExperience: 8
  }) {
    id specialization yearsExperience
  }
}
```

---

### Treatments

**Query — list active treatments**
```graphql
query {
  treatments(activeOnly: true) {
    id name category description
    durationMinutes basePriceCents insuranceCoverage
    isActive
  }
}
```

**Mutation — create (admin only)**
```graphql
mutation {
  createTreatment(input: {
    name: "Dental Sealant"
    category: "Preventive"
    description: "Protective coating applied to molars."
    durationMinutes: 30
    basePriceCents: 6000
    insuranceCoverage: FULLY_COVERED
  }) {
    id name basePriceCents
  }
}
```

Insurance coverage values: `FULLY_COVERED` · `PARTIALLY_COVERED` · `NOT_COVERED`

---

### Billing

**Query — list invoices**
```graphql
query {
  invoices(filter: {
    status: PENDING
    dateFrom: "2026-04-01"
    dateTo: "2026-04-30"
    page: 1
    pageSize: 20
  }) {
    total
    items {
      id invoiceNumber patientName
      subtotalCents discountCents taxCents totalCents
      status dueDate paidAt createdAt
    }
  }
}
```

**Query — billing summary**
```graphql
query {
  billingSummary(year: 2026, month: 4) {
    totalBilledCents
    totalCollectedCents
    totalOutstandingCents
  }
}
```

**Mutation — create invoice**
```graphql
mutation {
  createInvoice(input: {
    patientId: "uuid"
    appointmentId: "uuid"
    lines: [
      { treatmentId: "uuid", quantity: 1, unitPriceCents: 12000 }
    ]
    discountCents: 0
    taxCents: 0
    dueDate: "2026-05-18"
  }) {
    id invoiceNumber totalCents status
  }
}
```

**Mutation — mark paid**
```graphql
mutation {
  markInvoicePaid(id: "uuid") {
    id status paidAt
  }
}
```

**Mutation — cancel (admin only)**
```graphql
mutation {
  cancelInvoice(id: "uuid")
}
```

Invoice status values: `DRAFT` · `PENDING` · `PAID` · `OVERDUE` · `CANCELLED`

> Money fields are in **cents** (integer). `$120.00` = `12000`. Divide by 100 for display.

---

### Inventory

**Query — list items**
```graphql
query {
  inventory(filter: {
    category: "PPE"
    lowStockOnly: true
    page: 1
    pageSize: 20
  }) {
    total
    items {
      id name category unit
      stockQuantity minStockQuantity unitCostCents
      stockStatus supplier
    }
  }
}
```

**Mutation — create item (admin only)**
```graphql
mutation {
  createInventoryItem(input: {
    name: "Nitrile Gloves"
    category: "PPE"
    unit: "Box of 100"
    stockQuantity: 20
    minStockQuantity: 10
    unitCostCents: 1500
    supplier: "MedSupply Co."
  }) {
    id stockStatus
  }
}
```

**Mutation — adjust stock**
```graphql
# Restock: positive delta
mutation {
  adjustStock(id: "uuid", input: {
    delta: 50
    reason: "Monthly reorder received"
  }) {
    id stockQuantity stockStatus
  }
}

# Consume: negative delta
mutation {
  adjustStock(id: "uuid", input: {
    delta: -5
    reason: "Used in procedures"
  }) {
    id stockQuantity stockStatus
  }
}
```

Stock status values: `IN_STOCK` · `LOW_STOCK` · `OUT_OF_STOCK`

---

## Split Deployment

The same binary can be deployed as multiple smaller Lambda functions by setting `ENABLED_DOMAINS`. Each function only exposes the GraphQL roots for its listed domains.

| Function name | `ENABLED_DOMAINS` | Purpose |
|---------------|-------------------|---------|
| `cervantiq-backend` | *(empty)* | Monolithic — all domains |
| `cervantiq-auth` | `auth` | Authentication only |
| `cervantiq-patients` | `patients` | Patient management |
| `cervantiq-appointments` | `appointments` | Scheduling |
| `cervantiq-billing` | `billing,treatments` | Billing + treatment catalog |
| `cervantiq-inventory` | `inventory` | Stock management |

Example — deploy auth-only function:

```bash
FUNCTION_NAME=cervantiq-auth \
ENABLED_DOMAINS=auth \
DATABASE_URL="..." \
JWT_SECRET="..." \
./deploy.sh
```

All functions share the same `DATABASE_URL` and `JWT_SECRET`. Each gets its own API Gateway route.

---

## Design Decisions

### Money as integer cents

All monetary values are stored as `BIGINT` cents in PostgreSQL and exposed as `Int` in GraphQL. `$120.00` is stored as `12000`. This avoids floating-point rounding errors entirely. Divide by 100 in the frontend for display.

### Soft deletes

Records are never hard-deleted:
- Patients: set `status = 'archived'`
- Invoices: set `status = 'cancelled'`

This preserves referential integrity and audit history.

### Partial updates with COALESCE

Every `UPDATE` query uses `COALESCE($n, column)` — only fields you include in the input are changed. You never need to send the full object to update one field.

### PostgreSQL native enums

Status fields use PostgreSQL `ENUM` types (`patient_status`, `appointment_status`, etc.) rather than plain text. This gives database-level constraint enforcement — invalid values are rejected before they reach application code.

### UUID primary keys

All tables use `UUID` primary keys generated with `gen_random_uuid()`. This is safe for distributed inserts, avoids sequential ID enumeration in URLs, and works cleanly with the frontend's optimistic UI patterns.

### Connection pool sizing

The pool is configured with `max_connections = 5` per Lambda instance. Lambda processes one request at a time per instance, so a large pool would waste RDS connections at scale. If you use RDS Proxy (recommended for production), you can raise this.

### Arc-wrapped shared state

`Config` and `PgPool` are both wrapped in `Arc` and cloned into each invocation closure. `PgPool` is internally `Arc<SharedPool>` — cloning it is a reference-count increment, not a new connection. `Arc<Config>` avoids re-allocating the config strings on every request.

### `updated_at` trigger

A single PL/pgSQL function `set_updated_at()` is applied to all tables via a loop in the migration. No per-table boilerplate, and the timestamp is always set by the database — not the application — so it's accurate even if a row is updated directly via SQL.

### Audit log for inventory

Every stock change (restock or consumption) is recorded in `stock_adjustments` with the delta, reason, and the user who made the change. This gives a full history for compliance and discrepancy investigation.
