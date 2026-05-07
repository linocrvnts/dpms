# Engineering Rules

## Backend Rules

- Every domain follows the 4-file pattern: `mod.rs`, `model.rs`, `query.rs`, `mutation.rs`.
- Register new domains in `domains/mod.rs` and wire into `schema.rs` QueryRoot/MutationRoot.
- All resolvers return `AppResult<T>`. Chain sqlx errors as `.map_err(AppError::Database).gql()?`.
- PHI resolvers must use `require_auth_checked(pool)`, not `require_auth()`.
- Every mutation must call `audit()` after successful commit.
- Every PHI read must call `audit()` with action `"accessed"`.
- Store money as `BIGINT` cents. Never use DECIMAL or floats for money.
- Compute monetary totals server-side. Never trust client-submitted totals.
- Use `sqlx::query!`/`query_as!` by default for compile-time checked SQL.
- `query_as_unchecked!` may only be used for custom enums, nullable joins, or cases where checked macros cannot represent the query safely. Document the reason in a comment above the call.
- After adding or modifying any `query!`/`query_as!` call or migration, run `cargo sqlx prepare --workspace` to regenerate the offline cache.
- The `.sqlx/` directory must be committed. CI and Lambda packaging builds set `SQLX_OFFLINE=true` and must not require `DATABASE_URL` or access to a live database.
- PRs that modify migrations or checked SQLx queries are incomplete if the `.sqlx/` cache is not updated.
- Cast DECIMAL columns in SQL: `column::FLOAT8 AS column`.
- Never hard-delete clinical or financial records. Use soft delete columns.
- All schema changes go in the single migration file. Run `./migrate.sh` after changes, then run `cargo sqlx prepare --workspace` to update the offline cache.
- Multi-step writes must use explicit transactions (`pool.begin()` / `tx.commit()`).
- Never expose `password_hash`, `invite_token`, or `invite_expires_at` in GraphQL output types.
- Enforce authorization in backend resolvers, not only frontend route guards.

## Frontend Rules

- Use `<script setup>` Composition API exclusively. No Options API.
- Views: `PascalCaseView.vue` in `views/`. Components: `PascalCase.vue` in `components/{domain}/` or `components/ui/`.
- Stores: `camelCase.js` in `stores/`. One Pinia store per domain.
- Use the existing `gql()` client from `lib/gqlClient.js`. No Apollo, no urql.
- No TypeScript. Plain JavaScript throughout.
- Display money with `₱` prefix using `en-PH` locale, 2 decimal places. Show `—` for null.
- Alerts are never auto-dismissed. User must close manually.
- Disable save buttons when `!isDirty` or loading.
- Reload data from server on tab switch. No stale local state.

## API Rules

- Paginated queries return `{ items, total, page, pageSize }`. Default page 1, pageSize 20, max 100.
- Filter fields are all `Option`. `None` means no filter.
- Mutations return the full object after write, re-fetched with JOINs.
- Delete operations return `bool`.
- Use `InputObject` for mutation inputs, `{Domain}Filter` for query filters, `{Domain}Page` for paginated results.

## Testing Rules

- Run `cargo check` after every backend change.
- Run `npm run build` after every frontend change.
- Verify new resolvers return correct error codes: `NOT_FOUND`, `UNAUTHORIZED`, `FORBIDDEN`, `BAD_REQUEST`.
- Validate audit log entries are written for new mutations and PHI reads.

## Terraform Rules

- Terraform is treated as static code — generate, modify, and review `.tf` files only.
- Do NOT run `terraform init`, `terraform validate`, `terraform plan`, or `terraform apply`.
- Do NOT generate Makefiles, scripts, or hooks that auto-execute Terraform commands.
- All Terraform execution is performed manually by engineers or through approved CI/CD pipelines.
