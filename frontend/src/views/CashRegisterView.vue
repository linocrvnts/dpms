<template>
  <PageHeader title="Cash Register" pretitle="Finance">
    <template #actions>
      <button class="btn btn-ghost-secondary me-2" @click="openReconcile">
        <i class="icon ti ti-refresh me-1"></i> Reconcile Petty Cash
      </button>
      <button class="btn btn-primary" @click="openCashOut">
        <i class="icon ti ti-minus me-1"></i> Record Cash Out
      </button>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Error -->
      <div v-if="store.error" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ store.error }}</div>
        <a class="btn-close" @click="store.error = ''" aria-label="close"></a>
      </div>

      <!-- Period filter -->
      <div class="card mb-4">
        <div class="card-body py-3">
          <div class="d-flex flex-wrap gap-2 align-items-center">
            <select class="form-select w-auto" v-model="selectedYear" aria-label="Year">
              <option v-for="y in yearOptions" :key="y" :value="y">{{ y }}</option>
            </select>
            <select class="form-select w-auto" v-model="selectedMonth" aria-label="Month">
              <option :value="null">All months</option>
              <option v-for="(m, i) in MONTHS" :key="i" :value="i + 1">{{ m }}</option>
            </select>
            <button class="btn btn-primary" @click="load" :disabled="store.loading">
              <span v-if="store.loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
              <i v-else class="icon ti ti-refresh me-1"></i>
              Load
            </button>
            <span class="text-secondary small ms-1">{{ periodLabel }}</span>
          </div>
        </div>
      </div>

      <!-- KPI cards -->
      <div class="row row-deck row-cards mb-4">
        <!-- Cash to God (net) -->
        <div class="col-sm-6 col-lg-3">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Cash to God</div>
              <div class="d-flex align-items-baseline">
                <div class="h1 mb-0 me-2"
                     :class="netCashClass">
                  {{ fmt(store.summary?.netCashCents) }}
                </div>
              </div>
              <div class="text-secondary small mt-1">{{ periodLabel }}</div>
            </div>
          </div>
        </div>

        <!-- Cash in -->
        <div class="col-sm-6 col-lg-3">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Cash In</div>
              <div class="d-flex align-items-baseline">
                <div class="h1 mb-0 me-2 text-success">
                  {{ fmt(store.summary?.totalCashInCents) }}
                </div>
              </div>
              <div class="text-secondary small mt-1">{{ periodLabel }}</div>
            </div>
          </div>
        </div>

        <!-- Expenses -->
        <div class="col-sm-6 col-lg-3">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Expenses</div>
              <div class="d-flex align-items-baseline">
                <div class="h1 mb-0 me-2 text-danger">
                  {{ fmt(store.summary?.totalExpensesCents) }}
                </div>
              </div>
              <div class="text-secondary small mt-1">
                {{ periodLabel }}
                <span v-if="store.summary?.totalInternalTransfersCents" class="ms-1">
                  · Transfers: {{ fmt(store.summary.totalInternalTransfersCents) }}
                </span>
              </div>
            </div>
          </div>
        </div>

        <!-- Petty cash balance -->
        <div class="col-sm-6 col-lg-3">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Petty Cash Balance (Current)</div>
              <div class="d-flex align-items-baseline">
                <div class="h1 mb-0 me-2">
                  {{ fmt(store.summary?.pettyCashBalanceCents) }}
                </div>
              </div>
              <div class="text-secondary small mt-1">
                <span v-if="store.pettyCash?.lastReconciledAt">
                  Last reconciled {{ formatDate(store.pettyCash.lastReconciledAt) }}
                </span>
                <span v-else>Not yet reconciled</span>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- Entries table -->
      <div class="card">
        <div class="card-body py-3">
          <div class="d-flex flex-wrap gap-2 align-items-center">
            <!-- Type filter -->
            <select class="form-select w-auto" v-model="filterType" @change="applyFilter"
                    aria-label="Filter by type">
              <option value="">All types</option>
              <option value="CASH_IN">Cash in</option>
              <option value="CASH_OUT">Cash out</option>
            </select>
            <!-- Category filter -->
            <select class="form-select w-auto" v-model="filterCategory" @change="applyFilter"
                    aria-label="Filter by category">
              <option value="">All categories</option>
              <option v-for="c in CATEGORIES" :key="c.value" :value="c.value">{{ c.label }}</option>
            </select>
          </div>
        </div>

        <div v-if="store.loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Date</th>
                <th>Type</th>
                <th>Category</th>
                <th>Description</th>
                <th>Source</th>
                <th>Recorded by</th>
                <th class="text-end">Amount</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="entry in store.entries" :key="entry.id">
                <td>{{ formatDate(entry.date) }}</td>
                <td>
                  <span :class="entry.entryType === 'CASH_IN' ? 'badge bg-success-lt' : 'badge bg-danger-lt'">
                    {{ entry.entryType === 'CASH_IN' ? 'Cash in' : 'Cash out' }}
                  </span>
                </td>
                <td>{{ categoryLabel(entry.category) }}</td>
                <td class="text-secondary">{{ entry.description ?? '—' }}</td>
                <td>
                  <span class="badge bg-azure-lt">{{ sourceLabel(entry.source) }}</span>
                </td>
                <td>{{ entry.recordedByName ?? '—' }}</td>
                <td class="text-end fw-medium"
                    :class="entry.entryType === 'CASH_IN' ? 'text-success' : 'text-danger'">
                  {{ entry.entryType === 'CASH_IN' ? '+' : '−' }}{{ fmt(entry.amountCents) }}
                </td>
              </tr>
              <tr v-if="!store.loading && store.entries.length === 0">
                <td colspan="7" class="text-center text-secondary py-5">
                  No entries for this period.
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ store.entries.length }}</strong> of
                <strong>{{ store.total }}</strong> entries
              </p>
            </div>
            <div class="col-auto">
              <AppPagination
                :current-page="store.page"
                :total-pages="totalPages"
                :page-numbers="pageNumbers"
                @prev="goTo(store.page - 1)"
                @next="goTo(store.page + 1)"
                @go-to="goTo"
              />
            </div>
          </div>
        </div>
      </div>

    </div>
  </div>

  <!-- ── Record Cash Out Modal ──────────────────────────────────────────────── -->
  <AppModal id="modal-cash-out" title="Record Cash Out" v-model="showCashOutModal">
    <div v-if="cashOutError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ cashOutError }}</div>
      <a class="btn-close" @click="cashOutError = ''" aria-label="close"></a>
    </div>
    <div class="row g-3">
      <div class="col-md-6">
        <label class="form-label required" for="co-category">Category</label>
        <select class="form-select" id="co-category" v-model="cashOutForm.category">
          <option value="">Select…</option>
          <option v-for="c in CASH_OUT_CATEGORIES" :key="c.value" :value="c.value">
            {{ c.label }}
          </option>
        </select>
      </div>
      <div class="col-md-6">
        <label class="form-label required" for="co-amount">Amount (₱)</label>
        <input type="number" class="form-control" id="co-amount"
               v-model.number="cashOutForm.amount" min="0.01" step="0.01"
               placeholder="0.00" />
      </div>
      <div class="col-md-6">
        <label class="form-label required" for="co-date">Date</label>
        <AppDatePicker v-model="cashOutForm.date" id="co-date" placeholder="Select date"
                       :class="{ 'is-invalid': cashOutDateError }" />
        <div v-if="cashOutDateError" class="invalid-feedback d-block">{{ cashOutDateError }}</div>
      </div>
      <div class="col-12">
        <label class="form-label" :class="{ required: cashOutForm.category === 'OTHER' }" for="co-desc">
          Purpose / Description
        </label>
        <input type="text" class="form-control" id="co-desc"
               v-model="cashOutForm.description"
               :class="{ 'is-invalid': cashOutDescError }"
               placeholder="What was this for?" />
        <div v-if="cashOutDescError" class="invalid-feedback d-block">{{ cashOutDescError }}</div>
      </div>
    </div>
    <template #footer-actions>
      <button type="button" class="btn btn-primary"
              :disabled="cashOutSaving || !cashOutFormValid"
              @click="submitCashOut">
        <span v-if="cashOutSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-minus me-1"></i>
        Record Cash Out
      </button>
    </template>
  </AppModal>

  <!-- ── Reconcile Petty Cash Modal ─────────────────────────────────────────── -->
  <AppModal id="modal-reconcile" title="Reconcile Petty Cash" v-model="showReconcileModal">
    <div v-if="reconcileError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ reconcileError }}</div>
      <a class="btn-close" @click="reconcileError = ''" aria-label="close"></a>
    </div>

    <!-- Confirmation step -->
    <div v-if="reconcileConfirming" class="text-center py-3">
      <div class="alert alert-warning" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
        <div>
          This will reset the petty cash balance to
          <strong>{{ fmt(Math.round(reconcileForm.amount * 100)) }}</strong>. Continue?
        </div>
      </div>
    </div>

    <!-- Form step -->
    <template v-else>
      <p class="text-secondary mb-3">
        This records a cash disbursement from the main drawer to top up the petty cash fund,
        and resets the fund balance to the replenishment amount.
      </p>

      <div v-if="store.pettyCash" class="mb-3 p-3 bg-light rounded">
        <div class="row g-2 text-sm">
          <div class="col-6">
            <div class="text-secondary small">Current balance</div>
            <div class="fw-medium">{{ fmt(store.pettyCash.balanceCents) }}</div>
          </div>
          <div class="col-6">
            <div class="text-secondary small">Standard replenishment</div>
            <div class="fw-medium">{{ fmt(store.pettyCash.replenishmentAmountCents) }}</div>
          </div>
        </div>
      </div>

      <div class="row g-3">
        <div class="col-md-6">
          <label class="form-label required" for="rec-amount">Replenishment amount (₱)</label>
          <input type="number" class="form-control" id="rec-amount"
                 v-model.number="reconcileForm.amount" min="0.01" step="0.01"
                 placeholder="0.00" />
        </div>
        <div class="col-12">
          <label class="form-label" for="rec-notes">Notes</label>
          <input type="text" class="form-control" id="rec-notes"
                 v-model="reconcileForm.notes"
                 placeholder="Weekly reconciliation, etc." />
        </div>
      </div>
    </template>

    <template #footer-actions>
      <template v-if="reconcileConfirming">
        <button type="button" class="btn btn-ghost-secondary me-2" @click="reconcileConfirming = false">
          Back
        </button>
        <button type="button" class="btn btn-primary"
                :disabled="reconcileSaving"
                @click="confirmReconcile">
          <span v-if="reconcileSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
          <i v-else class="icon ti ti-check me-1"></i>
          Confirm
        </button>
      </template>
      <button v-else type="button" class="btn btn-primary"
              :disabled="reconcileSaving || !reconcileForm.amount"
              @click="reconcileConfirming = true">
        <i class="icon ti ti-refresh me-1"></i>
        Reconcile
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, computed, onMounted, reactive } from 'vue'
import { useCashRegisterStore } from '@/stores/cashRegister'
import PageHeader from '@/components/ui/PageHeader.vue'
import AppModal from '@/components/ui/AppModal.vue'
import AppDatePicker from '@/components/ui/AppDatePicker.vue'
import AppPagination from '@/components/ui/AppPagination.vue'

const store = useCashRegisterStore()

// ── Period ────────────────────────────────────────────────────────────────────
const MONTHS = [
  'January','February','March','April','May','June',
  'July','August','September','October','November','December',
]

const now           = new Date()
const selectedYear  = ref(now.getFullYear())
const selectedMonth = ref(now.getMonth() + 1)

const yearOptions = computed(() => {
  const y = now.getFullYear()
  return [y, y - 1, y - 2]
})

const periodLabel = computed(() => {
  if (selectedMonth.value) {
    return `${MONTHS[selectedMonth.value - 1]} ${selectedYear.value}`
  }
  return `Jan 1 – Dec 31, ${selectedYear.value}`
})

function periodDates() {
  const y = selectedYear.value
  const m = selectedMonth.value
  if (m) {
    const lastDay = new Date(y, m, 0).getDate()
    return {
      from: `${y}-${String(m).padStart(2, '0')}-01`,
      to:   `${y}-${String(m).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`,
    }
  }
  return { from: `${y}-01-01`, to: `${y}-12-31` }
}

// ── Categories ────────────────────────────────────────────────────────────────
const CATEGORIES = [
  { value: 'PATIENT_PAYMENT',          label: 'Patient payment'          },
  { value: 'EMERGENCY_PURCHASE',       label: 'Emergency purchase'       },
  { value: 'UTILITIES',                label: 'Utilities'                },
  { value: 'FOOD',                     label: 'Food'                     },
  { value: 'PETTY_CASH_DRAW',          label: 'Petty cash draw'          },
  { value: 'PETTY_CASH_REPLENISHMENT', label: 'Petty cash replenishment' },
  { value: 'OTHER',                    label: 'Other'                    },
]

const CASH_OUT_CATEGORIES = CATEGORIES.filter(c =>
  !['PATIENT_PAYMENT', 'PETTY_CASH_REPLENISHMENT'].includes(c.value)
)

function categoryLabel(val) {
  return CATEGORIES.find(c => c.value === val)?.label ?? val ?? '—'
}

const SOURCE_LABELS = {
  manual: 'Manual',
  billing: 'Billing',
  system: 'System',
  petty_cash_reconciliation: 'Reconciliation',
}

function sourceLabel(val) {
  return SOURCE_LABELS[val] ?? val ?? '—'
}

// ── Filters & pagination ──────────────────────────────────────────────────────
const filterType     = ref('')
const filterCategory = ref('')

const totalPages  = computed(() => Math.max(1, Math.ceil(store.total / store.pageSize)))
const pageNumbers = computed(() => {
  const pages = []
  for (let i = Math.max(1, store.page - 2); i <= Math.min(totalPages.value, store.page + 2); i++) {
    pages.push(i)
  }
  return pages
})

function buildFilter() {
  const { from, to } = periodDates()
  return {
    dateFrom:  from,
    dateTo:    to,
    entryType: filterType.value     || undefined,
    category:  filterCategory.value || undefined,
  }
}

function applyFilter() {
  store.page = 1
  store.fetchEntries(buildFilter())
}

function goTo(p) {
  store.page = p
  store.fetchEntries(buildFilter())
}

async function load() {
  const { from, to } = periodDates()
  await Promise.all([
    store.fetchSummary(from, to),
    store.fetchEntries(buildFilter()),
    store.fetchPettyCash(),
  ])
}

// ── KPI styling ───────────────────────────────────────────────────────────────
const netCashClass = computed(() => {
  const net = store.summary?.netCashCents ?? 0
  if (net > 0) return 'text-success'
  if (net < 0) return 'text-danger'
  return ''
})

// ── Cash Out modal ────────────────────────────────────────────────────────────
const showCashOutModal = ref(false)
const cashOutSaving    = ref(false)
const cashOutError     = ref('')
const cashOutForm      = reactive({ category: '', amount: null, date: '', description: '' })

function todayStr() {
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

const cashOutDateError = computed(() => {
  if (!cashOutForm.date) return 'Date is required.'
  const today = todayStr()
  if (cashOutForm.date > today) return 'Date cannot be in the future.'
  return ''
})

const cashOutDescError = computed(() => {
  if (cashOutForm.category === 'OTHER' && !cashOutForm.description?.trim()) {
    return 'Description is required when category is Other.'
  }
  return ''
})

const cashOutFormValid = computed(() => {
  return cashOutForm.category
    && cashOutForm.amount
    && cashOutForm.date
    && !cashOutDateError.value
    && !cashOutDescError.value
})

function openCashOut() {
  cashOutForm.category    = ''
  cashOutForm.amount      = null
  cashOutForm.date        = todayStr()
  cashOutForm.description = ''
  cashOutError.value      = ''
  showCashOutModal.value  = true
}

async function submitCashOut() {
  if (!cashOutFormValid.value) return
  cashOutSaving.value = true
  cashOutError.value  = ''
  try {
    await store.recordCashOut({
      category:    cashOutForm.category,
      amountCents: Math.round(cashOutForm.amount * 100),
      description: cashOutForm.description.trim() || null,
      date:        cashOutForm.date,
    })
    showCashOutModal.value = false
    await load()
  } catch (e) {
    cashOutError.value = e.message
  } finally {
    cashOutSaving.value = false
  }
}

// ── Reconcile modal ───────────────────────────────────────────────────────────
const showReconcileModal  = ref(false)
const reconcileSaving     = ref(false)
const reconcileError      = ref('')
const reconcileConfirming = ref(false)
const reconcileForm       = reactive({ amount: null, notes: '' })

function openReconcile() {
  reconcileForm.amount    = store.pettyCash
    ? store.pettyCash.replenishmentAmountCents / 100
    : null
  reconcileForm.notes     = ''
  reconcileError.value    = ''
  reconcileConfirming.value = false
  showReconcileModal.value = true
}

async function confirmReconcile() {
  if (!reconcileForm.amount) return
  reconcileSaving.value = true
  reconcileError.value  = ''
  try {
    await store.reconcilePettyCash({
      replenishmentAmountCents: Math.round(reconcileForm.amount * 100),
      notes: reconcileForm.notes.trim() || null,
    })
    showReconcileModal.value = false
    await load()
  } catch (e) {
    reconcileError.value = e.message
    reconcileConfirming.value = false
  } finally {
    reconcileSaving.value = false
  }
}

// ── Formatters ────────────────────────────────────────────────────────────────
function fmt(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

function formatDate(d) {
  if (!d) return '—'
  const str = typeof d === 'string' ? d : d
  // Handle both date-only strings and ISO timestamps
  const dateStr = str.includes('T') ? str.split('T')[0] : str
  return new Date(dateStr + 'T00:00:00').toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}

onMounted(() => load())
</script>
