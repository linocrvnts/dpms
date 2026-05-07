<template>
  <header class="navbar navbar-expand-lg d-none d-lg-flex page-navbar">
    <div class="container-xl">

      <!-- Global search -->
      <div class="nav-item position-relative me-auto" ref="searchRef" style="min-width: 20rem; max-width: 28rem; flex: 1;">
        <div class="input-icon">
          <span class="input-icon-addon">
            <i v-if="!searchState.loading.value" class="icon ti ti-search"></i>
            <span v-else class="spinner-border spinner-border-sm" role="status"></span>
          </span>
          <input
            ref="searchInputRef"
            type="text"
            class="form-control form-control-rounded"
            placeholder="Search patients…"
            aria-label="Search patients"
            :value="searchState.query.value"
            @input="onSearchInput"
            @focus="showResults = true"
            @keydown.down.prevent="highlightNext"
            @keydown.up.prevent="highlightPrev"
            @keydown.enter.prevent="selectHighlighted"
            @keydown.escape="closeSearch"
          />
          <span v-if="searchState.query.value" class="input-icon-addon" style="right: 0; left: auto; cursor: pointer;" @click="clearSearch">
            <i class="ti ti-x"></i>
          </span>
        </div>

        <!-- Results dropdown -->
        <div
          v-show="showResults && (searchState.results.value.length || searchState.loading.value || searchState.error.value)"
          class="dropdown-menu show w-100"
          style="top: 100%; left: 0; max-height: 24rem; overflow-y: auto;"
        >
          <!-- Error state -->
          <div v-if="searchState.error.value" class="dropdown-item text-danger disabled">
            <i class="icon ti ti-alert-circle me-2"></i>{{ searchState.error.value }}
          </div>

          <!-- Results -->
          <a
            v-for="(patient, idx) in searchState.results.value"
            :key="patient.id"
            href="#"
            class="dropdown-item d-flex align-items-center gap-2"
            :class="{ active: highlightedIndex === idx }"
            @click.prevent="goToPatient(patient)"
            @mouseenter="highlightedIndex = idx"
          >
            <UserAvatar
              :thumbnail-url="patient.photoThumbnailUrl"
              :name="patientFullName(patient)"
              size="sm"
            />
            <div class="flex-fill overflow-hidden">
              <div class="text-truncate fw-medium">{{ patientFullName(patient) }}</div>
              <small v-if="patient.phone" class="text-secondary">{{ patient.phone }}</small>
            </div>
          </a>

          <!-- Loading more / has more -->
          <div v-if="searchState.loading.value && !searchState.results.value.length" class="dropdown-item text-secondary disabled">
            Searching…
          </div>

          <!-- No results -->
          <div v-if="!searchState.loading.value && !searchState.error.value && searchState.query.value.length >= 2 && !searchState.results.value.length" class="dropdown-item text-secondary disabled">
            No patients found.
          </div>
        </div>
      </div>

      <div class="navbar-nav flex-row ms-auto align-items-center gap-1">

        <!-- Theme toggle -->
        <div class="nav-item">
          <a href="#" class="nav-link px-0 justify-content-center"
             @click.prevent="ui.setTheme(ui.isDark ? 'light' : 'dark')"
             :title="ui.isDark ? 'Enable light mode' : 'Enable dark mode'"
             :aria-label="ui.isDark ? 'Enable light mode' : 'Enable dark mode'">
            <i :class="`icon ti ti-${ui.isDark ? 'sun' : 'moon'}`"></i>
          </a>
        </div>

        <!-- Notifications -->
        <div class="nav-item position-relative" ref="notifRef">
          <a href="#"
             class="nav-link px-0 position-relative justify-content-center"
             @click.prevent="notifDropdown.toggle()"
             :aria-label="`Notifications${ui.notifications.length ? ` (${ui.notifications.length})` : ''}`"
             :aria-expanded="notifDropdown.isOpen.value"
             title="Notifications">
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
        <div class="nav-item position-relative" ref="userRef">
          <a href="#" class="nav-link d-flex lh-1 text-reset p-0 ps-2"
             @click.prevent="userDropdown.toggle()"
             aria-label="Open user menu"
             :aria-expanded="userDropdown.isOpen.value">
            <UserAvatar
              :thumbnail-url="auth.user?.avatarThumbnailUrl"
              :original-url="auth.user?.avatarUrl"
              :name="auth.user?.name ?? ''"
            />
            <div class="d-none d-xl-block ps-2">
              <div>{{ auth.user?.name }}</div>
              <div class="mt-1 small text-secondary">{{ auth.user?.role?.replace(/^\w/, c => c.toUpperCase()) }}</div>
            </div>
          </a>
          <div v-show="userDropdown.isOpen.value"
               class="dropdown-menu dropdown-menu-end dropdown-menu-arrow show"
               style="top: 100%; right: 0;">
            <RouterLink to="/settings?tab=account" class="dropdown-item" @click="userDropdown.close()">
              <i class="ti ti-user dropdown-item-icon"></i> Profile
            </RouterLink>
            <RouterLink to="/settings" class="dropdown-item" @click="userDropdown.close()">
              <i class="ti ti-settings dropdown-item-icon"></i> Settings
            </RouterLink>
            <div class="dropdown-divider"></div>
            <a href="#" class="dropdown-item text-danger" @click.prevent="handleLogout">
              <i class="ti ti-logout dropdown-item-icon"></i> Sign out
            </a>
          </div>
        </div>

      </div>
    </div>
  </header>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue'
import { RouterLink, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { useUiStore } from '@/stores/ui'
import { useDropdown } from '@/composables/useDropdown'
import { useRemoteSearch } from '@/composables/useRemoteSearch'
import { gql } from '@/lib/gqlClient'
import UserAvatar from '@/components/ui/UserAvatar.vue'
import NotificationDropdown from '@/components/ui/NotificationDropdown.vue'

const router = useRouter()
const auth   = useAuthStore()
const ui     = useUiStore()

const notifRef = ref(null)
const userRef  = ref(null)

const notifDropdown = useDropdown(notifRef)
const userDropdown  = useDropdown(userRef)

// ── Global search ───────────────────────────────────────────────────────────

const SEARCH_PATIENTS_QUERY = `
  query SearchPatients($filter: PatientFilter) {
    patients(filter: $filter) {
      total page pageSize
      items {
        id firstName middleName lastName suffix nickname
        phone photoThumbnailUrl
      }
    }
  }
`

const searchRef      = ref(null)
const searchInputRef = ref(null)
const showResults    = ref(false)
const highlightedIndex = ref(-1)

const searchState = useRemoteSearch({
  searchFn: async (query, page, pageSize) => {
    const data = await gql(SEARCH_PATIENTS_QUERY, {
      filter: { search: query, page, pageSize },
    })
    const p = data.patients
    return { items: p.items, total: p.total, page: p.page, pageSize: p.pageSize }
  },
  minChars: 2,
  debounceMs: 300,
  pageSize: 8,
})

function onSearchInput(e) {
  highlightedIndex.value = -1
  showResults.value = true
  searchState.search(e.target.value)
}

function clearSearch() {
  searchState.reset()
  showResults.value = false
  highlightedIndex.value = -1
  searchInputRef.value?.focus()
}

function closeSearch() {
  showResults.value = false
  highlightedIndex.value = -1
}

function highlightNext() {
  const len = searchState.results.value.length
  if (len === 0) return
  highlightedIndex.value = (highlightedIndex.value + 1) % len
}

function highlightPrev() {
  const len = searchState.results.value.length
  if (len === 0) return
  highlightedIndex.value = (highlightedIndex.value - 1 + len) % len
}

function selectHighlighted() {
  if (highlightedIndex.value >= 0 && highlightedIndex.value < searchState.results.value.length) {
    goToPatient(searchState.results.value[highlightedIndex.value])
  }
}

function goToPatient(patient) {
  closeSearch()
  searchState.reset()
  router.push({ name: 'patient-edit', params: { id: patient.id } })
}

function patientFullName(p) {
  return [p.firstName, p.middleName, p.lastName, p.suffix].filter(Boolean).join(' ')
}

// Click outside to close search results
function onClickOutsideSearch(e) {
  if (searchRef.value && !searchRef.value.contains(e.target)) {
    closeSearch()
  }
}

// Keyboard shortcut: Ctrl+K / Cmd+K to focus search
function onGlobalKeydown(e) {
  if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
    e.preventDefault()
    searchInputRef.value?.focus()
    showResults.value = true
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', onClickOutsideSearch, true)
  document.addEventListener('keydown', onGlobalKeydown)
})
onUnmounted(() => {
  document.removeEventListener('pointerdown', onClickOutsideSearch, true)
  document.removeEventListener('keydown', onGlobalKeydown)
})

// ── User menu / notifications ───────────────────────────────────────────────

async function handleLogout() {
  userDropdown.close()
  await auth.logout()
  router.push({ name: 'sign-in' })
}
</script>

<style scoped>
.form-control-rounded {
  border-radius: 50rem;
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
</style>
