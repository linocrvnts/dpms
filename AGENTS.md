# Agent Instructions

## Project Context

GC Dental System — dental clinic management for Philippine practices. See `.kiro/steering/project.md` for full orientation (stack, domains, commands, business rules).

## Steering Files

All implementation standards live in `.kiro/steering/`. Consult them before writing code:

| File | Covers |
|------|--------|
| `project.md` | Quick reference, domain map, essential commands |
| `product.md` | Product goals, roles, workflows, business context |
| `tech.md` | Full technology stack and architecture |
| `structure.md` | Folder structure, naming conventions, Terraform layout |
| `api-standards.md` | GraphQL/API contract, pagination, error codes |
| `backend-standards.md` | Resolver patterns, auth, audit, transactions, error handling |
| `frontend-standards.md` | Vue, stores, forms, routing, frontend behavior |
| `ui-standards.md` | General UI/visual standards, shared components |
| `tabler-1.4.0.md` | Tabler-specific UI patterns |
| `security-compliance.md` | RA 10173, HIPAA safeguards, security rules |
| `database.md` | PostgreSQL, SQLx, migrations, seeds, money, soft deletes |
| `testing-standards.md` | Testing requirements and expectations |
| `unit-testing.md` | Unit test patterns and helpers |

## Non-Negotiable Rules

These rules must never be violated regardless of context:

1. Never expose secrets, passwords, tokens, JWT secrets, API keys, invite tokens, or database credentials in code, logs, or API responses.
2. Never log sensitive patient data (SPI/PHI), passwords, tokens, or raw credentials.
3. Never hard-delete clinical or financial records. Use soft deletes only.
4. Enforce authorization in backend resolvers, not only in frontend route guards.
5. Use `require_auth_checked(pool)` for all patient/SPI data access — not the deprecated sync `require_auth()`.
6. Audit all sensitive data access (`"accessed"`) and all successful mutations.
7. Never trust client-submitted monetary totals — compute totals server-side.
8. Keep `.sqlx/` updated after any SQLx query or migration change (`cargo sqlx prepare --workspace`).
9. Do not run Terraform commands (`init`, `validate`, `plan`, `apply`) — execution is manual or pipeline-driven.

## Verification Commands

Run these before claiming work is complete:

```bash
cargo check                         # Backend compiles
npm run build                       # Frontend builds
cargo sqlx prepare --workspace      # .sqlx/ cache is current (after query/migration changes)
```

For test expectations, see `.kiro/steering/testing-standards.md`.

## When Unsure

- Prefer existing patterns in the codebase over introducing new ones.
- Check the relevant steering file before making architectural decisions.
- Avoid destructive rewrites — prefer incremental, targeted changes.
- If a steering file conflicts with another, workspace-level `.kiro/steering/` files take precedence.
