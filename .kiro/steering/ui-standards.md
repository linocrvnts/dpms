# UI Implementation Standards

## Core Principle

Reuse existing shared UI components and Tabler 1.4.0 conventions before writing custom markup. Every UI change should align with the nearest existing pattern in the codebase.

## Before Implementing Any UI Change

1. Identify the nearest existing screen or component that does something similar
2. Check `frontend/src/components/ui/` for a reusable component that fits
3. Match the existing pattern exactly — same classes, same structure, same conventions
4. If no existing pattern fits, explicitly call out the gap before introducing a new one

## Shared UI Components

Always use these when applicable. Do not recreate their functionality inline.

| Component | Use for |
|---|---|
| `PageHeader` | Every view's page title, pretitle, subtitle, and action buttons |
| `AppModal` | All modals — uses `v-model`, `id`, `title`, `size`, `#footer-actions` slot |
| `AppPagination` | Paginated lists — `current-page`, `total-pages`, `page-numbers` props |
| `AppDatePicker` | Date inputs — wraps Litepicker with Tabler styling |
| `AppTimePicker` | Time inputs |
| `StatusBadge` | Status labels — maps status strings to Tabler badge colors |
| `TableDropdown` | Row action menus in tables |
| `RemoteSearchSelect` | Searchable select for large datasets — server-side search with pagination |

## Tabler 1.4.0 Conventions

### Page Structure

Every view follows this structure:
```
<PageHeader title="..." />
<div class="page-body">
  <div class="container-xl">
    <!-- content -->
  </div>
</div>
```

### Tables

Primary data tables use this exact class set:
```
<div class="table-responsive">
  <table class="table table-vcenter table-hover table-nowrap card-table">
```

Exceptions (intentionally different):
- Compact detail tables inside modals: `table table-sm table-vcenter`
- Config/form tables with inline editing: `table table-vcenter table-sm card-table`
- Read-only display tables without row actions: omit `table-hover`
- Item selection tables with input fields: omit `table-hover`

### Cards

Standard card structure:
```
<div class="card">
  <div class="card-header">
    <h3 class="card-title">Title</h3>
  </div>
  <div class="card-body">...</div>
  <div class="card-footer">...</div>
</div>
```

Card with tabs:
```
<div class="card">
  <div class="card-header">
    <ul class="nav nav-tabs card-header-tabs" role="tablist">
      <li class="nav-item" role="presentation">
        <a href="#" class="nav-link" :class="{ active: ... }" @click.prevent="..." role="tab">
          Tab Label
        </a>
      </li>
    </ul>
  </div>
  <!-- tab content -->
</div>
```

Tab links use `<a href="#">` not `<button>`. Use Title Case for tab labels.

### Card Status Indicator

Tabler's `card-status-start` is a **child div inside the card**, not a class on the card element:
```
<!-- CORRECT -->
<div class="card">
  <div class="card-status-start bg-success"></div>
  <div class="card-body">...</div>
</div>

<!-- WRONG -->
<div class="card card-status-start bg-success">
  <div class="card-body">...</div>
</div>
```

### Alerts

Dismissible alerts (user notifications, success/error messages):
```
<div class="alert alert-success alert-dismissible" role="alert">
  <div class="alert-icon"><i class="icon ti ti-check"></i></div>
  <div>Message text</div>
  <a class="btn-close" @click="..." aria-label="close"></a>
</div>
```

Non-dismissible alerts (permanent info notices, reactive validation):
```
<div class="alert alert-info" role="alert">
  <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
  <div>Permanent informational text.</div>
</div>
```

Never auto-dismiss alerts. User must close manually.

### Icons

Inside avatars — use just the icon font class (no `icon` prefix):
```
<span class="avatar bg-primary-lt">
  <i class="ti ti-calendar-event"></i>
</span>
```

Inline without text (buttons) — use just the icon font class (no `icon` prefix):
```
<i class="icon ti ti-edit"></i>
```

Inline with text (buttons, labels, menus) — use the `icon` prefix:
```
<i class="icon ti ti-plus me-1"></i> Add Item
```

The `icon` class sets explicit width/height for inline alignment. Inside avatars, the avatar controls sizing — adding `icon` breaks centering.

### Buttons

- Primary action: `btn btn-primary`
- Secondary action: `btn btn-ghost-secondary`
- Danger action: `btn btn-danger` or `btn btn-ghost-danger`
- Button text: Title Case
- Icon + text: `<i class="icon ti ti-plus me-1"></i> Add Item`
- Loading state: replace icon with `<span class="spinner-border spinner-border-sm me-2" role="status"></span>`

### Forms

- Labels: `form-label` with `required` class for required fields
- Inputs: `form-control`
- Selects: `form-select`
- Validation: `is-invalid` class on input + `invalid-feedback` div below
- Hints: `form-hint` class
- Dirty tracking: disable save when `!isDirty` or loading
- Money: `₱` prefix, `en-PH` locale, 2 decimals, `—` for null

### Filter Bars

Standard pattern inside a card:
```
<div class="card-body border-bottom py-3">
  <div class="d-flex flex-wrap gap-2 align-items-center">
    <!-- filters left -->
    <select class="form-select w-auto" ...>
    <!-- search right -->
    <div class="ms-auto d-flex align-items-center gap-2 text-secondary">
      Search:
      <div class="input-group input-group-flat w-auto">
        <span class="input-group-text"><i class="icon ti ti-search"></i></span>
        <input type="text" class="form-control" ... />
      </div>
    </div>
  </div>
</div>
```

### Clickable Table Rows (Master-Data Pattern)

In master-data management tables (Treatments, Inventory, Staff, etc.), clicking a row opens the detail/edit modal. This is the default interaction unless explicitly documented otherwise for a specific module.

Required attributes on `<tr>`:
```
<tr
  v-for="item in items"
  :key="item.id"
  class="cursor-pointer"
  tabindex="0"
  role="button"
  :aria-label="`Edit ${item.name}`"
  @click="openEdit(item)"
  @keydown.enter.prevent="openEdit(item)"
  @keydown.space.prevent="openEdit(item)"
>
```

Action cells must stop propagation so buttons don't double-trigger the row click:
```
<td @click.stop>
  <TableDropdown>...</TableDropdown>
</td>
```

Mobile cards follow the same pattern — add `@click`, `role="button"`, `tabindex="0"`, and keyboard handlers on the card element, with `@click.stop` on the card-btn footer:
```
<div class="card cursor-pointer" role="button" tabindex="0"
     @click="openEdit(item)" @keydown.enter.prevent="openEdit(item)" @keydown.space.prevent="openEdit(item)">
  ...
  <div class="d-flex" @click.stop>
    <a href="#" class="card-btn" @click.prevent="openEdit(item)">...</a>
  </div>
</div>
```

### Empty States

In tables:
```
<tr v-if="!loading && items.length === 0">
  <td colspan="N" class="text-center text-secondary py-4">No items found.</td>
</tr>
```

In card-based views (when the entire card is empty):
```
<div class="card card-body text-center text-secondary py-5">
  <i class="icon ti ti-package" style="font-size:3rem;opacity:.3;"></i>
  <div class="mt-2">No items yet. Add your first item to get started.</div>
</div>
```

### Loading States

```
<div v-if="loading" class="card-body text-center text-secondary py-5">
  <div class="spinner-border spinner-border-sm me-2" role="status"></div>
  Loading items…
</div>
```

### Badges

Use Tabler's light variant: `badge bg-{color}-lt`

Status badges should use the `StatusBadge` component when the status maps to a known color. For custom badges (unverified, resolution status), use inline markup:
```
<span class="badge bg-orange-lt">Unverified</span>
<span class="badge bg-green-lt">Linked</span>
```

### Text Casing

- Buttons: Title Case
- Labels and headers: Sentence case
- Tabs, card titles, page headers: Title Case

## DO / DO NOT

**DO:**
- Use `PageHeader` for every view's title area
- Use `AppModal` for all modals
- Use `StatusBadge` for status labels with known color mappings
- Use `TableDropdown` for row action menus
- Use `RemoteSearchSelect` for searchable selects with large datasets
- Use `table table-vcenter table-hover table-nowrap card-table` for primary data tables
- Make master-data table rows clickable to open the detail/edit modal (with `cursor-pointer`, `tabindex="0"`, `role="button"`, keyboard handlers)
- Use `@click.stop` on action cells (`<td>`) and mobile card-btn footers to prevent double-triggering
- Use `alert-dismissible` + `btn-close` for user-closable alerts
- Use `ti ti-*` (without `icon`) inside avatars
- Use `icon ti ti-*` for inline icons in text

**DO NOT:**
- Create a new modal component when `AppModal` works
- Write a custom pagination component when `AppPagination` exists
- Add `card-status-start` as a class on the card element (it's a child div)
- Add `icon` class to icons inside avatars
- Use `table-sm` for primary data tables (only for compact detail/config tables)
- Auto-dismiss alerts
- Use Options API (always `<script setup>` Composition API)
- Use TypeScript in `.vue` files (project uses plain JavaScript)
- Override Tabler classes with local `<style scoped>` unless strictly necessary

## Auditing Checklist

Before submitting UI changes, verify:

- [ ] Every view uses `PageHeader`
- [ ] All primary data tables use the standard class set
- [ ] All modals use `AppModal`
- [ ] All dismissible alerts have `alert-dismissible` + `btn-close`
- [ ] Icons inside avatars use `ti ti-*` (no `icon` prefix)
- [ ] Icons inline with text use `icon ti ti-*`
- [ ] No new reusable components created when an existing one fits
- [ ] No local style overrides that could be achieved with Tabler classes
- [ ] Text casing follows the convention (Title Case for buttons/tabs/headers)
- [ ] Master-data table rows are clickable with `cursor-pointer`, `tabindex="0"`, `role="button"`, and keyboard handlers
- [ ] Action cells use `@click.stop` to prevent row-click double-trigger

## Data Access Rules

- **Components must not call `gql()` directly.** All API calls go through Pinia store actions.
- **Stores are the service layer.** Each store owns its domain's GraphQL queries, mutations, loading state, and error handling.
- **Components handle presentation only**: rendering data from stores, capturing user input, and dispatching store actions.
- **Handle all states explicitly**: every data-fetching view must handle loading, empty, and error states. Use the standard loading/empty patterns from the Tabler conventions above.
- **Reload on navigation**: Reload data from the server on tab switch or route entry. Don't serve stale local state.
