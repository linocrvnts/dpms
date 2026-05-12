<template>
  <PageHeader title="Treatments &amp; Services" pretitle="Clinical">
    <template #actions>
      <button class="btn btn-primary" @click="openCreate">
        <i class="icon ti ti-plus me-1"></i> Add Treatment
      </button>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <div class="alert alert-info mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
        Prices shown are starting rates. Final cost may vary depending on case complexity,
        materials used, or additional procedures required during treatment.
      </div>

      <!-- Success alert -->
      <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-check"></i></div>
        <div>Treatment saved successfully.</div>
        <a class="btn-close" @click="saved = false" aria-label="close"></a>
      </div>

      <!-- Error alert -->
      <div v-if="store.error" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ store.error }}</div>
        <a class="btn-close" @click="store.error = ''" aria-label="close"></a>
      </div>

      <!-- ─── Desktop table ─────────────────────────────────────── -->
      <div class="card d-none d-md-block">
        <!-- Filter bar -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex flex-column flex-sm-row gap-2 align-items-stretch align-items-sm-center">
            <select class="form-select w-auto" v-model="filters.category" @change="resetPage">
              <option value="">All categories</option>
              <option v-for="c in categories" :key="c" :value="c">{{ c }}</option>
            </select>
            <select class="form-select w-auto" v-model="filters.status" @change="resetPage">
              <option value="">All statuses</option>
              <option value="active">Active</option>
              <option value="inactive">Inactive</option>
            </select>
            <select class="form-select w-auto" v-model="filters.sort" @change="resetPage">
              <option value="name">Sort by Name</option>
              <option value="price">Sort by Price</option>
              <option value="duration">Sort by Duration</option>
              <option value="category">Sort by Category</option>
            </select>
            <div class="ms-sm-auto">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input
                  type="text"
                  class="form-control"
                  placeholder="Treatment name…"
                  aria-label="Search treatments"
                  v-model="filters.search"
                  @input="resetPage"
                />
              </div>
            </div>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="store.loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading treatments…
        </div>

        <!-- Table -->
        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Treatment name</th>
                <th>Category</th>
                <th>Duration</th>
                <th class="text-end">Price</th>
                <th>Status</th>
                <th class="w-1"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-if="paginated.length === 0">
                <td colspan="6" class="text-center text-secondary py-4">
                  {{ emptyMessage }}
                </td>
              </tr>
              <tr
                v-for="t in paginated"
                :key="t.id"
                class="cursor-pointer"
                tabindex="0"
                role="button"
                :aria-label="`Edit ${t.name}`"
                @click="openEdit(t)"
                @keydown.enter.prevent="openEdit(t)"
                @keydown.space.prevent="openEdit(t)"
              >
                <td>
                  <div class="d-flex align-items-center">
                    <span :class="`avatar avatar-sm bg-${categoryColor(t.category)}-lt me-2`">
                      <i :class="`ti ti-${categoryIcon(t.category)}`"></i>
                    </span>
                    <div>
                      <div class="fw-medium">
                        {{ t.name }}
                        <span v-if="t.isMultiSession" class="badge bg-purple-lt ms-1">Multi-session</span>
                      </div>
                      <div class="text-secondary small text-truncate" style="max-width: 280px;">
                        {{ t.description ?? '—' }}
                      </div>
                    </div>
                  </div>
                </td>
                <td>{{ t.category }}</td>
                <td>{{ t.durationMinutes }} min</td>
                <td class="text-end">{{ formatPrice(t.basePriceCents) }}</td>
                <td>
                  <StatusBadge :status="t.isActive ? 'Active' : 'Inactive'" />
                </td>
                <td @click.stop>
                  <TableDropdown>
                    <a class="dropdown-item" href="#" @click.prevent="openEdit(t)">
                      <i class="ti ti-edit dropdown-item-icon"></i> Edit
                    </a>
                    <a
                      class="dropdown-item"
                      href="#"
                      @click.prevent="toggleActive(t)"
                    >
                      <i :class="`ti ti-${t.isActive ? 'eye-off' : 'eye'} dropdown-item-icon`"></i>
                      {{ t.isActive ? 'Deactivate' : 'Reactivate' }}
                    </a>
                  </TableDropdown>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <!-- Pagination -->
        <div v-if="!store.loading && totalPages > 1" class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing {{ (currentPage - 1) * PAGE_SIZE + 1 }}–{{ Math.min(currentPage * PAGE_SIZE, filtered.length) }}
                of {{ filtered.length }} treatments
              </p>
            </div>
            <div class="col-auto">
              <AppPagination
                :current-page="currentPage"
                :total-pages="totalPages"
                :page-numbers="pageNumbers"
                @prev="prev"
                @next="next"
                @go-to="goTo"
              />
            </div>
          </div>
        </div>
      </div>

      <!-- ─── Mobile cards ──────────────────────────────────────── -->
      <div class="d-md-none">
        <!-- Mobile filter bar -->
        <div class="card mb-3">
          <div class="card-body py-3">
            <div class="d-flex flex-column gap-2">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input
                  type="text"
                  class="form-control"
                  placeholder="Search treatments…"
                  aria-label="Search treatments"
                  v-model="filters.search"
                  @input="resetPage"
                />
              </div>
              <div class="d-flex gap-2">
                <select class="form-select" v-model="filters.category" @change="resetPage">
                  <option value="">All categories</option>
                  <option v-for="c in categories" :key="c" :value="c">{{ c }}</option>
                </select>
                <select class="form-select" v-model="filters.status" @change="resetPage">
                  <option value="">All</option>
                  <option value="active">Active</option>
                  <option value="inactive">Inactive</option>
                </select>
              </div>
            </div>
          </div>
        </div>

        <!-- Mobile loading -->
        <div v-if="store.loading" class="text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading treatments…
        </div>

        <!-- Mobile empty -->
        <div v-else-if="filtered.length === 0" class="card card-body text-center text-secondary py-5">
          <i class="icon ti ti-dental" style="font-size:3rem;opacity:.3;"></i>
          <div class="mt-2">{{ emptyMessage }}</div>
        </div>

        <!-- Mobile cards -->
        <div v-else class="row row-cards">
          <div v-for="t in paginated" :key="t.id" class="col-12">
            <div
              class="card cursor-pointer"
              :class="{ 'opacity-50': !t.isActive }"
              role="button"
              tabindex="0"
              :aria-label="`Edit ${t.name}`"
              @click="openEdit(t)"
              @keydown.enter.prevent="openEdit(t)"
              @keydown.space.prevent="openEdit(t)"
            >
              <div class="card-body">
                <div class="d-flex align-items-center mb-3">
                  <span :class="`avatar bg-${categoryColor(t.category)}-lt me-3`">
                    <i :class="`ti ti-${categoryIcon(t.category)}`"></i>
                  </span>
                  <div class="flex-fill">
                    <div class="fw-bold">{{ t.name }}</div>
                    <div class="text-secondary small">{{ t.category }}</div>
                  </div>
                  <div class="ms-2 text-end">
                    <div class="fw-bold text-success">{{ formatPrice(t.basePriceCents) }}</div>
                    <div class="text-secondary" style="font-size: 0.7rem;">starting price</div>
                  </div>
                </div>
                <p class="text-secondary small mb-2">{{ t.description ?? '—' }}</p>
                <div class="d-flex gap-2 flex-wrap">
                  <span class="badge bg-blue-lt">{{ t.durationMinutes }} min</span>
                  <StatusBadge :status="t.isActive ? 'Active' : 'Inactive'" />
                </div>
              </div>
              <div class="d-flex" @click.stop>
                <a href="#" class="card-btn" @click.prevent="openEdit(t)">
                  <i class="icon ti ti-edit me-2"></i>Edit
                </a>
                <a href="#" class="card-btn" @click.prevent="toggleActive(t)">
                  <i :class="`icon ti ti-${t.isActive ? 'eye-off' : 'eye'} me-2`"></i>
                  {{ t.isActive ? 'Deactivate' : 'Reactivate' }}
                </a>
              </div>
            </div>
          </div>
        </div>

        <!-- Mobile pagination -->
        <div v-if="!store.loading && totalPages > 1" class="d-flex justify-content-center mt-3">
          <AppPagination
            :current-page="currentPage"
            :total-pages="totalPages"
            :page-numbers="pageNumbers"
            @prev="prev"
            @next="next"
            @go-to="goTo"
          />
        </div>
      </div>

    </div>
  </div>

  <!-- Add / Edit modal -->
  <AppModal
    id="modal-treatment"
    :title="isEditing ? 'Edit Treatment' : 'Add Treatment'"
    v-model="showModal"
  >
    <div v-if="modalError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ modalError }}</div>
      <a class="btn-close" @click="modalError = ''" aria-label="close"></a>
    </div>

    <form id="treatment-form" @submit.prevent="saveTreatment">
      <div class="row g-3">
        <div class="col-md-8">
          <label class="form-label required" for="t-name">Name</label>
          <input type="text" class="form-control" id="t-name"
                 v-model="form.name" placeholder="e.g. Routine Cleaning" />
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="t-category">Category</label>
          <input type="text" class="form-control" id="t-category"
                 v-model="form.category" placeholder="e.g. Preventive"
                 list="category-suggestions" />
          <datalist id="category-suggestions">
            <option v-for="c in categories" :key="c" :value="c" />
          </datalist>
        </div>
        <div class="col-12">
          <label class="form-label" for="t-description">Description</label>
          <textarea class="form-control" id="t-description" rows="2"
                    v-model="form.description"
                    placeholder="Brief description of the treatment"></textarea>
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="t-duration">Duration (minutes)</label>
          <input type="number" class="form-control" id="t-duration"
                 v-model.number="form.durationMinutes" min="1" placeholder="30" />
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="t-price">Starting price (₱)</label>
          <div class="input-group">
            <span class="input-group-text">₱</span>
            <input type="number" class="form-control" id="t-price"
                   v-model.number="form.priceDisplay" min="0" step="0.01"
                   placeholder="0.00" />
          </div>
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="t-coverage">Insurance coverage</label>
          <select class="form-select" id="t-coverage" v-model="form.insuranceCoverage">
            <option value="FULLY_COVERED">Fully covered</option>
            <option value="PARTIALLY_COVERED">Partially covered</option>
            <option value="NOT_COVERED">Not covered</option>
          </select>
        </div>
        <div v-if="isEditing" class="col-12">
          <label class="form-check form-switch">
            <input class="form-check-input" type="checkbox" v-model="form.isActive" />
            <span class="form-check-label">Active</span>
          </label>
          <small class="form-hint">
            Inactive treatments are hidden from new bookings but preserved in historical records.
            Toggle back on to reactivate.
          </small>
        </div>

        <!-- Multi-session settings -->
        <div class="col-12">
          <hr class="my-2" />
          <label class="form-check form-switch">
            <input class="form-check-input" type="checkbox" v-model="form.isMultiSession" />
            <span class="form-check-label">Multi-session treatment</span>
          </label>
          <small class="form-hint">
            Enable for treatments that require multiple visits (e.g., RCT, orthodontics, dentures).
          </small>
        </div>
        <template v-if="form.isMultiSession">
          <div class="col-md-6">
            <label class="form-label" for="t-sessions">Estimated sessions</label>
            <input type="number" class="form-control" id="t-sessions"
                   v-model.number="form.defaultSessions" min="1"
                   placeholder="Leave blank if open-ended" />
            <small class="form-hint">Default estimate. Can be overridden per patient.</small>
          </div>
          <div class="col-md-6">
            <label class="form-label" for="t-payment-mode">Default payment mode</label>
            <select class="form-select" id="t-payment-mode" v-model="form.defaultPaymentMode">
              <option value="">None (decide per patient)</option>
              <option value="per_session">Per session</option>
              <option value="half_down">Half down, balance on completion</option>
              <option value="deposit_balance">Deposit + deferred final price</option>
            </select>
            <small class="form-hint">Suggested payment mode when creating a plan for this treatment.</small>
          </div>
        </template>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="treatment-form" class="btn btn-primary" :disabled="saving">
        <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        {{ isEditing ? 'Save Changes' : 'Add Treatment' }}
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, computed, onMounted, watch } from 'vue'
import PageHeader from '@/components/ui/PageHeader.vue'
import AppModal from '@/components/ui/AppModal.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import StatusBadge from '@/components/ui/StatusBadge.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import { usePagination } from '@/composables/usePagination'
import { useTreatmentsStore } from '@/stores/treatments'

const store = useTreatmentsStore()

// ── Filters ───────────────────────────────────────────────────
const filters = reactive({
  search:   '',
  category: '',
  status:   '',
  sort:     'name',
})

// Unique categories derived from loaded treatments
const categories = computed(() =>
  [...new Set(store.treatments.map(t => t.category))].sort()
)

// ── Filtered + sorted list ────────────────────────────────────
const filtered = computed(() => {
  let list = [...store.treatments]

  // Status filter
  if (filters.status === 'active')   list = list.filter(t => t.isActive)
  if (filters.status === 'inactive') list = list.filter(t => !t.isActive)

  // Category filter
  if (filters.category) list = list.filter(t => t.category === filters.category)

  // Search filter
  if (filters.search.trim()) {
    const q = filters.search.trim().toLowerCase()
    list = list.filter(t => t.name.toLowerCase().includes(q))
  }

  // Sort
  const sortFns = {
    name:     (a, b) => a.name.localeCompare(b.name),
    price:    (a, b) => a.basePriceCents - b.basePriceCents,
    duration: (a, b) => a.durationMinutes - b.durationMinutes,
    category: (a, b) => a.category.localeCompare(b.category) || a.name.localeCompare(b.name),
  }
  list.sort(sortFns[filters.sort] ?? sortFns.name)

  return list
})

// ── Pagination ────────────────────────────────────────────────
const PAGE_SIZE = 20
const { currentPage, totalPages, paginated, pageNumbers, goTo, prev, next, reset } = usePagination(filtered, PAGE_SIZE)

function resetPage() {
  reset()
}

// Reset page when filtered list changes length
watch(() => filtered.value.length, () => {
  if (currentPage.value > totalPages.value) reset()
})

// ── Empty message ─────────────────────────────────────────────
const emptyMessage = computed(() => {
  if (store.treatments.length === 0) return 'No treatments found. Add your first treatment to get started.'
  if (filters.status === 'active')   return 'No active treatments found.'
  if (filters.status === 'inactive') return 'No inactive treatments found.'
  if (filters.search.trim())         return `No treatments matching "${filters.search.trim()}".`
  if (filters.category)              return `No treatments in "${filters.category}".`
  return 'No treatments found.'
})

// ── Modal state ───────────────────────────────────────────────
const showModal  = ref(false)
const isEditing  = ref(false)
const editingId  = ref(null)
const saving     = ref(false)
const saved      = ref(false)
const modalError = ref('')

const form = reactive({
  name:              '',
  category:          '',
  description:       '',
  durationMinutes:   30,
  priceDisplay:      0,
  insuranceCoverage: 'NOT_COVERED',
  isActive:          true,
  isMultiSession:    false,
  defaultSessions:   null,
  defaultPaymentMode: '',
})

// ── Load ──────────────────────────────────────────────────────
onMounted(() => {
  store.fetchTreatments()
})

// ── Modal helpers ─────────────────────────────────────────────
function openCreate() {
  Object.assign(form, {
    name: '', category: '', description: '',
    durationMinutes: 30, priceDisplay: 0,
    insuranceCoverage: 'NOT_COVERED', isActive: true,
    isMultiSession: false, defaultSessions: null, defaultPaymentMode: '',
  })
  isEditing.value  = false
  editingId.value  = null
  modalError.value = ''
  saved.value      = false
  showModal.value  = true
}

function openEdit(t) {
  Object.assign(form, {
    name:              t.name,
    category:          t.category,
    description:       t.description ?? '',
    durationMinutes:   t.durationMinutes,
    priceDisplay:      t.basePriceCents / 100,
    insuranceCoverage: t.insuranceCoverage,
    isActive:          t.isActive,
    isMultiSession:    t.isMultiSession ?? false,
    defaultSessions:   t.defaultSessions ?? null,
    defaultPaymentMode: t.defaultPaymentMode ?? '',
  })
  isEditing.value  = true
  editingId.value  = t.id
  modalError.value = ''
  saved.value      = false
  showModal.value  = true
}

async function saveTreatment() {
  modalError.value = ''

  if (!form.name.trim())       { modalError.value = 'Name is required.'; return }
  if (!form.category.trim())   { modalError.value = 'Category is required.'; return }
  if (!form.durationMinutes || form.durationMinutes < 1) { modalError.value = 'Duration must be at least 1 minute.'; return }
  if (form.priceDisplay < 0)   { modalError.value = 'Price cannot be negative.'; return }

  const basePriceCents = Math.round(form.priceDisplay * 100)

  saving.value = true
  try {
    if (!isEditing.value) {
      await store.createTreatment({
        name:              form.name.trim(),
        category:          form.category.trim(),
        description:       form.description.trim() || null,
        durationMinutes:   form.durationMinutes,
        basePriceCents,
        insuranceCoverage: form.insuranceCoverage,
        isMultiSession:    form.isMultiSession,
        defaultSessions:   form.isMultiSession ? (form.defaultSessions || null) : null,
        defaultPaymentMode: form.isMultiSession ? (form.defaultPaymentMode || null) : null,
      })
    } else {
      await store.updateTreatment(editingId.value, {
        name:              form.name.trim(),
        category:          form.category.trim(),
        description:       form.description.trim() || null,
        durationMinutes:   form.durationMinutes,
        basePriceCents,
        insuranceCoverage: form.insuranceCoverage,
        isActive:          form.isActive,
        isMultiSession:    form.isMultiSession,
        defaultSessions:   form.isMultiSession ? (form.defaultSessions || null) : null,
        defaultPaymentMode: form.isMultiSession ? (form.defaultPaymentMode || null) : null,
      })
    }
    showModal.value = false
    saved.value     = true
  } catch (err) {
    modalError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    saving.value = false
  }
}

// ── Quick toggle active ───────────────────────────────────────
async function toggleActive(t) {
  try {
    await store.updateTreatment(t.id, { isActive: !t.isActive })
    saved.value = true
  } catch (err) {
    store.error = err.message ?? 'Failed to update treatment status.'
  }
}

// ── Display helpers ───────────────────────────────────────────
function formatPrice(cents) {
  return '₱' + (cents / 100).toLocaleString('en-PH', { minimumFractionDigits: 2 })
}

const CATEGORY_META = {
  'Preventive':     { icon: 'dental',         color: 'blue'   },
  'Endodontics':    { icon: 'dental-broken',   color: 'red'    },
  'Cosmetic':       { icon: 'sparkles',        color: 'yellow' },
  'Oral Surgery':   { icon: 'bone',            color: 'purple' },
  'Alignment':      { icon: 'dental',          color: 'green'  },
  'Restorative':    { icon: 'dental-off',      color: 'orange' },
  'Periodontics':   { icon: 'medical-cross',   color: 'teal'   },
  'Pediatric':      { icon: 'heart',           color: 'pink'   },
  'Prosthodontics': { icon: 'pill',            color: 'cyan'   },
}

function categoryIcon(cat) {
  return CATEGORY_META[cat]?.icon ?? 'stethoscope'
}

function categoryColor(cat) {
  return CATEGORY_META[cat]?.color ?? 'secondary'
}
</script>
