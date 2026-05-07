---
inclusion: manual
---

# Tabler 1.4.0 Standards

Tabler-specific implementation patterns for the GC Dental System. Reference source: `tabler-core-1.4.0/`. For general UI rules and shared component conventions, see `#ui-standards.md`.

---

## Modal Patterns

### Modal Footer Layout

Standard form modal — cancel left, primary right:
```
<div class="modal-footer">
  <button type="button" class="btn me-auto" @click="close">Close</button>
  <button type="button" class="btn btn-primary" @click="save">Save Changes</button>
</div>
```

Danger/success confirmation modal — equal-width buttons in a grid:
```
<div class="modal-footer">
  <div class="w-100">
    <div class="row">
      <div class="col">
        <button class="btn w-100" @click="close">Cancel</button>
      </div>
      <div class="col">
        <button class="btn btn-danger w-100" @click="confirm">Delete</button>
      </div>
    </div>
  </div>
</div>
```

### Modal Status Bar

A colored strip at the top of the modal indicating context (success, danger, warning):
```
<div class="modal-content">
  <div class="modal-status bg-danger"></div>
  <!-- rest of modal (header, body, footer) -->
</div>
```

`modal-status` is absolutely positioned at the top of `modal-content`. It is a sibling of `modal-header`, not a child.

### Centered Confirmation Modals (Success/Danger)

For delete confirmations or success acknowledgments — no header, centered body:
```
<div class="modal-content">
  <button type="button" class="btn-close" @click="close" aria-label="Close"></button>
  <div class="modal-status bg-danger"></div>
  <div class="modal-body text-center py-4">
    <i class="icon ti ti-alert-triangle text-danger" style="font-size:3rem;"></i>
    <h3 class="mt-3">Are you sure?</h3>
    <div class="text-secondary">This action cannot be undone.</div>
  </div>
  <div class="modal-footer">
    <div class="w-100">
      <div class="row">
        <div class="col"><button class="btn w-100" @click="close">Cancel</button></div>
        <div class="col"><button class="btn btn-danger w-100" @click="confirm">Delete</button></div>
      </div>
    </div>
  </div>
</div>
```

---

## Card Header with Actions

Right-aligned action buttons in a card header use the `card-actions` class:
```
<div class="card-header">
  <h3 class="card-title">Employees</h3>
  <div class="card-actions">
    <a href="#" class="btn btn-primary">
      <i class="icon ti ti-plus me-1"></i> Add Employee
    </a>
  </div>
</div>
```

For icon-only action buttons (refresh, settings, kebab menu):
```
<div class="card-header">
  <h3 class="card-title">Activity</h3>
  <div class="card-actions btn-actions">
    <a href="#" class="btn-action"><i class="ti ti-refresh"></i></a>
    <a href="#" class="btn-action"><i class="ti ti-dots-vertical"></i></a>
  </div>
</div>
```

### Card Header with Description

```
<div class="card-header">
  <div>
    <h3 class="card-title">Title</h3>
    <p class="card-subtitle">Supporting description text.</p>
  </div>
  <div class="card-actions">
    <a href="#" class="btn btn-primary">Action</a>
  </div>
</div>
```

---

## Card Footer with Pagination

Standard pattern for paginated table cards:
```
<div class="card-footer">
  <div class="row g-2 justify-content-center justify-content-sm-between">
    <div class="col-auto d-flex align-items-center">
      <p class="m-0 text-secondary">
        Showing <strong>1 to 20</strong> of <strong>85 entries</strong>
      </p>
    </div>
    <div class="col-auto">
      <AppPagination ... />
    </div>
  </div>
</div>
```

---

## Skeleton / Placeholder Loading

Use Tabler's built-in placeholder classes instead of custom shimmer CSS. Add `placeholder-glow` to the container for the animation effect.

Card skeleton:
```
<div class="card placeholder-glow">
  <div class="card-body">
    <div class="row">
      <div class="col-auto">
        <div class="avatar avatar-rounded placeholder"></div>
      </div>
      <div class="col">
        <div class="placeholder col-9 mb-3"></div>
        <div class="placeholder placeholder-xs col-10"></div>
        <div class="placeholder placeholder-xs col-7"></div>
      </div>
    </div>
  </div>
</div>
```

Table row skeleton:
```
<tr v-if="loading" v-for="n in 5" :key="n">
  <td><span class="placeholder col-8"></span></td>
  <td><span class="placeholder col-6"></span></td>
  <td><span class="placeholder col-4"></span></td>
</tr>
```

Placeholder sizes: `placeholder-xs`, `placeholder-sm`, (default), `placeholder-lg`, `placeholder-xl`.

Use skeleton loading for initial page loads where the layout is known. Use the spinner pattern (from existing standards) for actions/refreshes where layout is unknown.

---

## Full Empty State (Tabler Pattern)

For full-page or full-card empty states (beyond the simple table row), use Tabler's `.empty` component:
```
<div class="empty">
  <div class="empty-icon">
    <i class="ti ti-mood-sad"></i>
  </div>
  <p class="empty-title">No results found</p>
  <p class="empty-subtitle text-secondary">
    Try adjusting your search or filter to find what you're looking for.
  </p>
  <div class="empty-action">
    <a href="#" class="btn btn-primary">
      <i class="icon ti ti-search me-1"></i> Search Again
    </a>
  </div>
</div>
```

Use inside a card body when the entire card content is empty. The `.empty` class provides centered flex layout with proper spacing.

---

## Dropdown Menu Conventions

### Icons in Dropdown Items

Use `dropdown-item-icon` class on the icon element:
```
<div class="dropdown-menu">
  <a class="dropdown-item" href="#">
    <i class="ti ti-edit dropdown-item-icon"></i> Edit
  </a>
  <a class="dropdown-item" href="#">
    <i class="ti ti-copy dropdown-item-icon"></i> Duplicate
  </a>
  <div class="dropdown-divider"></div>
  <a class="dropdown-item text-danger" href="#">
    <i class="ti ti-trash dropdown-item-icon"></i> Delete
  </a>
</div>
```

### Dropdown Sections

Use `dropdown-header` for group labels and `dropdown-divider` for separators:
```
<div class="dropdown-menu">
  <h6 class="dropdown-header">Actions</h6>
  <a class="dropdown-item" href="#">Edit</a>
  <a class="dropdown-item" href="#">Duplicate</a>
  <div class="dropdown-divider"></div>
  <h6 class="dropdown-header">Danger Zone</h6>
  <a class="dropdown-item text-danger" href="#">Delete</a>
</div>
```

### Danger Items

Use `text-danger` class on the anchor, not a custom color:
```
<a class="dropdown-item text-danger" href="#">Delete user</a>
```

---

## Steps / Wizard Progress

### Horizontal Steps

```
<ul class="steps steps-green steps-counter">
  <li class="step-item">Personal Info</li>
  <li class="step-item active">Medical History</li>
  <li class="step-item">Dental Chart</li>
  <li class="step-item">Consent</li>
</ul>
```

- `steps-counter` adds numbered circles automatically
- `steps-{color}` sets the active color (green, primary, etc.)
- `active` marks the current step; items before it appear completed

### Vertical Steps (Timeline-style)

```
<ul class="steps steps-vertical">
  <li class="step-item">
    <div class="h4 m-0">Order received</div>
    <div class="text-secondary">Description text</div>
  </li>
  <li class="step-item active">
    <div class="h4 m-0">Processing</div>
    <div class="text-secondary">Currently in progress</div>
  </li>
  <li class="step-item">
    <div class="h4 m-0">Completed</div>
    <div class="text-secondary">Pending</div>
  </li>
</ul>
```

---

## Form Spacing

### Vertical Form Fields

Tabler 1.4.0 uses the `space-y` utility class on the form or a wrapper div for consistent vertical spacing between fields. This replaces manual `mb-3` on each field group:
```
<form class="space-y">
  <div>
    <label class="form-label">First Name</label>
    <input type="text" class="form-control">
  </div>
  <div>
    <label class="form-label">Last Name</label>
    <input type="text" class="form-control">
  </div>
</form>
```

For multi-column form layouts, use `row` with `g-3` or `g-4` gap:
```
<div class="row g-3">
  <div class="col-md-6">
    <label class="form-label">First Name</label>
    <input type="text" class="form-control">
  </div>
  <div class="col-md-6">
    <label class="form-label">Last Name</label>
    <input type="text" class="form-control">
  </div>
</div>
```

### Form Label with Description

```
<label class="form-label">Textarea <span class="form-label-description">56/100</span></label>
<textarea class="form-control" rows="4"></textarea>
```

### Required Fields

```
<label class="form-label required">Email</label>
<input type="email" class="form-control">
```

The `required` class adds a red asterisk via CSS. Do not manually add `*` characters.

---

## Button Variants (Extended)

### Sizes

- Small: `btn btn-sm btn-primary`
- Default: `btn btn-primary`
- Large: `btn btn-lg btn-primary`

### Icon-Only Buttons

Use `btn-icon` class. Always include `aria-label` for accessibility:
```
<a href="#" class="btn btn-icon btn-ghost-secondary" aria-label="Edit">
  <i class="ti ti-edit"></i>
</a>
```

### Outline Buttons

```
<a href="#" class="btn btn-outline btn-primary">Outline Primary</a>
```

### Button List (Spacing)

Wrap multiple buttons in `btn-list` for consistent gap spacing:
```
<div class="btn-list">
  <a href="#" class="btn btn-primary">Save</a>
  <a href="#" class="btn">Cancel</a>
</div>
```

For right-aligned button lists:
```
<div class="btn-list justify-content-end">
  <a href="#" class="btn">Cancel</a>
  <a href="#" class="btn btn-primary">Submit</a>
</div>
```

### Action Buttons (Minimal)

Small icon-only buttons for inline actions (table rows, card headers):
```
<div class="btn-actions">
  <a class="btn-action"><i class="ti ti-edit"></i></a>
  <a class="btn-action"><i class="ti ti-trash"></i></a>
</div>
```

---

## Card Sizes

- `card-sm` — compact padding (1rem), use for stat cards and KPI widgets
- `card-md` — medium padding (2.5rem on md+), use for wizard/onboarding cards
- `card-lg` — large padding (4rem on lg+), use for centered content cards

```
<div class="card card-sm">
  <div class="card-body">Compact content</div>
</div>
```

---

## Table Sorting

Sortable column headers use a `<button>` with `table-sort` class inside `<th>`:
```
<th>
  <button class="table-sort" :class="{ asc: sortDir === 'asc', desc: sortDir === 'desc' }"
          @click="toggleSort('name')">
    Name
  </button>
</th>
```

The `table-sort` class adds a sort indicator icon via CSS pseudo-element. Add `asc` or `desc` class to show direction.

---

## Table with Selectable Rows

For bulk-action tables with checkboxes:
```
<table class="table table-vcenter table-selectable card-table">
  <thead>
    <tr>
      <th class="w-1">
        <input class="form-check-input m-0 align-middle" type="checkbox"
               aria-label="Select all" @change="toggleAll">
      </th>
      <th>Name</th>
      ...
    </tr>
  </thead>
  <tbody>
    <tr v-for="item in items" :key="item.id">
      <td>
        <input class="form-check-input m-0 align-middle table-selectable-check"
               type="checkbox" :checked="isSelected(item.id)"
               @change="toggleSelect(item.id)" aria-label="Select row">
      </td>
      <td>{{ item.name }}</td>
      ...
    </tr>
  </tbody>
</table>
```

When a row's checkbox is checked, Tabler applies `table-active-bg` to the row. Use `.on-checked` / `.on-unchecked` classes to toggle visibility of action buttons vs. content.

---

## Progress Bars

### Standard Progress

```
<div class="progress">
  <div class="progress-bar bg-primary" style="width: 45%" role="progressbar"
       aria-valuenow="45" aria-valuemin="0" aria-valuemax="100">
    <span class="visually-hidden">45% Complete</span>
  </div>
</div>
```

### Thin Progress (Tables, Cards)

```
<div class="progress progress-sm">
  <div class="progress-bar bg-success" style="width: 72%"></div>
</div>
```

### Card-Bottom Progress

A thin progress bar at the bottom of a card:
```
<div class="card">
  <div class="card-body">...</div>
  <div class="progress progress-sm card-progress">
    <div class="progress-bar bg-primary" style="width: 38%"></div>
  </div>
</div>
```

### Indeterminate Progress

```
<div class="progress">
  <div class="progress-bar progress-bar-indeterminate bg-primary"></div>
</div>
```

---

## Status Dots

Inline status indicators (e.g., online/offline, active/inactive):
```
<span class="status-dot status-green"></span>
<span class="status-dot status-red status-dot-animated"></span>
```

Combined with text using the `status` component:
```
<span class="status status-green">
  <span class="status-dot"></span>
  Online
</span>
```

---

## Offcanvas (Slide-Out Panels)

For side panels (filters, detail views, mobile menus):
```
<div class="offcanvas offcanvas-end" tabindex="-1" id="offcanvasFilters"
     aria-labelledby="offcanvasFiltersLabel">
  <div class="offcanvas-header">
    <h2 class="offcanvas-title" id="offcanvasFiltersLabel">Filters</h2>
    <button type="button" class="btn-close" data-bs-dismiss="offcanvas" aria-label="Close"></button>
  </div>
  <div class="offcanvas-body">
    <!-- filter form content -->
  </div>
</div>
```

Directions: `offcanvas-start` (left), `offcanvas-end` (right), `offcanvas-top`, `offcanvas-bottom`.

---

## Alert Variants (Extended)

### Alert with Title and Description

```
<div class="alert alert-danger alert-dismissible" role="alert">
  <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
  <div>
    <h4 class="alert-heading">Validation failed</h4>
    <div class="alert-description">Please correct the following errors before saving.</div>
  </div>
  <a class="btn-close" @click="dismiss" aria-label="close"></a>
</div>
```

### Important Alerts (Filled Background)

For high-visibility alerts, add `alert-important` — fills the background with the alert color:
```
<div class="alert alert-important alert-danger alert-dismissible" role="alert">
  <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
  <div>Critical system error. Contact support immediately.</div>
  <a class="btn-close" @click="dismiss" aria-label="close"></a>
</div>
```

### Default Alert Icon Mapping

| Type | Icon |
|------|------|
| `success` | `ti-check` |
| `warning` | `ti-alert-triangle` |
| `danger` | `ti-alert-circle` |
| `info` | `ti-info-circle` |

---

## Segmented Navigation (Toggle Tabs)

An alternative to pills for small option groups (e.g., view mode toggle, period selector):
```
<nav class="nav nav-segmented" role="tablist">
  <button class="nav-link active" role="tab">Day</button>
  <button class="nav-link" role="tab">Week</button>
  <button class="nav-link" role="tab">Month</button>
</nav>
```

Use for 2–5 options where only one is active. For more options, use standard tabs.

---

## Card Status Variants

Three positions available — all are child divs inside the card:

```
<!-- Top status (full-width colored strip at top) -->
<div class="card">
  <div class="card-status-top bg-primary"></div>
  <div class="card-body">...</div>
</div>

<!-- Bottom status -->
<div class="card">
  <div class="card-body">...</div>
  <div class="card-status-bottom bg-success"></div>
</div>

<!-- Start (left side) status -->
<div class="card">
  <div class="card-status-start bg-warning"></div>
  <div class="card-body">...</div>
</div>
```

---

## Responsive Tables (Mobile)

For tables that should stack on mobile, add `table-mobile-md` (stacks below `md` breakpoint):
```
<table class="table table-vcenter table-mobile-md card-table">
```

Each `<td>` needs a `data-label` attribute for the mobile header:
```
<td data-label="Name">{{ item.name }}</td>
<td data-label="Status"><StatusBadge :status="item.status" /></td>
<td data-label="Amount">₱{{ formatMoney(item.amount) }}</td>
```

---

## Truncated Table Cells

For long text in a table column that should truncate with ellipsis:
```
<td class="td-truncate">
  <span class="text-truncate">Very long description text that should be cut off...</span>
</td>
```

`td-truncate` sets `max-width: 1px; width: 100%` which enables `text-truncate` to work inside table cells.

---

## Input Groups (Flat Style)

Tabler's flat input group removes the border between prepend/append and the input:
```
<div class="input-group input-group-flat">
  <span class="input-group-text"><i class="icon ti ti-search"></i></span>
  <input type="text" class="form-control" placeholder="Search...">
  <span class="input-group-text">
    <kbd>Ctrl + K</kbd>
  </span>
</div>
```

Use `input-group-flat` for search bars and read-only display inputs. Use standard `input-group` for form fields with prefixes/suffixes (₱, kg, etc.).

---

## List Groups Inside Cards

For navigation lists or settings menus inside cards:
```
<div class="card">
  <div class="card-body">
    <h4 class="subheader">Settings</h4>
    <div class="list-group list-group-transparent">
      <a href="#" class="list-group-item list-group-item-action d-flex align-items-center active">
        My Account
      </a>
      <a href="#" class="list-group-item list-group-item-action d-flex align-items-center">
        Notifications
      </a>
      <a href="#" class="list-group-item list-group-item-action d-flex align-items-center">
        Billing
      </a>
    </div>
  </div>
</div>
```

`list-group-transparent` removes the background and borders for a clean sidebar look.

---

## DO / DO NOT

**DO:**
- Use `card-actions` for right-aligned header buttons (not manual `ms-auto` on individual elements)
- Use `btn-list` to wrap multiple buttons for consistent spacing
- Use `btn-icon` + `aria-label` for icon-only buttons
- Use `placeholder-glow` + `placeholder` classes for skeleton loading
- Use `table-sort` buttons in `<th>` for sortable columns
- Use `dropdown-item-icon` class on icons inside dropdown items
- Use `space-y` on forms for vertical field spacing
- Use `input-group-flat` for search inputs
- Use `w-100` wrapper with `row > col + col` for equal-width modal footer buttons
- Use `modal-status` as a direct child of `modal-content` for colored status bars
- Use `list-group-transparent` for sidebar navigation lists

**DO NOT:**
- Put `modal-status` inside `modal-header` or `modal-body` (it's a sibling at `modal-content` level)
- Use manual margin classes (`mb-3`) on every form field when `space-y` achieves the same result
- Create custom shimmer/skeleton CSS when `placeholder-glow` exists
- Use `<th @click>` for sorting — use a `<button class="table-sort">` inside `<th>`
- Add inline `style="gap: ..."` when `btn-list` or `btn-actions` provides the spacing
- Use `progress` without `role="progressbar"` and `aria-value*` attributes
