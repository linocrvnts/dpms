# GC Dental System — Admin Dashboard

A dental clinic management system built with **Vue 3**, **Vite**, **Pinia**, and **Tabler Core 1.4.0**.

---

## Tech Stack

| Layer | Library |
|---|---|
| Framework | Vue 3.5 (Composition API, `<script setup>`) |
| Build | Vite 6 |
| State | Pinia 2 |
| Routing | Vue Router 4 |
| UI | Tabler Core 1.4.0 (Bootstrap 5) |
| Icons | Tabler Icons (webfont) |
| Date picker | Litepicker 2 |

---

## Getting Started

```bash
# Install dependencies
npm install

# Start development server
npm run dev

# Build for production
npm run build

# Preview production build
npm run preview
```

Open [http://localhost:5173](http://localhost:5173) and sign in with any email and password.

---

## Project Structure

```
src/
├── assets/
│   └── css/
│       └── main.css          # Brand overrides, Litepicker theme, navbar hover
├── components/
│   ├── icons/
│   │   └── ToothIcon.vue     # Inline tooth SVG
│   ├── layout/
│   │   ├── AppSidebar.vue    # Vertical nav, collapsible, mobile toggle
│   │   ├── AppNavbar.vue     # Top bar — dark mode, notifications, user menu
│   │   └── AppFooter.vue     # Footer with links
│   └── ui/
│       ├── AppDatePicker.vue # Litepicker wrapper with v-model
│       ├── AppModal.vue      # Reusable modal wrapper
│       ├── AppPagination.vue # Tabler-consistent pagination
│       ├── PageHeader.vue    # Page title + pretitle + actions slot
│       ├── StatusBadge.vue   # Maps status strings to Tabler badge colours
│       └── TableDropdown.vue # Vue-native row action dropdown
├── composables/
│   ├── useDropdown.js        # Click-outside dropdown state
│   └── usePagination.js      # Paginate any reactive array
├── layouts/
│   ├── AuthLayout.vue        # Bare layout for sign-in / sign-up
│   └── DashboardLayout.vue   # Sidebar + navbar + footer wrapper
├── router/
│   └── index.js              # Routes with auth guard
├── stores/
│   ├── auth.js               # Login / logout, localStorage persistence
│   ├── appointments.js       # Appointments data + actions
│   ├── patients.js           # Patients data + actions
│   └── ui.js                 # Sidebar collapsed state
└── views/
    ├── auth/
    │   ├── SignInView.vue
    │   ├── SignUpView.vue
    │   └── ForgotPasswordView.vue
    ├── DashboardView.vue      # KPIs, today's schedule, quick actions
    ├── AppointmentsView.vue   # Filterable table + new appointment modal
    ├── PatientsView.vue       # Patient directory + add patient modal
    ├── TreatmentsView.vue     # Treatment catalogue (card grid)
    ├── BillingView.vue        # Invoices table + billing summary
    ├── StaffView.vue          # Staff directory (card grid)
    ├── InventoryView.vue      # Supply inventory with stock alerts
    ├── ReportsView.vue        # Analytics overview
    ├── ActivityView.vue       # Audit log / activity history
    └── SettingsView.vue       # Clinic settings
```

---

## Routes

| Path | View | Auth |
|---|---|---|
| `/sign-in` | SignInView | Public |
| `/sign-up` | SignUpView | Public |
| `/forgot-password` | ForgotPasswordView | Public |
| `/app/dashboard` | DashboardView | ✓ |
| `/app/appointments` | AppointmentsView | ✓ |
| `/app/patients` | PatientsView | ✓ |
| `/app/treatments` | TreatmentsView | ✓ |
| `/app/billing` | BillingView | ✓ |
| `/app/staff` | StaffView | ✓ |
| `/app/inventory` | InventoryView | ✓ |
| `/app/reports` | ReportsView | ✓ |
| `/app/activity` | ActivityView | ✓ |
| `/app/settings` | SettingsView | ✓ |

---

## Key Patterns

**Authentication** — `useAuthStore` handles login/logout with `localStorage` persistence. The router guard redirects unauthenticated users to `/sign-in`.

**Dropdowns** — All dropdowns (navbar notifications, user menu, table row actions, mobile sidebar user) use the `useDropdown` composable — no Bootstrap JS required.

**Pagination** — `usePagination(items, perPage)` takes any reactive array and returns a paginated slice plus navigation helpers. Reset to page 1 automatically when filters change via `watch(filtered, reset)`.

**Dark mode** — Follows Tabler's pattern: two nav-link elements with `hide-theme-dark` / `hide-theme-light` CSS classes. Theme persisted to `localStorage` under `tabler-theme` and applied before Vue mounts via an inline script in `index.html`.

**Sidebar collapse** — `useUiStore.sidebarCollapsed` drives both the sidebar width and the page-wrapper margin. Collapsed width is derived from Tabler's actual values: `calc(1rem + 1.25rem + 1rem)` = `3.25rem`.

---

## Customisation

- **Brand colour** — change `--tblr-primary` in `src/assets/css/main.css`
- **Clinic name** — global find/replace `GC Dental System`
- **Logo** — replace `ToothIcon.vue` with your own SVG or `<img>`
- **Per-page count** — change the second argument to `usePagination(items, 10)`
