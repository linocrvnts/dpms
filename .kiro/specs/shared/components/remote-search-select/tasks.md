# Tasks — Remote Search Select

## Phase 1 — Backend Foundation

- [x] 1. Add `search` text filter to patients query — _Req: 42, 43, 44, 45_

**Purpose:** Enable server-side patient name search for the RemoteSearchSelect component.

**Scope:**
- Add `search: Option<String>` to `PatientFilter` in `backend/src/domains/patients/model.rs`
- Add filter clause to `patients` query in `backend/src/domains/patients/query.rs`: `AND ($N::text IS NULL OR (p.first_name || ' ' || p.last_name) ILIKE '%' || $N || '%')`
- Add same clause to the COUNT query
- Add expression index: `CREATE INDEX idx_patients_fullname ON patients (lower(first_name || ' ' || last_name))`
- Append index to migration file `backend/migrations/20240419000001_initial_schema.sql`

**Dependencies:** None.

**Acceptance criteria:**
- `cargo check` passes
- `patients(filter: { search: "juan" })` returns patients matching "juan" case-insensitively
- `patients(filter: { search: "juan", pageSize: 5 })` returns at most 5 results
- Existing filters (status, page, pageSize) still work unchanged
- `./migrate.sh` completes without errors

**Backend impact:** `patients/model.rs`, `patients/query.rs`, migration file.
**Frontend impact:** None.

---

- [x] 2. Add `search` text filter to staff query — _Req: 42, 43, 44, 45_

**Purpose:** Enable server-side staff name search.

**Scope:**
- Add `search: Option<String>` to staff query filter (or add a new filter field if the staff query uses a different pattern)
- Add filter clause: `AND ($N::text IS NULL OR (u.first_name || ' ' || u.last_name) ILIKE '%' || $N || '%')`
- Add same clause to the COUNT query if applicable
- Add expression index on `users` table: `CREATE INDEX idx_users_fullname ON users (lower(first_name || ' ' || last_name))`
- Append index to migration file

**Dependencies:** None (can be done in parallel with Task 1).

**Acceptance criteria:**
- `cargo check` passes
- `staff(search: "doc")` returns staff matching "doc" case-insensitively
- Existing `activeOnly` and role filters still work unchanged
- `./migrate.sh` completes without errors

**Backend impact:** `staff/model.rs` or `staff/query.rs`, migration file.
**Frontend impact:** None.

---

- [x] 3. Add backend tests for search filters — _Req: 42, 43, 45, 46_

**Purpose:** Verify search endpoints work correctly with pagination and edge cases.

**Scope:**
- Add tests to `backend/tests/patients_test.rs`:
  - Search by partial name returns matching patients
  - Search is case-insensitive
  - Search with pagination returns correct page
  - Empty search string returns all patients (first page)
  - Search with no matches returns empty items array
- Add tests to `backend/tests/staff_test.rs`:
  - Search by partial name returns matching staff
  - Search combined with `activeOnly` filter works

**Dependencies:** Tasks 1 and 2.

**Acceptance criteria:**
- `cargo test` passes with all new tests green

**Backend impact:** Test files only.
**Frontend impact:** None.

---

## Phase 2 — Frontend Composable and Component

- [x] 4. Create `useRemoteSearch` composable — _Req: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 48_

**Purpose:** Extract all search, debounce, pagination, and race condition logic into a reusable composable.

**Scope — `frontend/src/composables/useRemoteSearch.ts`:**
- Accepts config: `searchFn`, `fetchFn`, `minChars`, `debounceMs`, `pageSize`
- Exposes reactive state: `results`, `query`, `loading`, `loadingMore`, `error`, `hasMore`, `selectedItem`
- Methods: `search(query)`, `loadMore()`, `hydrate(id)`, `reset()`
- Implements:
  - Debounce timer with reset on new input
  - Minimum character threshold check
  - Generation counter for race condition handling (discard stale responses)
  - Query dedup (skip if identical to last successful query)
  - Pagination: appends results, tracks `hasMore`
  - Hydration: calls `fetchFn` by ID, stores resolved item
  - Error state with retry capability
  - Cleanup on composable scope disposal (`onScopeDispose`)

**Dependencies:** None (pure composable, no UI).

**Acceptance criteria:**
- Unit tests pass for: debounce timing, min chars threshold, race condition discard, pagination append, query dedup, hydration success/failure, error + retry, cleanup

**Backend impact:** None.
**Frontend impact:** New file `frontend/src/composables/useRemoteSearch.ts`.

---

- [x] 5. Create `RemoteSearchSelect.vue` base component — _Req: 11, 13, 14, 15, 21, 22, 23, 24, 25, 26, 27, 28, 29, 49, 50, 51_

**Purpose:** Build the visual component shell with all UI states.

**Scope — `frontend/src/components/ui/RemoteSearchSelect.vue`:**
- `<script setup lang="ts">` with typed props matching design.md Section 4
- Uses `useRemoteSearch` composable internally
- Template structure:
  - Outer wrapper `div` with click-outside detection
  - Input: `form-control` with search icon, clear button, spinner (hydration)
  - Dropdown: `dropdown-menu show` positioned below input
  - Option list: `role="listbox"`, each item `role="option"` with `dropdown-item` class
  - State displays: loading spinner, empty message, error + retry, prompt
- Props: `modelValue`, `searchFn`, `fetchFn`, `labelField`, `valueField`, `labelFn`, `placeholder`, `minChars`, `debounceMs`, `pageSize`, `disabled`, `clearable`, `error`, `inputId`
- Emits: `update:modelValue`, `select`, `clear`
- Slots: `option`, `selected`, `empty`

**Dependencies:** Task 4 (composable).

**Acceptance criteria:**
- `npm run build` passes
- Component renders input with placeholder
- Typing triggers search via composable
- Results render in dropdown
- Clicking an option emits `update:modelValue`
- Clear button works when `clearable` is true
- Disabled state prevents interaction
- Error prop shows validation feedback
- All UI states render correctly: loading, empty, error, prompt

**Backend impact:** None.
**Frontend impact:** New file `frontend/src/components/ui/RemoteSearchSelect.vue`.

---

- [x] 6. Add infinite scroll to dropdown — _Req: 7, 8, 9, 10_

**Purpose:** Load additional pages as the user scrolls the dropdown.

**Scope — `RemoteSearchSelect.vue`:**
- Add scroll listener on the dropdown list container
- When `scrollTop + clientHeight >= scrollHeight - 50` and `hasMore` and not loading, call `loadMore()` on the composable
- Show spinner at bottom of list during pagination load
- "Load more" button as accessible fallback below the list

**Dependencies:** Task 5.

**Acceptance criteria:**
- `npm run build` passes
- Scrolling near bottom triggers next page fetch
- Results append without losing scroll position
- Spinner appears at bottom during load
- No fetch when `hasMore` is false

**Backend impact:** None.
**Frontend impact:** `RemoteSearchSelect.vue`.

---

- [x] 7. Add hydration (edit mode) — _Req: 16, 17, 18, 19, 20_

**Purpose:** Resolve and display the label for a pre-selected value on mount.

**Scope — `RemoteSearchSelect.vue` + `useRemoteSearch`:**
- On mount, if `modelValue` is non-null, call `hydrate(modelValue)` on the composable
- Watch `modelValue` for external changes; re-hydrate or clear accordingly
- During hydration: show spinner in input
- On success: display resolved label
- On failure: display raw ID with warning icon
- If `fetchFn` is not provided: display raw `modelValue` as text

**Dependencies:** Task 5.

**Acceptance criteria:**
- `npm run build` passes
- Component with `modelValue="some-uuid"` shows spinner then resolved label
- Component with `modelValue` changed externally re-hydrates
- Component with `modelValue` set to null clears display
- Missing `fetchFn` shows raw value

**Backend impact:** None.
**Frontend impact:** `RemoteSearchSelect.vue`, `useRemoteSearch.ts`.

---

- [x] 8. Add keyboard navigation and accessibility — _Req: 30, 31, 32, 33, 34, 35, 36, 37, 38_

**Purpose:** Make the component keyboard-navigable and screen-reader accessible.

**Scope — `RemoteSearchSelect.vue`:**
- Track `focusedIndex` for keyboard navigation
- Arrow Down/Up: increment/decrement `focusedIndex`, scroll into view
- Enter: select focused item
- Escape: close dropdown
- Tab: close dropdown, allow default focus behavior
- ARIA attributes:
  - Input: `role="combobox"`, `aria-expanded`, `aria-controls="rss-listbox"`, `aria-activedescendant`
  - List: `role="listbox"`, `id="rss-listbox"`
  - Items: `role="option"`, `id="rss-option-{index}"`, `aria-selected`
- `aria-live="polite"` region announcing result count after search

**Dependencies:** Task 5.

**Acceptance criteria:**
- `npm run build` passes
- Arrow keys navigate options
- Enter selects focused option
- Escape closes dropdown
- ARIA attributes present and correct
- Screen reader announces result count

**Backend impact:** None.
**Frontend impact:** `RemoteSearchSelect.vue`.

---

## Phase 3 — Integration

- [x] 9. Replace patient `<select>` in AppointmentsView — _Req: 49_

**Purpose:** Swap the static patient dropdown in the appointment create/edit modal with `RemoteSearchSelect`.

**Scope — `frontend/src/views/AppointmentsView.vue`:**
- Import `RemoteSearchSelect`
- Create `patientSearchFn` wrapper: calls `patients` GraphQL query with `{ search, page, pageSize }`, maps response to `SearchResult`
- Create `patientFetchFn` wrapper: calls `patient(id)` GraphQL query, maps response to `OptionItem`
- Replace the patient `<select>` (registered mode) with `<RemoteSearchSelect>` configured with `patientSearchFn`, `patientFetchFn`, `labelFn`, `placeholder`
- Remove the `patients` ref and the `patients(filter: { pageSize: 500 })` from `REF_QUERY` (no longer needed for the dropdown)
- Keep `patients` ref if still needed by other parts of the view (e.g., TreatmentRecordModal); otherwise remove

**Dependencies:** Tasks 1, 5, 7.

**Acceptance criteria:**
- `npm run build` passes
- Create modal: typing in patient field searches server-side, selecting sets `patientId`
- Edit modal: pre-selected patient hydrates correctly
- Unverified patient toggle still works (hides RemoteSearchSelect, shows unverified patient fields)
- Existing appointment tests still pass

**Backend impact:** None.
**Frontend impact:** `AppointmentsView.vue`.

---

- [x] 10. Replace patient search in ResolveUnverifiedModal — _Req: 49_

**Purpose:** Swap the client-side patient search in the resolve modal with `RemoteSearchSelect`.

**Scope — `frontend/src/components/appointments/ResolveUnverifiedModal.vue`:**
- Import `RemoteSearchSelect`
- Reuse the same `patientSearchFn` and `patientFetchFn` wrappers (extract to a shared file or define inline)
- Replace the search input + results table with `<RemoteSearchSelect>` bound to a local `selectedPatientId` ref
- On selection: call `store.resolveUnverifiedAppointment(appointment.id, { patientId: selectedPatientId })`
- Remove `allPatients` ref, `setPatients`, `defineExpose`, and the client-side filter logic
- Keep the "Create New Patient" button outside the component

**Dependencies:** Tasks 1, 5, 9.

**Acceptance criteria:**
- `npm run build` passes
- Resolve modal: typing searches patients server-side
- Selecting a patient and clicking "Link" resolves the unverified patient
- "Create New Patient" button still works
- Existing appointment tests still pass

**Backend impact:** None.
**Frontend impact:** `ResolveUnverifiedModal.vue`.

---

- [x] 11. Add frontend tests — _Req: all_

**Purpose:** Verify composable logic and component behavior.

**Scope:**
- `frontend/src/composables/useRemoteSearch.test.ts`:
  - Debounce fires after configured delay
  - Does not fire below min chars
  - Discards stale responses (generation counter)
  - Appends paginated results
  - Resets results on new query
  - Handles search errors
  - Hydration calls `fetchFn` and resolves label
  - Hydration failure shows fallback
  - Cleanup prevents state updates after disposal
- `frontend/src/components/ui/RemoteSearchSelect.test.ts` (optional, per project testing standards — components don't require tests, but composable does)

**Dependencies:** Tasks 4, 5.

**Acceptance criteria:**
- `npm test` passes with all new tests green

**Backend impact:** None.
**Frontend impact:** New test files.

---

## Phase 4 — Verification

- [x] 12. End-to-end verification — _Req: all_

**Purpose:** Validate the full integration works across create, edit, and resolve flows.

**Scope:**
- `./migrate.sh` completes without errors
- `cargo check` + `npm run build` pass
- `cargo test` + `npm test` pass
- Manual walkthrough:
  1. Create appointment → search patient by name → select → book
  2. Edit appointment → patient name hydrates correctly
  3. Create unverified patient → resolve → search patient → link
  4. Search with no results → "No results" message
  5. Slow network simulation → spinner visible
  6. Keyboard navigation: Arrow Down, Enter to select, Escape to close

**Dependencies:** All prior tasks.

**Acceptance criteria:**
- All automated tests pass
- All 6 manual walkthrough steps verified
- No console errors in frontend, no panics in backend

**Backend impact:** None (verification only).
**Frontend impact:** None (verification only).

---

## Notes

- Tasks 1-3 are backend-only and can be done independently of frontend work
- Tasks 4-8 are frontend-only and build incrementally on each other
- Tasks 9-10 are integration tasks that connect the component to existing views
- Task 11 covers testing; Task 12 is final verification
- Tasks 1-12 are complete
- The `pg_trgm` extension is recommended for substring search performance but not strictly required — prefix matching (`ILIKE 'query%'`) works with standard btree indexes as a fallback
- **Free-text fallback mode** (Req 15a–15g) is defined in this spec but implemented via Appointments Task 30. The component change lives here; the integration lives in the Appointments spec.
