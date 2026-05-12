# Requirements — Remote Search Select

## Goal

A reusable, domain-agnostic select component for Vue 3 that fetches options from a remote API based on user input. Replaces static `<select>` dropdowns where the dataset is too large to load upfront (hundreds to tens of thousands of records). Used across multiple domains: patients, staff, treatments, and any future entity that requires searchable selection.

## Actors / Roles

- **Any authenticated user** — interacts with the component within a form
- **Domain integrator** — a developer configuring the component for a specific domain via props

## User Stories

- As a staff member, I want to search for a patient by name when booking an appointment, so I can find the right record without scrolling through thousands of entries
- As a staff member, I want to see the correct patient name when editing an existing appointment, even though the full patient list isn't loaded
- As a staff member, I want to clear a selected patient and pick a different one without refreshing the page
- As a staff member, I want to type a name and continue without selecting an existing record when the patient isn't in the system yet
- As a developer, I want to drop this component into any form and configure it with a search function and label mapping, without writing custom search UI each time

## Functional Requirements

### Search

1. WHEN the user types into the input, THE SYSTEM SHALL wait for a configurable debounce period (default 300ms) before issuing a search request
2. WHEN the user types below the minimum character threshold (default 2), THE SYSTEM SHALL display a prompt message and not issue any API call
3. WHEN the debounce period expires and the query meets the minimum threshold, THE SYSTEM SHALL call the provided `searchFn` with the query, page 1, and the configured page size
4. WHEN the user types a new character before the debounce expires, THE SYSTEM SHALL reset the debounce timer
5. WHEN a search request is in flight and the user types a new query, THE SYSTEM SHALL discard the stale response when it arrives (last-write-wins)
6. WHEN the query is identical to the last successful query, THE SYSTEM SHALL not re-fetch

### Pagination

7. WHEN the API response indicates more pages are available (`hasMore` or `total > items.length`), THE SYSTEM SHALL allow loading additional pages
8. WHEN the user scrolls near the bottom of the dropdown list (within 50px threshold), THE SYSTEM SHALL automatically fetch the next page and append results
9. WHEN a pagination request is in flight, THE SYSTEM SHALL display a spinner at the bottom of the list and not issue another pagination request
10. WHEN all pages have been loaded, THE SYSTEM SHALL not display a spinner or "load more" indicator

### Selection

11. WHEN the user clicks a dropdown item or presses Enter on a focused item, THE SYSTEM SHALL select that item, close the dropdown, display the item's label, and emit `update:modelValue` with the item's value
12. WHEN the user clicks a dropdown item, THE SYSTEM SHALL also emit a `select` event with the full item object
13. WHEN `clearable` is true and a value is selected, THE SYSTEM SHALL display a clear button (×) next to the label
14. WHEN the user clicks the clear button, THE SYSTEM SHALL reset `modelValue` to `null`, clear the display, and emit both `update:modelValue` with `null` and a `clear` event
15. WHEN the user clicks the input while a value is selected, THE SYSTEM SHALL clear the display, open the dropdown, and start a fresh search

### Free-text fallback mode

15a. WHEN `allowFreeText` prop is `true`, THE COMPONENT SHALL support a free-text fallback mode where the user can type a value without selecting from the dropdown
15b. WHEN `allowFreeText` is `true` and the user closes the dropdown (click outside, Escape, Tab) without selecting an item, THE COMPONENT SHALL retain the typed text as the current value and emit `update:freeText` with the typed string
15c. WHEN `allowFreeText` is `true` and the user has typed text without selecting, THE COMPONENT SHALL display a visual indicator (e.g., `badge bg-orange-lt "Unverified"`) next to the input to distinguish free-text from a selected record
15d. WHEN `allowFreeText` is `true` and the user selects an item from the dropdown, THE COMPONENT SHALL clear the free-text state and emit `update:freeText` with `null` — the selection takes precedence
15e. WHEN `allowFreeText` is `true`, THE COMPONENT SHALL expose two distinct states to the parent: `modelValue` (selected record ID, or null) and `freeText` (typed text, or null). Exactly one should be non-null at any time, or both null (empty).
15f. WHEN `allowFreeText` is `true` and the component mounts with `freeText` prop set (edit mode for an unresolved unverified patient), THE COMPONENT SHALL display the free-text value with the "Unverified" indicator, without attempting hydration
15g. WHEN `allowFreeText` is `true`, THE COMPONENT SHALL accept an optional `freeTextPhone` prop for displaying/collecting a secondary field (phone number) alongside the free-text name. This is rendered as a small inline input or expandable field below the main input.

### Hydration (edit mode)

16. WHEN the component mounts with a non-null `modelValue` and the item is not in the loaded results, THE SYSTEM SHALL call the provided `fetchFn` with the ID to resolve the display label
17. WHEN `fetchFn` is in flight during hydration, THE SYSTEM SHALL display a spinner in the input
18. WHEN `fetchFn` succeeds, THE SYSTEM SHALL display the resolved label
19. WHEN `fetchFn` fails or is not provided, THE SYSTEM SHALL display the raw `modelValue` as fallback text with a warning indicator
20. WHEN `modelValue` changes externally (parent resets form), THE SYSTEM SHALL re-hydrate if the new value is non-null, or clear the display if null

### Label and value mapping

21. THE SYSTEM SHALL use `valueField` (default `"id"`) to extract the selection value from each item
22. THE SYSTEM SHALL use `labelFn` to compute the display label when provided; otherwise fall back to `labelField` (default `"name"`)
23. WHEN an item is missing the configured `labelField`, THE SYSTEM SHALL fall back to displaying the `valueField` value

### UI states

24. WHEN a search request is in flight, THE SYSTEM SHALL display a spinner inside the dropdown
25. WHEN the search returns zero results, THE SYSTEM SHALL display "No results found for '{query}'"
26. WHEN the search request fails, THE SYSTEM SHALL display an error message with a "Retry" link inside the dropdown
27. WHEN the user clicks "Retry", THE SYSTEM SHALL re-execute the last search with the same query and page
28. WHEN `disabled` is true, THE SYSTEM SHALL prevent all interaction and apply disabled styling
29. WHEN `error` prop is a non-empty string, THE SYSTEM SHALL display it as validation feedback below the input using `is-invalid` + `invalid-feedback` styling

### Keyboard navigation

30. WHEN the dropdown is open and the user presses Arrow Down, THE SYSTEM SHALL move focus to the next item in the list
31. WHEN the dropdown is open and the user presses Arrow Up, THE SYSTEM SHALL move focus to the previous item in the list
32. WHEN the dropdown is open and the user presses Enter, THE SYSTEM SHALL select the currently focused item
33. WHEN the dropdown is open and the user presses Escape, THE SYSTEM SHALL close the dropdown without changing the selection
34. WHEN the dropdown is open and the user presses Tab, THE SYSTEM SHALL close the dropdown and move focus to the next form element

### Accessibility

35. THE SYSTEM SHALL set `role="combobox"` on the input with `aria-expanded`, `aria-controls`, and `aria-activedescendant` attributes
36. THE SYSTEM SHALL set `role="listbox"` on the dropdown list
37. THE SYSTEM SHALL set `role="option"` with `aria-selected` on each dropdown item
38. THE SYSTEM SHALL announce the number of search results via an `aria-live` region after each search completes

### Deduplication

39. WHEN the API returns duplicate items (same `valueField`), THE SYSTEM SHALL deduplicate before rendering

### Dropdown behavior

40. WHEN the user clicks outside the component while the dropdown is open, THE SYSTEM SHALL close the dropdown and preserve the current selection
41. WHEN the component unmounts while a request is in flight, THE SYSTEM SHALL not update state (cleanup via composable lifecycle)

## Backend Requirements

### Search filter

42. WHEN a `search` text filter is provided to a paginated query, THE SYSTEM SHALL perform case-insensitive substring matching using `ILIKE`
43. THE SYSTEM SHALL support search across concatenated fields where appropriate (e.g., `first_name || ' ' || last_name`)
44. THE SYSTEM SHALL use appropriate database indexes for search performance (`pg_trgm` GIN index for substring, or expression btree index for prefix)
45. THE SYSTEM SHALL clamp `pageSize` to a maximum of 100

### Single entity fetch

46. THE SYSTEM SHALL support fetching a single entity by ID for hydration, returning the full entity object or NOT_FOUND

## Non-Functional Requirements

47. THE SYSTEM SHALL handle datasets of 10,000+ records without loading them all into the browser
48. THE SYSTEM SHALL minimize API calls via debounce, dedup, and additive pagination
49. THE COMPONENT SHALL have zero domain knowledge — all domain-specific behavior is configured via props
50. THE COMPONENT SHALL use Tabler CSS classes for styling without depending on Tabler JavaScript
51. THE COMPONENT SHALL use `<script setup lang="ts">` with typed props and emits
52. THE COMPONENT SHALL extract search/pagination logic into a `useRemoteSearch` composable

## Edge Cases

- Empty query below minimum characters → prompt message, no API call
- Slow network → spinner remains visible, no client-side timeout
- API failure → error message with "Retry" link
- Duplicate results → deduplicate by `valueField`
- Pre-selected value not found → display raw ID with warning, do not clear `modelValue`
- Rapid typing → generation counter discards stale responses
- Input cleared while request in flight → ignore pending response, show prompt
- External `modelValue` change → re-hydrate or clear
- Missing `labelField` on item → fall back to `valueField`
- `fetchFn` not provided with `modelValue` set → display raw value as text
- Component unmounts during request → no state update (composable cleanup)
- Free-text mode: user types "Juan" with no results, closes dropdown → `freeText = "Juan"`, `modelValue = null`, "Unverified" badge shown
- Free-text mode: user types "Juan", selects "Juan Dela Cruz" from results → `modelValue = uuid`, `freeText = null`, badge cleared
- Free-text mode: user clears selection → both `modelValue` and `freeText` become null
- Free-text mode: whitespace-only free text → treated as empty (no free-text emitted)
- Free-text mode: edit mode with existing `freeText` prop → displays text with "Unverified" badge, no hydration attempt
