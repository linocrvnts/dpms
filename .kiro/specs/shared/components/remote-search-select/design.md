# Remote Search Select — Component Specification

## 1. Overview

### Purpose

A reusable, domain-agnostic select component that fetches options from a remote API based on user input. It replaces static `<select>` dropdowns and preloaded option lists in scenarios where the dataset is too large to load upfront (thousands to tens of thousands of records).

### When to use

- The option set exceeds ~100 records
- Options must be searched by name or other text fields
- The full dataset cannot be loaded into the browser in a single request
- The select needs to work in both create (empty) and edit (pre-selected value) modes

### When NOT to use

- The option set is small and static (e.g., status enums, days of the week)
- The option set is already loaded as part of the page's reference data (e.g., 5 branches)
- Multi-select is required (this spec covers single-select only)

### Key capabilities

- Server-side text search with debounced input
- Paginated results with infinite scroll ("load more")
- Single item selection with `v-model` binding
- Initial value hydration from an ID (edit mode)
- Configurable label/value field mapping
- Loading, empty, error, and disabled states
- Keyboard navigation and ARIA compliance
- Tabler-compatible styling (no Tabler JS dependencies)

---

## 2. Functional Requirements

### FR-1: Search input with debounce

The component renders a text input. As the user types, the component waits for a configurable debounce period (default 300ms) before issuing a search request. Typing resets the debounce timer. A minimum character threshold (default 2) must be met before the first request fires. Below the threshold, the dropdown shows a prompt message.

### FR-2: Server-side filtering

Search requests are sent to a configurable API endpoint with the user's query as a parameter. The component does not perform client-side filtering — all filtering is server-side. The API returns a list of matching items.

### FR-3: Pagination support

The API returns paginated results. The component tracks the current page and total/hasMore metadata. When the user scrolls to the bottom of the dropdown or clicks "Load more", the next page is fetched and appended to the existing results. Page size is configurable (default 20).

### FR-4: Infinite scroll or "load more"

The dropdown list supports either:
- **Infinite scroll**: automatically fetches the next page when the user scrolls near the bottom of the list (preferred)
- **"Load more" button**: a fallback rendered at the bottom of the list when more pages exist

The implementation should use infinite scroll with the button as a fallback for accessibility.

### FR-5: Single item selection

Clicking an item in the dropdown (or pressing Enter on a focused item) selects it. The dropdown closes. The input displays the selected item's label. The component emits the selected item's value (typically a UUID) via `update:modelValue`.

### FR-6: Clear selection

When the field is optional, a clear button (×) appears next to the selected label. Clicking it resets `modelValue` to `null`, clears the display, and emits `update:modelValue` with `null`.

### FR-7: Initial value hydration

When `modelValue` is set on mount (edit mode), the component must display the correct label. Since the component doesn't have the full option list, it fetches the single entity by ID from a dedicated endpoint and displays its label. This fetch happens once on mount (or when `modelValue` changes externally). While fetching, the input shows a loading indicator.

### FR-8: Configurable label/value mapping

The component accepts props to map API response fields to display label and selection value:
- `valueField`: the field used as the selection value (default `"id"`)
- `labelField`: the field used as the display label (default `"name"`)
- `labelFn`: an optional function `(item) => string` for computed labels (e.g., `"firstName lastName"`)

When `labelFn` is provided, it takes precedence over `labelField`.

### FR-9: Loading, empty, and error states

- **Loading**: a spinner is shown inside the dropdown while a search request is in flight
- **Empty**: "No results found" message when the search returns zero items
- **Error**: an inline error message inside the dropdown when the API request fails, with a "Retry" link
- **Prompt**: "Type at least N characters to search" when below the minimum threshold

### FR-10: Disabled and validation states

- `disabled` prop prevents interaction and applies Tabler's disabled styling
- `error` prop (string) displays validation feedback below the input using Tabler's `is-invalid` + `invalid-feedback` pattern
- The component does not perform its own validation — the parent form owns validation logic

### FR-11: Keyboard navigation

- **Arrow Down / Arrow Up**: move focus through dropdown items
- **Enter**: select the focused item
- **Escape**: close the dropdown without selecting
- **Tab**: close the dropdown and move focus to the next form element
- The focused item is visually highlighted

---

## 3. Non-Functional Requirements

### NFR-1: Large dataset efficiency

The component must handle datasets of 10,000+ records without loading them all into the browser. Only the current page of results is held in memory. Selecting an item stores only its value and label, not the full option list.

### NFR-2: Minimal API calls

- Debounce prevents requests on every keystroke
- Identical consecutive queries are not re-fetched (simple dedup, not a full cache)
- Pagination requests are additive (append, not replace)
- Hydration fetches happen once per `modelValue` change, not on every render

### NFR-3: Reusability

The component has zero domain knowledge. It does not import domain stores, domain types, or domain-specific API functions. All domain-specific behavior is configured via props.

### NFR-4: Accessibility

- The input has `role="combobox"` with `aria-expanded`, `aria-controls`, `aria-activedescendant`
- The dropdown list has `role="listbox"`
- Each option has `role="option"` with `aria-selected`
- Screen readers announce the number of results after a search completes (via `aria-live` region)

### NFR-5: Vue + TypeScript patterns

- `<script setup lang="ts">` with typed props, emits, and internal state
- Composable extraction for search/pagination logic (`useRemoteSearch`)
- No Options API, no mixins, no global state

### NFR-6: Tabler-compatible styling

- Uses Tabler CSS classes (`form-control`, `form-select`, `dropdown-menu`, `dropdown-item`, `spinner-border`, `is-invalid`, `invalid-feedback`)
- Does not depend on Tabler JavaScript or jQuery
- Visually consistent with native Tabler form elements

---

## 4. Component API Design (Vue)

### Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `modelValue` | `string \| null` | `null` | The selected value (typically a UUID). Supports `v-model`. |
| `searchFn` | `(query: string, page: number, pageSize: number) => Promise<SearchResult>` | **required** | Function that performs the search API call. |
| `fetchFn` | `(id: string) => Promise<OptionItem \| null>` | `undefined` | Function that fetches a single item by ID for hydration. Required if edit mode is needed. |
| `labelField` | `string` | `"name"` | Field name on the option object to use as the display label. |
| `valueField` | `string` | `"id"` | Field name on the option object to use as the selection value. |
| `labelFn` | `(item: OptionItem) => string` | `undefined` | Custom function to compute the display label. Overrides `labelField`. |
| `placeholder` | `string` | `"Search…"` | Placeholder text for the input. |
| `minChars` | `number` | `2` | Minimum characters before search fires. |
| `debounceMs` | `number` | `300` | Debounce delay in milliseconds. |
| `pageSize` | `number` | `20` | Number of items per page. |
| `disabled` | `boolean` | `false` | Disables the component. |
| `clearable` | `boolean` | `true` | Shows a clear button when a value is selected. |
| `error` | `string` | `""` | Validation error message to display. |
| `inputId` | `string` | `undefined` | HTML `id` for the input element (for external `<label>` association). |
| `allowFreeText` | `boolean` | `false` | Enables free-text fallback mode. When true, the user can type a value without selecting from the dropdown. |
| `freeText` | `string \| null` | `null` | The current free-text value (for `v-model:free-text` binding). Non-null when the user typed without selecting. |
| `freeTextPhone` | `string \| null` | `null` | Optional secondary field for free-text mode (e.g., phone number). Rendered as inline input when free-text is active. |

### Emits

| Event | Payload | Description |
|---|---|---|
| `update:modelValue` | `string \| null` | Emitted when selection changes. |
| `select` | `OptionItem` | Emitted with the full selected item object (for parent access to extra fields). |
| `clear` | — | Emitted when the selection is cleared. |
| `update:freeText` | `string \| null` | Emitted when free-text value changes (only when `allowFreeText` is true). |
| `update:freeTextPhone` | `string \| null` | Emitted when free-text phone changes (only when `allowFreeText` is true). |

### Slots

| Slot | Scope | Description |
|---|---|---|
| `option` | `{ item: OptionItem, label: string }` | Custom rendering for each dropdown option. |
| `selected` | `{ item: OptionItem, label: string }` | Custom rendering for the selected value display. |
| `empty` | `{ query: string }` | Custom "no results" content. |

### TypeScript interfaces

```typescript
interface OptionItem {
  [key: string]: unknown
}

interface SearchResult {
  items: OptionItem[]
  total?: number
  hasMore?: boolean
  page: number
  pageSize: number
}
```

---

## 5. Frontend Architecture

### Separation of concerns

```
┌─────────────────────────────────────────────┐
│  RemoteSearchSelect.vue                     │
│  ┌────────────────────────────────────────┐ │
│  │  Template (UI)                         │ │
│  │  - Input, dropdown, options, states    │ │
│  └────────────────────────────────────────┘ │
│  ┌────────────────────────────────────────┐ │
│  │  useRemoteSearch composable            │ │
│  │  - Debounce, pagination, state mgmt   │ │
│  │  - Calls searchFn / fetchFn props     │ │
│  └────────────────────────────────────────┘ │
└─────────────────────────────────────────────┘
         │                    │
    searchFn prop        fetchFn prop
         │                    │
         ▼                    ▼
┌─────────────────────────────────────────────┐
│  Domain service layer (caller provides)     │
│  e.g., patientService.search(q, page, size) │
│  e.g., patientService.getById(id)           │
└─────────────────────────────────────────────┘
         │
         ▼
┌─────────────────────────────────────────────┐
│  GraphQL / REST API                         │
└─────────────────────────────────────────────┘
```

The component itself never calls APIs directly. The parent provides `searchFn` and `fetchFn` as props, which encapsulate the domain-specific API calls.

### Debounce strategy

1. User types → debounce timer starts (300ms default)
2. User types again → timer resets
3. Timer expires → `searchFn(query, page=1, pageSize)` is called
4. If the query hasn't changed since the last successful fetch, skip the call
5. While a request is in flight, a new query cancels the previous request's result (last-write-wins via a request generation counter)

### Infinite scroll handling

1. The dropdown list container has a scroll listener
2. When `scrollTop + clientHeight >= scrollHeight - threshold` (threshold = 50px), and `hasMore` is true, and no request is in flight, fetch the next page
3. New results are appended to the existing list
4. The scroll position is preserved

### Error handling and retry

- Network errors display an inline message inside the dropdown: "Failed to load results. [Retry]"
- Clicking "Retry" re-executes the last search with the same query and page
- Hydration errors display the raw `modelValue` as fallback text with a warning icon

### Selected value hydration flow

1. Component mounts with `modelValue = "some-uuid"`
2. Component checks if the item is already in the loaded results → if yes, use its label
3. If not, call `fetchFn("some-uuid")`
4. While fetching, show a spinner in the input
5. On success, store the item and display its label
6. On failure, display the raw ID with a warning indicator
7. If `modelValue` changes externally, repeat from step 2

---

## 6. Backend API Contract

### Search endpoint

The backend exposes a paginated, text-searchable query per domain. The component's `searchFn` prop wraps the domain-specific call.

**Expected query parameters (GraphQL or REST):**

| Parameter | Type | Description |
|---|---|---|
| `q` or `search` | `String` | The search text. Applied as case-insensitive substring match. |
| `page` | `Int` | Page number (1-based). Default 1. |
| `pageSize` | `Int` | Items per page. Default 20, max 100. |

**Expected response shape:**

```
{
  items: [
    { id: UUID, ...domain fields... }
  ],
  total: Int,        // total matching records
  page: Int,         // current page
  pageSize: Int      // items per page
}
```

Alternatively, `hasMore: Boolean` can replace `total` if exact counts are expensive.

### Single entity fetch endpoint

For hydration, the backend must support fetching a single entity by ID.

**Expected:** A query that accepts an ID and returns the full entity object, or null/not-found if the ID doesn't exist.

### SQL performance considerations

- Text search columns must have appropriate indexes:
  - `GIN` index with `pg_trgm` for substring matching (`ILIKE '%query%'`)
  - Or `btree` index on `lower(column)` for prefix matching (`ILIKE 'query%'`)
- Prefix matching (`ILIKE 'query%'`) is preferred for performance; substring matching (`ILIKE '%query%'`) requires trigram indexes
- The search query should use `ILIKE` for case-insensitive matching
- Concatenated field search (e.g., `first_name || ' ' || last_name ILIKE ...`) should use an expression index or a generated column
- Pagination must use `LIMIT` / `OFFSET` (offset-based) or keyset pagination for very large datasets
- The `COUNT(*)` for total can be expensive on large tables — consider returning `hasMore` (fetch N+1 rows, return N) instead

### Error response format

Errors follow the existing application error pattern:
- `NOT_FOUND` — entity ID doesn't exist (hydration)
- `BAD_REQUEST` — invalid parameters (negative page, pageSize > 100)
- `UNAUTHORIZED` — missing or invalid auth token

---

## 7. UX / Interaction Design

### Default state (no selection)

The input shows the placeholder text. The dropdown is closed. No API calls are made.

### Typing → debounce → fetch

1. User clicks the input or focuses it → input becomes editable, placeholder remains
2. User types "Ju" → meets minimum threshold → debounce timer starts
3. After 300ms → spinner appears inside the dropdown → API call fires
4. Results arrive → dropdown opens with matching items
5. User continues typing "Juan" → debounce resets → new search after 300ms

### Loading indicator

- A small spinner appears inside the dropdown body while results are loading
- The input itself does not show a spinner during search (only during hydration)
- During hydration (edit mode mount), the input shows a spinner where the label would be

### No results

The dropdown shows: "No results found for '{query}'." centered, muted text.

### Error

The dropdown shows: "Failed to load results." with a "Retry" link. Muted text, danger color for the error.

### Scroll to load more

As the user scrolls down the dropdown list, more results load automatically. A small spinner appears at the bottom of the list while the next page loads. When all pages are loaded, no spinner appears.

### Selected item display

After selection, the dropdown closes. The input displays the selected item's label as static text (not editable). A clear button (×) appears on the right if `clearable` is true.

### Clear / reset

Clicking the clear button (×) resets the component: `modelValue` becomes `null`, the display reverts to placeholder, and the dropdown remains closed.

### Re-opening after selection

Clicking the input when a value is selected clears the display text, opens the dropdown, and focuses the search input. The previous search results are cleared — the user starts a fresh search.

---

## 8. Reusability and Configuration

The component is configured entirely through props. Each domain provides its own `searchFn` and `fetchFn`. No domain logic lives inside the component.

### Configuration examples

**Patients:**
- `searchFn`: calls `patients` GraphQL query with `{ search: query, page, pageSize }`
- `fetchFn`: calls `patient(id)` GraphQL query
- `labelFn`: `(p) => \`${p.firstName} ${p.lastName}\``
- `valueField`: `"id"`
- `placeholder`: `"Search patients…"`

**Dentists (staff with role filter):**
- `searchFn`: calls `staff` GraphQL query with `{ search: query, role: "dentist", page, pageSize }`
- `fetchFn`: calls `staffMember(id)` GraphQL query
- `labelFn`: `(s) => \`Dr. ${s.firstName} ${s.lastName}\``
- `valueField`: `"id"`
- `placeholder`: `"Search dentists…"`

**Treatments:**
- `searchFn`: calls `treatments` GraphQL query with `{ search: query, page, pageSize }`
- `fetchFn`: calls `treatment(id)` GraphQL query
- `labelField`: `"name"`
- `valueField`: `"id"`
- `placeholder`: `"Search treatments…"`

**Branches:**
- Likely does NOT need this component (small dataset, use a static `<select>`)

---

## 9. Edge Cases

| Edge case | Expected behavior |
|---|---|
| Empty query (below min chars) | Show prompt message, no API call |
| Slow network (>2s response) | Spinner remains visible; no timeout (let the browser handle it) |
| API failure (500, network error) | Show error message with "Retry" link inside dropdown |
| Duplicate results from API | Deduplicate by `valueField` before rendering |
| Pre-selected value not found by `fetchFn` | Display raw ID with warning icon; do not clear `modelValue` |
| Rapid typing (race condition) | Use a generation counter; discard stale responses |
| User clears input while request is in flight | Cancel/ignore the pending response; show prompt |
| `modelValue` changes externally (parent resets form) | Re-hydrate if new value is non-null; clear display if null |
| `searchFn` returns items with missing `labelField` | Fall back to `valueField` as display text |
| Dropdown open + user clicks outside | Close dropdown, preserve current selection |
| Component unmounts while request is in flight | No-op; composable cleanup prevents state updates |
| `fetchFn` not provided but `modelValue` is set | Display raw `modelValue` as text (no hydration attempt) |
| Free-text: user types without selecting, closes dropdown | Retain typed text, emit `update:freeText`, show "Unverified" badge |
| Free-text: user types then selects from dropdown | Clear free-text, emit `update:freeText` with null, selection takes precedence |
| Free-text: whitespace-only text | Treated as empty — no free-text emitted |
| Free-text: mount with `freeText` prop set | Display text with badge, no hydration, show phone if `freeTextPhone` set |
| Free-text: clear button clicked | Both `modelValue` and `freeText` become null |

---

## 10. Testing Requirements

### Vue unit tests (composable)

- `useRemoteSearch`: debounce fires after delay, does not fire below min chars, cancels stale requests, appends paginated results, resets on new query, handles errors
- Hydration: calls `fetchFn` on mount when `modelValue` is set, displays label, handles fetch failure

### Component interaction tests

- Typing triggers search after debounce
- Clicking an option emits `update:modelValue` and `select`
- Clear button emits `update:modelValue` with `null` and `clear`
- Keyboard navigation (ArrowDown, ArrowUp, Enter, Escape)
- Disabled state prevents interaction
- Error prop displays validation message
- Infinite scroll triggers next page fetch

### Service / API tests

- `searchFn` wrapper correctly maps GraphQL response to `SearchResult` shape
- `fetchFn` wrapper correctly maps single entity response to `OptionItem`
- Error responses are propagated correctly

### Rust endpoint tests

- Search with query returns matching results (case-insensitive)
- Search with empty query returns first page (or empty, depending on domain policy)
- Pagination: page 1 returns first N, page 2 returns next N
- `pageSize` clamped to max 100
- Single entity fetch returns correct item
- Single entity fetch with non-existent ID returns NOT_FOUND
- Anonymous request returns UNAUTHORIZED
- Search performance: query plan uses index (verify with `EXPLAIN ANALYZE` during development)

### End-to-end tests

- Form with RemoteSearchSelect: search, select, submit → correct value sent
- Edit form: pre-selected value hydrates correctly on load
- Clear and re-select: value updates correctly

### Performance tests

- Render 100 options in the dropdown without jank (manual verification)
- 10 rapid keystrokes result in at most 1-2 API calls (debounce verification)

---

## 11. Tasks (Implementation Plan)

### Phase 1 — Backend foundation

1. **Define search query contract** — document the GraphQL query signature, filter shape, and response shape that each domain must implement. No code — just the contract.

2. **Add `search` filter to patients query** — add `search: Option<String>` to `PatientFilter`, implement `ILIKE` matching on `first_name || ' ' || last_name`, add expression index. Verify with `cargo test`.

3. **Add `search` filter to staff query** — same pattern as patients. Verify with `cargo test`.

### Phase 2 — Frontend composable and component

4. **Create `useRemoteSearch` composable** — implements debounce, pagination state, request dedup, generation counter for race conditions, error state. Pure logic, no UI. Accepts `searchFn`, `fetchFn`, and config options. Unit tested.

5. **Create `RemoteSearchSelect.vue` base component** — input, dropdown container, option list, loading/empty/error states. Uses `useRemoteSearch` internally. Tabler CSS classes. No infinite scroll yet — just first page.

6. **Add debounce + search integration** — wire the composable to the input. Typing triggers debounced search. Results render in the dropdown. Selection emits `update:modelValue`.

7. **Add pagination / infinite scroll** — scroll listener on the dropdown list. Fetches next page when near bottom. Appends results. "Load more" button as fallback.

8. **Add selection + v-model binding** — clicking an option selects it, closes dropdown, displays label. Clear button resets. `modelValue` prop drives the display.

9. **Add hydration (edit mode)** — on mount, if `modelValue` is set, call `fetchFn` to resolve the label. Handle loading and error states during hydration.

10. **Add keyboard navigation** — ArrowDown/Up to move focus, Enter to select, Escape to close. `aria-activedescendant` tracking.

11. **Add accessibility attributes** — `role="combobox"`, `aria-expanded`, `aria-controls`, `aria-live` region for result count announcements.

### Phase 3 — Integration

12. **Replace patient `<select>` in AppointmentsView** — swap the static patient dropdown with `RemoteSearchSelect` configured for patients. Verify create and edit flows.

13. **Replace patient search in ResolveUnverifiedModal** — swap the client-side search with `RemoteSearchSelect` configured for patients.

14. **Add tests** — composable unit tests, component interaction tests, backend search endpoint tests.

---

## 12. Assumptions and Risks

### Assumptions

- Datasets range from hundreds to tens of thousands of records (not millions)
- API latency is under 500ms for search queries with proper indexing
- The backend already supports paginated queries with `page`/`pageSize` — only the `search` text filter is new
- Each domain's single-entity fetch endpoint already exists (e.g., `patient(id)`, `staffMember(id)`)
- The application uses a single GraphQL endpoint — search functions will be GraphQL queries, not REST

### Risks

| Risk | Mitigation |
|---|---|
| `ILIKE '%query%'` is slow without trigram indexes | Use `pg_trgm` extension + GIN index, or fall back to prefix-only matching (`ILIKE 'query%'`) |
| `COUNT(*)` for total is expensive on large tables | Return `hasMore` instead of `total` (fetch N+1, return N) |
| Infinite scroll causes excessive API calls on fast scrolling | Throttle scroll handler; require `hasMore` and no in-flight request before fetching |
| Race conditions from rapid typing | Generation counter discards stale responses |
| Browser memory with many pages loaded | Cap accumulated results at ~200 items; prompt user to refine search if exceeded |
| `pg_trgm` extension not available | Fall back to prefix matching; document the extension as a recommended dependency |
| Hydration fetch fails (deleted entity) | Display raw ID with warning; do not clear the form value |
