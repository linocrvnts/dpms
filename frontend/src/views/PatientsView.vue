<template>
  <PageHeader title="Patients" pretitle="Clinical">
    <template #actions>
      <RouterLink :to="{ name: 'patient-new' }" class="btn btn-primary">
        <i class="icon ti ti-user-plus me-1"></i> Add Patient
      </RouterLink>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Error alert -->
      <div v-if="store.error" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ store.error }}</div>
        <a class="btn-close" @click="store.error = ''" aria-label="close"></a>
      </div>

      <!-- ── All Patients tab ──────────────────────────────────────────── -->
      <!--
        Follows the InventoryView pattern: single card wraps tabs + filter
        bar + table + pagination. The card-header holds the nav-tabs, the
        filter bar is a card-body border-bottom, and the table sits directly
        inside the same card.
      -->
      <div v-if="activeTab === 'all'" class="card">
        <div class="card-header">
          <ul class="nav nav-tabs card-header-tabs" role="tablist">
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link active" role="tab">
                All Patients
              </a>
            </li>
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link" @click.prevent="switchTab('duplicates')" role="tab">
                Duplicates
                <span v-if="dupStore.pendingTotal > 0" class="badge bg-red-lt ms-1">
                  {{ dupStore.pendingTotal }}
                </span>
              </a>
            </li>
          </ul>
        </div>

        <!-- Filter bar -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex flex-column flex-sm-row gap-2 align-items-stretch align-items-sm-center">
            <select class="form-select w-auto order-1 order-sm-0" v-model="completionFilter" @change="onFilterChange" aria-label="Completion filter">
              <option value="">All records</option>
              <option value="missing_medical">No medical history</option>
              <option value="missing_consent">No consent</option>
              <option value="missing_both">Missing both</option>
            </select>
            <div class="ms-sm-auto order-0 order-sm-1">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input type="text" class="form-control" placeholder="Search patients…"
                       v-model="search" @input="onSearch" aria-label="Search patients" />
              </div>
            </div>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="store.loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading patients…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Patient</th>
                <th>Date of birth</th>
                <th>Mobile number</th>
                <th>Status</th>
                <th class="w-1"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="p in store.patients" :key="p.id"
                  class="cursor-pointer"
                  tabindex="0"
                  role="button"
                  :aria-label="`Edit ${fullName(p)}`"
                  @click="router.push({ name: 'patient-edit', params: { id: p.id }, query: { name: fullName(p) } })"
                  @keydown.enter.prevent="router.push({ name: 'patient-edit', params: { id: p.id }, query: { name: fullName(p) } })"
                  @keydown.space.prevent="router.push({ name: 'patient-edit', params: { id: p.id }, query: { name: fullName(p) } })"
              >
                <td>
                  <div class="d-flex align-items-center">
                    <UserAvatar
                      :thumbnail-url="p.photoThumbnailUrl"
                      :original-url="p.photoUrl"
                      :name="fullName(p)"
                      size="sm"
                      extra-class="me-2"
                    />
                    <div>
                      <div class="fw-medium">{{ fullName(p) }}</div>
                      <div class="text-secondary small">{{ p.email ?? '—' }}</div>
                    </div>
                  </div>
                </td>
                <td>{{ formatDob(p.dateOfBirth) }}</td>
                <td>{{ formatPhone(p.phone) }}</td>
                <td><StatusBadge :status="p.status" /></td>
                <td @click.stop>
                  <TableDropdown>
                    <RouterLink :to="{ name: 'patient-edit', params: { id: p.id }, query: { name: fullName(p) } }"
                                class="dropdown-item">
                      <i class="ti ti-edit dropdown-item-icon"></i>Edit
                    </RouterLink>
                    <a href="#" class="dropdown-item">
                      <i class="ti ti-calendar-plus dropdown-item-icon"></i>Book Appointment
                    </a>
                    <div class="dropdown-divider"></div>
                    <a href="#" class="dropdown-item text-danger" @click.prevent="confirmArchive(p)">
                      <i class="ti ti-archive dropdown-item-icon"></i>Archive
                    </a>
                  </TableDropdown>
                </td>
              </tr>
              <tr v-if="!store.loading && store.patients.length === 0">
                <td colspan="5" class="text-center text-secondary py-4">No patients found.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ store.patients.length }}</strong> of
                <strong>{{ store.total }}</strong> patients
              </p>
            </div>
            <div class="col-auto">
              <AppPagination
                :current-page="store.page"
                :total-pages="totalPages"
                :page-numbers="pageNumbers"
                @prev="goToPage(store.page - 1)"
                @next="goToPage(store.page + 1)"
                @go-to="goToPage"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- ── Duplicates tab ────────────────────────────────────────────── -->
      <!--
        Follows the PayrollView pattern: tab card with mb-4 closes, then
        KPI summary cards + queue table render as separate cards below.
        This is necessary because the Duplicates tab has KPI summary cards
        that sit above the queue table — they can't live inside the tab card.
      -->
      <template v-if="activeTab === 'duplicates'">
        <div class="card mb-3">
          <div class="card-header">
            <ul class="nav nav-tabs card-header-tabs" role="tablist">
              <li class="nav-item" role="presentation">
                <a href="#" class="nav-link" @click.prevent="switchTab('all')" role="tab">
                  All Patients
                </a>
              </li>
              <li class="nav-item" role="presentation">
                <a href="#" class="nav-link active" role="tab">
                  Duplicates
                  <span v-if="dupStore.pendingTotal > 0" class="badge bg-red-lt ms-1">
                    {{ dupStore.pendingTotal }}
                  </span>
                </a>
              </li>
            </ul>
          </div>
          <!-- KPI summary row inside the tab card -->
          <div class="card-body">
            <div class="row g-3">
              <div class="col-sm-6 col-lg-4">
                <div class="d-flex align-items-center">
                  <span class="avatar bg-warning-lt me-3">
                    <i class="ti ti-users"></i>
                  </span>
                  <div>
                    <div class="subheader">Pending duplicates</div>
                    <div class="d-flex align-items-baseline">
                      <h1 class="mb-0 me-2">{{ dupStore.pendingTotal }}</h1>
                    </div>
                  </div>
                </div>
              </div>
              <div class="col-sm-6 col-lg-4">
                <div class="d-flex align-items-center">
                  <span class="avatar bg-danger-lt me-3">
                    <i class="ti ti-alert-triangle"></i>
                  </span>
                  <div>
                    <div class="subheader">High confidence</div>
                    <div class="d-flex align-items-baseline">
                      <h1 class="mb-0 me-2">{{ dupStore.highConfidence }}</h1>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <DuplicateQueue ref="dupQueueRef" @review="openReview" />
      </template>

    </div>
  </div>

  <!-- Review modal -->
  <DuplicateReviewModal
    v-model="showReviewModal"
    :candidate="reviewCandidate"
    @resolved="onResolved"
  />
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { RouterLink, useRouter, useRoute } from 'vue-router'
import { usePatientsStore } from '@/stores/patients'
import { usePatientDuplicatesStore } from '@/stores/patientDuplicates'
import { usePatientAssets } from '@/composables/usePatientAssets'
import PageHeader from '@/components/ui/PageHeader.vue'
import StatusBadge from '@/components/ui/StatusBadge.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import UserAvatar from '@/components/ui/UserAvatar.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import DuplicateQueue from '@/components/patients/DuplicateQueue.vue'
import { formatPhone } from '@/lib/formatPhone'
import DuplicateReviewModal from '@/components/patients/DuplicateReviewModal.vue'

const store    = usePatientsStore()
const dupStore = usePatientDuplicatesStore()
const router   = useRouter()
const route    = useRoute()
const { issuePatientAssetCookies } = usePatientAssets()

// ── Tabs ──────────────────────────────────────────────────────────────────────
const activeTab = ref(route.query.tab === 'duplicates' ? 'duplicates' : 'all')

function switchTab(tab) {
  activeTab.value = tab
  if (tab === 'all') {
    store.fetchPatients()
  }
  // Update URL query without navigation
  router.replace({ query: tab === 'all' ? {} : { tab } })
}

// ── Review modal ──────────────────────────────────────────────────────────────
const showReviewModal  = ref(false)
const reviewCandidate  = ref(null)
const dupQueueRef      = ref(null)

function openReview(candidate) {
  reviewCandidate.value = candidate
  showReviewModal.value = true
}

function onResolved(result) {
  const msg = result.action === 'merged'
    ? 'Patients merged successfully.'
    : 'Marked as not duplicate.'
  if (dupQueueRef.value) {
    dupQueueRef.value.successMsg = msg
    dupQueueRef.value.reload()
  }
  // Refresh badge count
  dupStore.fetchSummary()
}

// ── Search & pagination ───────────────────────────────────────────────────────
const search     = ref('')
const completionFilter = ref('')
let   searchTimer = null

const totalPages  = computed(() => Math.max(1, Math.ceil(store.total / store.pageSize)))
const pageNumbers = computed(() => {
  const pages = []
  for (let i = Math.max(1, store.page - 2); i <= Math.min(totalPages.value, store.page + 2); i++) {
    pages.push(i)
  }
  return pages
})

function buildFilter() {
  const f = {}
  if (search.value) f.search = search.value
  if (completionFilter.value === 'missing_medical' || completionFilter.value === 'missing_both') {
    f.missingMedicalHistory = true
  }
  if (completionFilter.value === 'missing_consent' || completionFilter.value === 'missing_both') {
    f.missingConsent = true
  }
  return f
}

function goToPage(p) {
  store.page = p
  store.fetchPatients(buildFilter())
}

function onSearch() {
  clearTimeout(searchTimer)
  searchTimer = setTimeout(() => {
    store.page = 1
    store.fetchPatients(buildFilter())
  }, 300)
}

function onFilterChange() {
  store.page = 1
  store.fetchPatients(buildFilter())
}

onMounted(() => {
  // Fire cookie issuance and patient fetch in parallel — cookies only need
  // to be ready before the browser loads <img> tags, not before the GraphQL
  // query returns. This avoids the sequential delay.
  issuePatientAssetCookies()
  store.fetchPatients()
  // Fetch pending count for badge
  dupStore.fetchSummary()
})

// ── Archive ───────────────────────────────────────────────────────────────────
async function confirmArchive(patient) {
  if (!confirm(`Archive ${fullName(patient)}? They will no longer appear in active patient lists.`)) return
  try {
    await store.archivePatient(patient.id)
  } catch (e) {
    store.error = e.message
  }
}

// ── Display helpers ───────────────────────────────────────────────────────────
function fullName(p) {
  return [p.firstName, p.middleName, p.lastName].filter(Boolean).join(' ')
}

function formatDob(dob) {
  if (!dob) return '—'
  return new Date(dob + 'T00:00:00').toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' })
}
</script>
