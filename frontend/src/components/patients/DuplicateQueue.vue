<template>
  <!-- Error alert -->
  <div v-if="store.error" class="alert alert-danger alert-dismissible mb-3" role="alert">
    <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
    <div>{{ store.error }}</div>
    <a class="btn-close" @click="store.error = ''" aria-label="close"></a>
  </div>

  <!-- Success toast -->
  <div v-if="successMsg" class="alert alert-success alert-dismissible mb-3" role="alert">
    <div class="alert-icon"><i class="icon ti ti-check"></i></div>
    <div>{{ successMsg }}</div>
    <a class="btn-close" @click="successMsg = ''" aria-label="close"></a>
  </div>

  <!-- Queue card -->
  <div class="card">
    <!-- Filter bar -->
    <div class="card-body border-bottom py-3">
      <div class="d-flex flex-wrap gap-2 align-items-center">
        <select class="form-select w-auto" v-model="activeFilter" @change="onFilterChange">
          <option value="all">All Pending</option>
          <option value="high">High Confidence (90%+)</option>
          <option value="recent">Recently Added</option>
        </select>

        <div class="ms-auto d-flex align-items-center gap-2 text-secondary">
          <span class="text-secondary small">
            {{ store.total }} result{{ store.total !== 1 ? 's' : '' }}
          </span>
        </div>
      </div>
    </div>

    <!-- Loading -->
    <div v-if="store.loading" class="card-body text-center text-secondary py-5">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading duplicates…
    </div>

    <!-- Table -->
    <div v-else-if="store.candidates.length > 0" class="table-responsive">
      <table class="table table-vcenter table-hover table-nowrap card-table">
        <thead>
          <tr>
            <th>Patient A</th>
            <th>Patient B</th>
            <th>Match</th>
            <th>Reason</th>
            <th>Created</th>
            <th class="w-1"></th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="c in store.candidates"
            :key="c.id"
            class="cursor-pointer"
            tabindex="0"
            role="button"
            :aria-label="`Review duplicate: ${fullName(c.sourcePatient)} and ${fullName(c.matchedPatient)}`"
            @click="$emit('review', c)"
            @keydown.enter.prevent="$emit('review', c)"
            @keydown.space.prevent="$emit('review', c)"
          >
            <td>
              <div class="fw-medium">{{ fullName(c.sourcePatient) }}</div>
              <div class="text-secondary small">{{ formatDob(c.sourcePatient.dateOfBirth) }}</div>
            </td>
            <td>
              <div class="fw-medium">{{ fullName(c.matchedPatient) }}</div>
              <div class="text-secondary small">{{ formatDob(c.matchedPatient.dateOfBirth) }}</div>
            </td>
            <td>
              <span :class="confidenceBadgeClass(c.confidenceScore)">
                {{ Math.round(c.confidenceScore) }}%
              </span>
            </td>
            <td>
              <div class="d-flex flex-wrap gap-1">
                <span v-for="label in parseReasons(c.matchReason)" :key="label" class="badge bg-blue-lt">{{ label }}</span>
                <span v-if="parseReasons(c.matchReason).length === 0" class="text-secondary small">—</span>
              </div>
            </td>
            <td>
              <span class="text-secondary small">{{ formatDate(c.createdAt) }}</span>
            </td>
            <td @click.stop>
              <button class="btn btn-sm btn-primary" @click="$emit('review', c)">
                <i class="icon ti ti-eye me-1"></i>Review
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- Empty state -->
    <div v-else class="card-body text-center text-secondary py-5">
      <i class="ti ti-checks" style="font-size:3rem;opacity:.3;"></i>
      <div class="mt-2">No pending duplicates. All clear.</div>
    </div>

    <!-- Pagination -->
    <div v-if="!store.loading && store.candidates.length > 0" class="card-footer d-flex align-items-center">
      <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
        <div class="col-auto">
          <p class="m-0 text-secondary">
            Showing <strong>{{ store.candidates.length }}</strong> of
            <strong>{{ store.total }}</strong> duplicates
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
</template>

<script setup>
import { ref, computed, onMounted, watch } from 'vue'
import { usePatientDuplicatesStore } from '@/stores/patientDuplicates'
import { parseReasons } from '@/lib/matchReasons'
import AppPagination from '@/components/ui/AppPagination.vue'

const props = defineProps({
  /** Optional patient ID to filter candidates for a specific patient */
  patientId: { type: String, default: null },
})

const emit = defineEmits(['review'])

const store = usePatientDuplicatesStore()

const activeFilter = ref('all')
const successMsg   = ref('')

const totalPages = computed(() => Math.max(1, Math.ceil(store.total / store.pageSize)))
const pageNumbers = computed(() => {
  const pages = []
  for (let i = Math.max(1, store.page - 2); i <= Math.min(totalPages.value, store.page + 2); i++) {
    pages.push(i)
  }
  return pages
})

function buildFilter() {
  const f = { status: 'PENDING' }
  if (props.patientId) f.patientId = props.patientId

  if (activeFilter.value === 'high') {
    f.minConfidence = 90
    f.sortBy = 'CONFIDENCE_DESC'
  } else if (activeFilter.value === 'recent') {
    f.sortBy = 'CREATED_DESC'
  } else {
    // Default: highest confidence first
    f.sortBy = 'CONFIDENCE_DESC'
  }

  return f
}

function goToPage(p) {
  store.page = p
  store.fetchCandidates(buildFilter())
}

function onFilterChange() {
  store.page = 1
  store.fetchCandidates(buildFilter())
}

function reload() {
  store.fetchCandidates(buildFilter())
  store.fetchSummary()
}

onMounted(() => {
  reload()
})

watch(() => props.patientId, () => {
  store.page = 1
  reload()
})

// ── Display helpers ───────────────────────────────────────────────────────────

function fullName(p) {
  return [p.firstName, p.lastName].filter(Boolean).join(' ')
}

function formatDob(dob) {
  if (!dob) return '—'
  return new Date(dob + 'T00:00:00').toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' })
}

function formatDate(dt) {
  if (!dt) return '—'
  return new Date(dt).toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' })
}

function confidenceBadgeClass(score) {
  if (score >= 90) return 'badge bg-danger-lt'
  if (score >= 70) return 'badge bg-orange-lt'
  return 'badge bg-yellow-lt'
}

// Expose reload and successMsg for parent
defineExpose({ reload, successMsg })
</script>
