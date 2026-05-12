<template>
  <aside class="navbar navbar-vertical navbar-expand-lg navbar-transparent">
    <div class="container-fluid">

      <!-- Toggler (visible below lg) -->
      <button
        class="navbar-toggler"
        type="button"
        :aria-expanded="menuOpen"
        aria-controls="sidebar-menu"
        aria-label="Toggle navigation"
        @click="menuOpen = !menuOpen"
      >
        <span class="navbar-toggler-icon"></span>
      </button>

      <!-- Brand -->
      <RouterLink to="/dashboard" class="navbar-brand sidebar-brand">
        <LogoFull class="navbar-brand-image" aria-hidden="true" />
      </RouterLink>

      <!--
        Mobile-only user controls (d-lg-none): shown in the sidebar header row
        on small screens, matching Tabler's navbar-side class="d-lg-none" pattern.
      -->
      <div class="navbar-nav flex-row d-lg-none">

        <!-- Theme toggle -->
        <div class="nav-item">
          <a v-if="!ui.isDark" href="#" class="nav-link px-0 justify-content-center" title="Enable dark mode"
             @click.prevent="ui.setTheme('dark')" aria-label="Enable dark mode">
            <i class="icon ti ti-moon"></i>
          </a>
          <a v-else href="#" class="nav-link px-0 justify-content-center" title="Enable light mode"
             @click.prevent="ui.setTheme('light')" aria-label="Enable light mode">
            <i class="icon ti ti-sun"></i>
          </a>
        </div>

        <!-- Notifications -->
        <div class="nav-item position-relative" ref="notifRef">
          <a href="#" class="nav-link px-0 position-relative justify-content-center"
             @click.prevent="notifDropdown.toggle()"
             aria-label="Show notifications"
             :aria-expanded="notifDropdown.isOpen.value">
            <i class="icon ti ti-bell"></i>
            <span v-if="ui.notifications.length" class="notif-count">{{ ui.notifications.length }}</span>
          </a>
          <div v-show="notifDropdown.isOpen.value"
               class="dropdown-menu dropdown-menu-arrow dropdown-menu-end dropdown-menu-card show"
               style="min-width: 20rem; top: 100%; right: 0;">
            <NotificationDropdown
              :notifications="ui.notifications"
              @dismiss="ui.dismissNotification"
            />
          </div>
        </div>

        <!-- User menu -->
        <div class="nav-item position-relative" ref="mobileUserRef">
          <a href="#" class="nav-link d-flex lh-1 p-0 px-2"
             @click.prevent="mobileUserDropdown.toggle()"
             aria-label="Open user menu"
             :aria-expanded="mobileUserDropdown.isOpen.value">
            <UserAvatar
              :thumbnail-url="auth.user?.avatarThumbnailUrl"
              :original-url="auth.user?.avatarUrl"
              :name="auth.user?.name ?? ''"
            />
          </a>
          <div v-show="mobileUserDropdown.isOpen.value"
               class="dropdown-menu dropdown-menu-end dropdown-menu-arrow show"
               style="top: 100%; right: 0;">
            <RouterLink to="/settings?tab=account" class="dropdown-item" @click="mobileUserDropdown.close()">
              <i class="ti ti-user dropdown-item-icon"></i> Profile
            </RouterLink>
            <RouterLink to="/settings" class="dropdown-item" @click="mobileUserDropdown.close()">
              <i class="ti ti-settings dropdown-item-icon"></i> Settings
            </RouterLink>
            <div class="dropdown-divider"></div>
            <a href="#" class="dropdown-item text-danger" @click.prevent="handleLogout">
              <i class="ti ti-logout dropdown-item-icon"></i> Sign out
            </a>
          </div>
        </div>

      </div><!-- /.navbar-nav.d-lg-none -->

      <!-- Collapsible nav menu — always visible on desktop, toggled on mobile -->
      <Transition
        @enter="onEnter"
        @after-enter="onAfterEnter"
        @leave="onLeave"
        @after-leave="onAfterLeave"
      >
        <div v-if="isDesktop || menuOpen" class="navbar-collapse sidebar-layout" id="sidebar-menu">

        <!-- Scrollable navigation area -->
        <div class="sidebar-nav-scroll">
        <ul class="navbar-nav pt-lg-3">

          <!-- Dashboard -->
          <li class="nav-item" :class="{ active: isActive('/dashboard') }">
            <RouterLink to="/dashboard" class="nav-link" @click="menuOpen = false">
              <span class="nav-link-icon d-md-none d-lg-inline-block"><i class="icon ti ti-layout-dashboard"></i></span>
              <span class="nav-link-title">Dashboard</span>
            </RouterLink>
          </li>

          <!-- Clinical -->
          <li class="nav-item">
            <div class="nav-section-label">Clinical</div>
          </li>
          <li v-for="item in clinicalItems" :key="item.name"
              class="nav-item" :class="{ active: isActive(item.to) }">
            <RouterLink :to="item.to" class="nav-link" @click="menuOpen = false">
              <span class="nav-link-icon d-md-none d-lg-inline-block"><i :class="`icon ti ti-${item.icon}`"></i></span>
              <span class="nav-link-title">{{ item.label }}</span>
            </RouterLink>
          </li>

          <!-- Finance -->
          <li class="nav-item">
            <div class="nav-section-label">Finance</div>
          </li>
          <li v-for="item in financeItems" :key="item.name"
              class="nav-item" :class="{ active: isActive(item.to) }">
            <RouterLink :to="item.to" class="nav-link" @click="menuOpen = false">
              <span class="nav-link-icon d-md-none d-lg-inline-block"><i :class="`icon ti ti-${item.icon}`"></i></span>
              <span class="nav-link-title">{{ item.label }}</span>
            </RouterLink>
          </li>

          <!-- Team -->
          <li class="nav-item">
            <div class="nav-section-label">Team</div>
          </li>
          <li v-for="item in teamItems" :key="item.name"
              class="nav-item" :class="{ active: isActive(item.to) }">
            <RouterLink :to="item.to" class="nav-link" @click="menuOpen = false">
              <span class="nav-link-icon d-md-none d-lg-inline-block"><i :class="`icon ti ti-${item.icon}`"></i></span>
              <span class="nav-link-title">{{ item.label }}</span>
            </RouterLink>
          </li>

          <!-- Inventory -->
          <li class="nav-item">
            <div class="nav-section-label">Inventory</div>
          </li>
          <li v-for="item in inventoryItems" :key="item.name"
              class="nav-item" :class="{ active: isActive(item.to) }">
            <RouterLink :to="item.to" class="nav-link" @click="menuOpen = false">
              <span class="nav-link-icon d-md-none d-lg-inline-block"><i :class="`icon ti ti-${item.icon}`"></i></span>
              <span class="nav-link-title">{{ item.label }}</span>
            </RouterLink>
          </li>

          <!-- Insights -->
          <li class="nav-item">
            <div class="nav-section-label">Insights</div>
          </li>
          <li v-for="item in insightsItems" :key="item.name"
              class="nav-item" :class="{ active: isActive(item.to) }">
            <RouterLink :to="item.to" class="nav-link" @click="menuOpen = false">
              <span class="nav-link-icon d-md-none d-lg-inline-block"><i :class="`icon ti ti-${item.icon}`"></i></span>
              <span class="nav-link-title">{{ item.label }}</span>
            </RouterLink>
          </li>

        </ul>
        </div><!-- /.sidebar-nav-scroll -->

      </div><!-- /.collapse -->
      </Transition>

    </div>
  </aside>
</template>

<script setup>
import { ref, onMounted, onUnmounted, nextTick } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { useUiStore } from '@/stores/ui'
import { useDropdown } from '@/composables/useDropdown'
import LogoFull from '@/components/icons/LogoFull.vue'
import UserAvatar from '@/components/ui/UserAvatar.vue'
import NotificationDropdown from '@/components/ui/NotificationDropdown.vue'

const route  = useRoute()
const router = useRouter()
const auth   = useAuthStore()
const ui     = useUiStore()

const menuOpen  = ref(false)
const isDesktop = ref(window.innerWidth >= 992)

// Track whether a breakpoint crossing is in progress so the transition
// hooks can skip animation on resize (only animate on user toggle).
let resizing = false

const onResize = () => {
  resizing = true
  isDesktop.value = window.innerWidth >= 992
  // Clear the flag after Vue has flushed the DOM update
  nextTick(() => { resizing = false })
}
onMounted(()   => window.addEventListener('resize', onResize))
onUnmounted(() => window.removeEventListener('resize', onResize))

// ── Nav items ─────────────────────────────────────────────────
const clinicalItems = [
  { name: 'appointments', label: 'Appointments', icon: 'calendar',       to: '/appointments' },
  { name: 'patients',     label: 'Patients',     icon: 'users',          to: '/patients'     },
  { name: 'treatments',   label: 'Treatments',   icon: 'dental',         to: '/treatments'   },
]

const financeItems = [
  { name: 'billing',       label: 'Billing',       icon: 'receipt',        to: '/billing'       },
  { name: 'cash-register', label: 'Cash Register', icon: 'cash',           to: '/cash-register' },
]

const teamItems = [
  { name: 'staff',      label: 'Staff',      icon: 'stethoscope',    to: '/staff'      },
  { name: 'attendance', label: 'Attendance', icon: 'calendar-check', to: '/attendance' },
  { name: 'payroll',    label: 'Payroll',    icon: 'wallet',         to: '/payroll'    },
]

const inventoryItems = [
  { name: 'inventory', label: 'Stock & Transfers', icon: 'package', to: '/inventory' },
]

const insightsItems = [
  { name: 'reports',  label: 'Reports',  icon: 'chart-bar', to: '/reports'  },
  { name: 'activity', label: 'Activity', icon: 'clock',     to: '/activity' },
]

function isActive(path) {
  if (path.includes('?')) {
    // For query-param links, match both path and query
    const [p, q] = path.split('?')
    return route.path.startsWith(p) && route.fullPath.includes(q)
  }
  return route.path.startsWith(path)
}

// ── Dropdowns ─────────────────────────────────────────────────
const notifRef           = ref(null)
const mobileUserRef      = ref(null)

const notifDropdown          = useDropdown(notifRef)
const mobileUserDropdown     = useDropdown(mobileUserRef)

// ── Auth ──────────────────────────────────────────────────────
async function handleLogout() {
  mobileUserDropdown.close()
  await auth.logout()
  router.push({ name: 'sign-in' })
}

// ── Mobile collapse animation (matches Bootstrap's height transition) ──────
// Only animate below lg — on desktop the sidebar is position:fixed so
// v-show toggling is fine without animation.
function onEnter(el) {
  if (isDesktop.value || resizing) return
  el.style.overflow = 'hidden'
  el.style.height   = '0'
  el.offsetHeight // force reflow
  el.style.transition = 'height 0.35s ease'
  el.style.height     = el.scrollHeight + 'px'
}

function onAfterEnter(el) {
  el.style.transition = ''
  el.style.overflow   = ''
  el.style.height     = ''
}

function onLeave(el) {
  if (isDesktop.value || resizing) return
  el.style.overflow   = 'hidden'
  el.style.height     = el.scrollHeight + 'px'
  el.offsetHeight // force reflow
  el.style.transition = 'height 0.35s ease'
  el.style.height     = '0'
}

function onAfterLeave(el) {
  el.style.transition = ''
  el.style.overflow   = ''
  el.style.height     = ''
}
</script>

<style scoped>
.nav-section-label {
  font-size: 0.625rem;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--tblr-secondary);
  padding: 0.75rem 1rem 0.25rem;
  display: block;
}

.notif-count {
  position: absolute;
  top: 2px;
  right: 0;
  transform: translate(40%, -40%);
  background: #d63939;
  color: #fff;
  font-size: 0.6rem;
  font-weight: 700;
  line-height: 1;
  min-width: 1.1rem;
  height: 1.1rem;
  border-radius: 999px;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0 0.25rem;
  pointer-events: none;
}

/*
 * Desktop sidebar layout: flex column so the nav scrolls independently
 * while the Account section stays pinned at the bottom.
 *
 * On mobile (<lg) the sidebar is not position:fixed, so the collapse
 * just flows naturally — no special flex/overflow needed.
 */
@media (min-width: 992px) {
  .sidebar-layout {
    display: flex;
    flex-direction: column;
    min-height: 0; /* allow flex child to shrink below content size */
  }

  .sidebar-nav-scroll {
    flex: 1 1 0;
    overflow-y: auto;
    min-height: 0;
    /* Thin scrollbar that blends with the sidebar */
    scrollbar-width: thin;
    scrollbar-color: rgba(0, 0, 0, 0.1) transparent;
  }

  .sidebar-nav-scroll::-webkit-scrollbar {
    width: 4px;
  }

  .sidebar-nav-scroll::-webkit-scrollbar-track {
    background: transparent;
  }

  .sidebar-nav-scroll::-webkit-scrollbar-thumb {
    background: rgba(0, 0, 0, 0.1);
    border-radius: 4px;
  }
}

/* Match the sidebar brand area background with the PageNavbar */
@media (min-width: 992px) {
  .sidebar-brand {
    background: var(--tblr-bg-surface);
    width: calc(100% + 2 * var(--tblr-gutter-x, 1.5rem));
    margin-left: calc(-1 * var(--tblr-gutter-x, 1.5rem));
    margin-right: calc(-1 * var(--tblr-gutter-x, 1.5rem));
    padding-left: var(--tblr-gutter-x, 1.5rem);
    padding-right: var(--tblr-gutter-x, 1.5rem);
    box-shadow: inset 0 -1px 0 0 var(--tblr-border-color);
  }
}

</style>
