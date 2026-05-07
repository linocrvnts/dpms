---
inclusion: manual
---

# Frontend Standards

Frontend implementation standards for Vue, state management, API access, forms, routing, and frontend behavior.

## Related Steering Files

- `#ui-standards.md` — Visual layout, reusable UI components, Tabler markup conventions
- `#tabler-1.4.0.md` — Tabler 1.4.0 deep patterns (modals, cards, skeletons, etc.)
- `#api-standards.md` — GraphQL API contract, pagination shape, error codes
- `#security-compliance.md` — Privacy, SPI handling, auth, compliance constraints
- `#testing-standards.md` and `#unit-testing.md` — Test expectations and patterns

---

## Vue Conventions

- **Composition API only**: Use `<script setup>` exclusively. No Options API.
- **No TypeScript**: Plain JavaScript throughout all `.vue` and `.js` files. No `.ts` files in the frontend.
- **Single-file components**: All components are `.vue` files with `<script setup>`, `<template>`, and optional `<style scoped>`.
- **Reactivity**: Use `ref()`, `computed()`, `watch()`, `watchEffect()` from Vue. Prefer `ref` over `reactive` for primitives and simple objects.
- **Props**: Define with `defineProps()`. Use object syntax with type/default/required for documentation.
- **Emits**: Define with `defineEmits()`. Always declare emitted events explicitly.
- **Expose**: Use `defineExpose()` only when parent components genuinely need access to child internals (rare).

---

## TypeScript Rules

TypeScript is **not used** in this project. Do not:
- Add `.ts` or `.tsx` files
- Add `lang="ts"` to `<script>` blocks
- Add type annotations, interfaces, or generics
- Install `@types/*` packages or TypeScript tooling

All type safety is enforced at the backend (Rust) level. The frontend relies on runtime validation and conventions.

---

## Component Boundaries

### Views (`views/`)

- One file per page/route: `PascalCaseView.vue`
- Views orchestrate layout, call store actions, and render domain components
- Views handle route params, navigation guards, and page-level state
- Views use `PageHeader` for the title area

### Domain Components (`components/{domain}/`)

- Encapsulate domain-specific UI (e.g., `TreatmentRecordModal.vue`, `DentalChartFields.vue`)
- Receive data via props, emit events for mutations
- May call store actions for self-contained workflows (e.g., modal save)

### UI Components (`components/ui/`)

- Reusable, domain-agnostic components: `AppModal`, `AppPagination`, `StatusBadge`, etc.
- Never contain business logic or store dependencies
- Configured entirely via props and slots

### Layout Components (`components/layout/`)

- App shell: `AppSidebar`, `AppFooter`
- Shared across all authenticated views

---

## Page-Level Rules

- Every view uses `PageHeader` for its title area
- Every data-fetching view handles three states: loading, empty, and populated
- Reload data from the server on route entry or tab switch — never serve stale local state
- Use `onMounted()` or route navigation guards to trigger initial data fetch
- Page-level error state: display alert with error message, allow retry

---

## Composables (`composables/`)

- File naming: `use{Name}.js` (e.g., `usePhoneInput.js`, `usePagination.js`, `useDropdown.js`)
- Composables encapsulate reusable reactive logic (not UI, not API calls)
- Return reactive refs and functions — no side effects on import
- Examples: form dirty tracking, phone number formatting, dropdown positioning, pagination math

---

## Pinia Store Rules

### Structure

- One store per domain: `stores/{domain}.js` (e.g., `stores/cashRegister.js`, `stores/payroll.js`)
- GraphQL query/mutation strings as module-level constants (SCREAMING_SNAKE_CASE)
- All API calls live in store actions — components never call `gql()` directly

### Store Responsibilities

- Own domain's GraphQL queries and mutations
- Manage loading state (`loading: ref(false)`)
- Manage error state (`error: ref(null)`)
- Expose data as reactive state (`items: ref([])`, `currentItem: ref(null)`)
- Expose actions for CRUD operations

### Store Pattern

```javascript
import { ref } from 'vue'
import { defineStore } from 'pinia'
import { gql } from '@/lib/gqlClient'

const ITEMS_QUERY = `query Items($filter: ItemFilter) { items(filter: $filter) { items total page pageSize } }`
const CREATE_MUTATION = `mutation CreateItem($input: CreateItemInput!) { createItem(input: $input) { id name } }`

export const useItemStore = defineStore('item', () => {
  const items = ref([])
  const total = ref(0)
  const loading = ref(false)
  const error = ref(null)

  async function fetchItems(filter = {}) {
    loading.value = true
    error.value = null
    try {
      const data = await gql(ITEMS_QUERY, { filter })
      items.value = data.items.items
      total.value = data.items.total
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  return { items, total, loading, error, fetchItems }
})
```

### Rules

- Stores are thin GraphQL wrappers — no business logic or computation
- Server computes all derived values (totals, aggregates) — stores just pass them through
- Never cache stale data across route navigations — refetch on entry
- Loading and error state must be managed per-action (not globally)

---

## API / Data Access Rules

- **Components must not call `gql()` directly.** All API calls go through Pinia store actions.
- **Stores are the service layer.** Each store owns its domain's GraphQL queries, mutations, loading state, and error handling.
- **Components handle presentation only**: rendering data from stores, capturing user input, and dispatching store actions.
- **Handle all states explicitly**: every data-fetching view must handle loading, empty, and error states.
- **Reload on navigation**: Reload data from the server on tab switch or route entry. Don't serve stale local state.

---

## GraphQL Client Rules

The project uses a custom minimal fetch-based client at `src/lib/gqlClient.js`:

```javascript
import { gql } from '@/lib/gqlClient'

const data = await gql(QUERY_STRING, { variables })
```

Rules:
- No Apollo, no urql — only the custom `gql()` client
- `gql()` sends `POST /graphql` with `Authorization: Bearer <token>` from `authStorage`
- On error, `gql()` throws an `Error` with `.code` and `.message` properties
- Stores catch errors and expose them via `error` ref
- Vite dev server proxies `/graphql`, `/auth/*`, `/health` to `VITE_API_URL`

---

## Form Handling

### Dirty Tracking

- Track form state against a snapshot of the original data
- Disable save button when `!isDirty` or `loading`
- Reset dirty state after successful save
- Warn on navigation away from unsaved changes (where appropriate)

### Pattern

```javascript
const original = ref(null)
const form = ref({ name: '', email: '' })

function loadItem(item) {
  original.value = JSON.parse(JSON.stringify(item))
  form.value = { ...item }
}

const isDirty = computed(() =>
  JSON.stringify(form.value) !== JSON.stringify(original.value)
)
```

### Money Display

- Prefix: `₱`
- Locale: `en-PH`
- Decimals: 2
- Null values: display `—` (em dash)
- Formatting is a display concern only — stores pass raw cents from the API

### Phone Numbers

- Format: `+63 9XX XXX XXXX`
- Use the `usePhoneInput` composable for formatting and validation

---

## Validation Rules

- **Client-side validation is advisory** — the backend is the source of truth
- Show inline validation for obvious errors (empty required fields, invalid email format)
- Use `is-invalid` class on inputs + `invalid-feedback` div for error messages (see `#ui-standards.md`)
- Server-side validation errors from `gql()` are displayed as alerts or inline feedback
- Never block form submission solely on client-side validation if the backend will validate anyway
- Required fields use the `required` class on `<label>` (adds red asterisk via CSS)

---

## Auth and Session Handling

### Token Storage

- JWT stored via `authStorage` (`src/lib/authStorage.js`)
- Token sent as `Authorization: Bearer <token>` header on every `gql()` call
- On logout: clear token, redirect to sign-in

### Session Expiry

- If `gql()` returns `UNAUTHORIZED` error code: clear token, redirect to sign-in
- No silent token refresh — user must re-authenticate after expiry (24h default)

### User State

- Auth store (`stores/auth.js`) holds current user info (id, name, role)
- Populated on app init from stored token claims
- Cleared on logout or session expiry

---

## Route Guards and Permissions

### Route Meta

```javascript
{
  path: '/staff',
  component: StaffView,
  meta: { requiresAuth: true, minRole: 'admin' }
}
```

### Guard Logic

- `requiresAuth: true` — redirect to sign-in if no token
- `minRole` — redirect to dashboard if user role is below minimum
- Role hierarchy for guards: `staff < dentist < admin < owner`

### Rules

- Route guards are a UX convenience — backend always re-validates permissions
- Never rely on frontend guards as a security boundary
- Admin-only routes: staff management, payroll, audit log, settings (daily rates)
- Owner-only routes: none currently (owner uses admin routes)

---

## Loading, Empty, and Error States

Every data-fetching view must handle all three states explicitly. See `#ui-standards.md` for the exact markup patterns.

### Loading

- Show spinner or skeleton while data is being fetched
- Use `v-if="loading"` to conditionally render loading state
- Disable interactive elements during loading

### Empty

- Show empty state when data fetch succeeds but returns zero items
- Use `v-if="!loading && items.length === 0"` pattern
- Include a contextual message and optional action (e.g., "Add your first item")

### Error

- Show alert with error message when `gql()` throws
- Allow retry (button or automatic on next navigation)
- Never show raw error objects to the user — display `error.message`

### State Priority

```
if (loading) → show loading
else if (error) → show error alert
else if (items.length === 0) → show empty state
else → show data
```

---

## Frontend Testing Expectations

Full testing standards are in `#testing-standards.md` and `#unit-testing.md`. Key expectations:

- **What to test**: Composables, utilities, and pure functions only
- **What NOT to test**: Vue components and views (no component tests)
- **Location**: Co-located as `*.test.js` next to the source file
- **Framework**: Vitest
- **Store tests**: Mock `gql()` via `vi.mock('@/lib/gqlClient')`, use `setActivePinia(createPinia())` in `beforeEach`
- **Coverage**: Test loading, error, success, and local state mutation for every store action
- **Run**: `cd frontend && npm test` (single run, no watch mode in CI)

---

## Anti-Patterns

**DO NOT:**
- Use Options API — always `<script setup>` Composition API
- Use TypeScript in `.vue` or `.js` files
- Call `gql()` directly from components — always go through store actions
- Put business logic or computation in stores — stores are thin GraphQL wrappers
- Cache data across route navigations without refetching
- Auto-dismiss alerts — user must close manually
- Rely on frontend route guards as a security boundary
- Create new reusable components when an existing one in `components/ui/` fits
- Override Tabler classes with local `<style scoped>` unless strictly necessary
- Use Apollo, urql, or any GraphQL client other than the custom `gql()` function
- Install TypeScript or `@types/*` packages
- Add `lang="ts"` to script blocks
- Show raw error objects to users — always display `.message`
- Serve stale local state — refetch on route entry or tab switch
