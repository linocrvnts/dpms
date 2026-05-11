<template>
  <PageHeader title="Payroll" pretitle="Team" />

  <div class="page-body">
    <div class="container-xl">

      <!-- Tab nav + period filter -->
      <div class="card mb-4">
        <div class="card-header">
          <ul class="nav nav-tabs card-header-tabs" data-bs-toggle="tabs" role="tablist">
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link" :class="{ active: activeTab === 'daily' }"
                 @click.prevent="activeTab = 'daily'" role="tab">
                <i class="icon ti ti-calendar-stats me-2"></i>Daily Summary
              </a>
            </li>
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link" :class="{ active: activeTab === 'payroll' }"
                 @click.prevent="activeTab = 'payroll'" role="tab">
                <i class="icon ti ti-wallet me-2"></i>Payroll
              </a>
            </li>
          </ul>
        </div>

        <!-- Period filter -->
        <div class="card-body py-3">
          <div class="d-flex flex-wrap gap-2 align-items-center">
            <!-- Payroll type toggle (only on payroll tab) -->
            <div v-if="activeTab === 'payroll'" class="btn-group me-2" role="group" aria-label="Payroll type">
              <button type="button" class="btn btn-sm"
                      :class="payrollType === 'dentist' ? 'btn-primary' : 'btn-ghost-secondary'"
                      @click="payrollType = 'dentist'">
                Dentist Payroll
              </button>
              <button type="button" class="btn btn-sm"
                      :class="payrollType === 'staff' ? 'btn-primary' : 'btn-ghost-secondary'"
                      @click="payrollType = 'staff'">
                Staff Payroll
              </button>
            </div>

            <select class="form-select w-auto" v-model="selectedYear" aria-label="Year">
              <option v-for="y in yearOptions" :key="y" :value="y">{{ y }}</option>
            </select>
            <select class="form-select w-auto" v-model="selectedMonth" aria-label="Month">
              <option v-for="(m, i) in MONTHS" :key="i" :value="i + 1">{{ m }}</option>
            </select>
            <select v-if="activeTab === 'payroll'" class="form-select w-auto"
                    v-model="selectedHalf" aria-label="Pay period">
              <option v-for="opt in periodOptions" :key="opt.value" :value="opt.value">
                {{ opt.label }}
              </option>
            </select>
            <button class="btn btn-primary" @click="loadReport" :disabled="store.loading">
              <span v-if="store.loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
              <i v-else class="icon ti ti-refresh me-1"></i>
              Generate
            </button>
            <span class="text-secondary small ms-1">{{ periodLabel }}</span>
          </div>
        </div>
      </div>

      <!-- Error -->
      <div v-if="store.error" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ store.error }}</div>
        <a class="btn-close" @click="store.error = ''" aria-label="close"></a>
      </div>

      <!-- ── Daily Summary tab ──────────────────────────────────────────────── -->
      <div v-if="activeTab === 'daily'">

        <!-- KPI totals -->
        <div v-if="store.dailySummaries.length" class="row row-deck row-cards mb-4">
          <div class="col-sm-6 col-lg-4">
            <div class="card">
              <div class="card-body">
                <div class="subheader">Total collected</div>
                <div class="d-flex align-items-baseline">
                  <div class="h1 mb-0 me-2">{{ fmt(dailyTotals.collected) }}</div>
                </div>
              </div>
            </div>
          </div>
          <div class="col-sm-6 col-lg-4">
            <div class="card">
              <div class="card-body">
                <div class="subheader">Total expenses</div>
                <div class="d-flex align-items-baseline">
                  <div class="h1 mb-0 me-2 text-danger">{{ fmt(dailyTotals.expenses) }}</div>
                </div>
              </div>
            </div>
          </div>
          <div class="col-sm-6 col-lg-4">
            <div class="card">
              <div class="card-body">
                <div class="subheader">Net cash</div>
                <div class="d-flex align-items-baseline">
                  <div class="h1 mb-0 me-2" :class="dailyTotals.net >= 0 ? 'text-success' : 'text-danger'">
                    {{ fmt(dailyTotals.net) }}
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- Daily table -->
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Daily Breakdown</h3>
          </div>

          <div v-if="store.loading" class="card-body text-center text-secondary py-5">
            <div class="spinner-border spinner-border-sm me-2" role="status"></div>
            Generating…
          </div>

          <div v-else-if="store.dailySummaries.length === 0" class="card-body text-center text-secondary py-5">
            <i class="icon ti ti-calendar-stats" style="font-size:3rem;opacity:.3;"></i>
            <div class="mt-2">Select a period and click <strong>Generate</strong>.</div>
          </div>

          <div v-else class="table-responsive payroll-daily-summary-table-wrapper">
            <table class="table table-vcenter table-hover table-nowrap card-table">
              <thead>
                <tr>
                  <th>Date</th>
                  <th class="text-end">Collected</th>
                  <th class="text-end">Cash</th>
                  <th class="text-end">GCash</th>
                  <th class="text-end">Transfer</th>
                  <th class="text-end">Card</th>
                  <th class="text-end">Expenses</th>
                  <th class="text-end">Int. Transfers</th>
                  <th class="text-end">Net cash</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="d in store.dailySummaries" :key="d.date">
                  <td class="fw-medium">{{ formatDate(d.date) }}</td>
                  <td class="text-end">{{ fmt(d.totalCollectedCents) }}</td>
                  <td class="text-end">{{ fmt(d.cashCollectedCents) }}</td>
                  <td class="text-end">{{ fmt(d.gcashCollectedCents) }}</td>
                  <td class="text-end">{{ fmt(d.transferCollectedCents) }}</td>
                  <td class="text-end">{{ fmt(d.cardCollectedCents) }}</td>
                  <td class="text-end text-danger">{{ fmt(d.totalExpensesCents) }}</td>
                  <td class="text-end text-secondary">{{ fmt(d.totalInternalTransfersCents) }}</td>
                  <td class="text-end" :class="d.netCashCents >= 0 ? 'text-success' : 'text-danger'">
                    {{ fmt(d.netCashCents) }}
                  </td>
                </tr>
              </tbody>
              <tfoot>
                <tr class="fw-bold">
                  <td>Total</td>
                  <td class="text-end">{{ fmt(dailyTotals.collected) }}</td>
                  <td class="text-end">{{ fmt(dailyTotals.cash) }}</td>
                  <td class="text-end">{{ fmt(dailyTotals.gcash) }}</td>
                  <td class="text-end">{{ fmt(dailyTotals.transfer) }}</td>
                  <td class="text-end">{{ fmt(dailyTotals.card) }}</td>
                  <td class="text-end text-danger">{{ fmt(dailyTotals.expenses) }}</td>
                  <td class="text-end text-secondary">{{ fmt(dailyTotals.internalTransfers) }}</td>
                  <td class="text-end" :class="dailyTotals.net >= 0 ? 'text-success' : 'text-danger'">
                    {{ fmt(dailyTotals.net) }}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      </div>

      <!-- ── Payroll tab ────────────────────────────────────────────────────── -->
      <div v-else-if="activeTab === 'payroll'">

        <!-- KPI totals -->
        <div v-if="store.payroll" class="row row-deck row-cards mb-4">
          <div class="col-sm-6 col-lg-4">
            <div class="card">
              <div class="card-body">
                <div class="subheader">Total Base Salary</div>
                <div class="d-flex align-items-baseline">
                  <div class="h1 mb-0 me-2">{{ fmt(store.payroll.totalBaseSalaryCents) }}</div>
                </div>
              </div>
            </div>
          </div>
          <div class="col-sm-6 col-lg-4">
            <div class="card">
              <div class="card-body">
                <div class="subheader">Total Commissions</div>
                <div class="d-flex align-items-baseline">
                  <div class="h1 mb-0 me-2 text-green">{{ fmt(store.payroll.totalCommissionCents) }}</div>
                </div>
              </div>
            </div>
          </div>
          <div class="col-sm-6 col-lg-4">
            <div class="card">
              <div class="card-body">
                <div class="subheader">Total Payroll</div>
                <div class="small text-secondary mb-1">Base + Commission</div>
                <div class="d-flex align-items-baseline">
                  <div class="h1 mb-0 me-2 text-primary">{{ fmt(store.payroll.totalPayrollCents) }}</div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- Payroll table -->
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Payroll Breakdown</h3>
            <div class="card-actions">
              <span class="text-secondary small">{{ periodLabel }}</span>
            </div>
          </div>

          <div v-if="store.loading" class="card-body text-center text-secondary py-5">
            <div class="spinner-border spinner-border-sm me-2" role="status"></div>
            Generating…
          </div>

          <div v-else-if="!store.payroll" class="card-body text-center text-secondary py-5">
            <i class="icon ti ti-wallet" style="font-size:3rem;opacity:.3;"></i>
            <div class="mt-2">Select a pay period and click <strong>Generate</strong>.</div>
          </div>

          <div v-else class="table-responsive">
            <table class="table table-vcenter table-hover table-nowrap card-table">
              <thead>
                <tr>
                  <th>Staff member</th>
                  <th>Role</th>
                  <th class="text-end">Days worked</th>
                  <th class="text-end">Absent</th>
                  <th class="text-end">Paid leave</th>
                  <th class="text-end" title="Payable Days = Present + Half Days (0.5) + Paid Leave">Payable Days</th>
                  <th class="text-end">Daily rate</th>
                  <th class="text-end">Base salary</th>
                  <th class="text-end">Commission</th>
                  <th class="text-end">Total pay</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="e in store.payroll.entries" :key="e.userId">
                  <td class="fw-medium">{{ e.staffName }}</td>
                  <td>
                    <span class="badge bg-blue-lt">{{ e.role?.replace(/^\w/, c => c.toUpperCase()) }}</span>
                  </td>
                  <td class="text-end">{{ e.daysWorked }}</td>
                  <td class="text-end">{{ e.daysAbsent }}</td>
                  <td class="text-end">{{ e.daysPaidLeave }}</td>
                  <td class="text-end fw-medium" title="Payable Days = Present + Half Days (0.5) + Paid Leave">{{ e.payableDays }}</td>
                  <td class="text-end">{{ fmt(e.dailyRateCents) }}</td>
                  <td class="text-end">{{ fmt(e.baseSalaryCents) }}</td>
                  <td class="text-end">
                    <a v-if="e.commissionCents"
                       href="#"
                       class="text-decoration-none commission-link"
                       @click.prevent="openCommissionBreakdown(e)">
                      {{ fmt(e.commissionCents) }}
                    </a>
                    <span v-else class="text-secondary">—</span>
                  </td>
                  <td class="text-end fw-semibold">{{ fmt(e.totalPayCents) }}</td>
                </tr>
                <tr v-if="store.payroll.entries.length === 0">
                  <td colspan="10" class="text-center text-secondary py-5">
                    No payroll data for this period.
                  </td>
                </tr>
              </tbody>
              <tfoot v-if="store.payroll.entries.length > 0">
                <tr class="fw-bold">
                  <td colspan="7">Total</td>
                  <td class="text-end">{{ fmt(store.payroll.totalBaseSalaryCents) }}</td>
                  <td class="text-end">{{ fmt(store.payroll.totalCommissionCents) }}</td>
                  <td class="text-end">{{ fmt(store.payroll.totalPayrollCents) }}</td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      </div>

    </div>
  </div>

  <!-- Commission Breakdown Modal -->
  <CommissionBreakdownModal
    v-model="showBreakdownModal"
    :user-id="selectedCommissionUserId"
    :date-from="selectedCommissionPeriod?.from"
    :date-to="selectedCommissionPeriod?.to"
    :staff-name="selectedCommissionStaffName"
  />
</template>

<script setup>
import { ref, computed, onMounted, watch } from 'vue'
import { usePayrollStore } from '@/stores/payroll'
import PageHeader from '@/components/ui/PageHeader.vue'
import CommissionBreakdownModal from '@/components/payroll/CommissionBreakdownModal.vue'

const store = usePayrollStore()

// ── Tab ───────────────────────────────────────────────────────────────────────
const activeTab = ref('daily')

// ── Payroll type toggle (Task 44) ─────────────────────────────────────────────
const payrollType = ref('dentist')

// ── Period ────────────────────────────────────────────────────────────────────
const MONTHS = [
  'January','February','March','April','May','June',
  'July','August','September','October','November','December',
]

const now           = new Date()
const selectedYear  = ref(now.getFullYear())
const selectedMonth = ref(now.getMonth() + 1)
const selectedHalf  = ref('1')

const yearOptions = computed(() => {
  const y = now.getFullYear()
  return [y, y - 1, y - 2]
})

// ── Period options based on payroll type (Task 45) ────────────────────────────
const periodOptions = computed(() => {
  if (payrollType.value === 'dentist') {
    return [
      { value: '1', label: '5th – 19th' },
      { value: '2', label: '20th – 4th' },
    ]
  }
  return [
    { value: '1', label: '1st – 15th' },
    { value: '2', label: '16th – End' },
  ]
})

// Reset selectedHalf when payroll type changes
watch(payrollType, () => {
  selectedHalf.value = '1'
})

const periodLabel = computed(() => {
  const monthName = MONTHS[selectedMonth.value - 1]
  if (activeTab.value === 'payroll') {
    const opt = periodOptions.value.find(o => o.value === selectedHalf.value)
    const half = opt ? opt.label : ''
    return `${monthName} ${selectedYear.value} (${half})`
  }
  return `${monthName} ${selectedYear.value}`
})

function periodDates() {
  const y = selectedYear.value
  const m = selectedMonth.value

  if (activeTab.value === 'payroll') {
    if (payrollType.value === 'dentist') {
      // Dentist periods: 5th–19th, 20th–4th (next month)
      if (selectedHalf.value === '1') {
        return {
          from: `${y}-${String(m).padStart(2, '0')}-05`,
          to:   `${y}-${String(m).padStart(2, '0')}-19`,
        }
      } else {
        // 20th of current month to 4th of next month
        const nextMonth = m === 12 ? 1 : m + 1
        const nextYear = m === 12 ? y + 1 : y
        return {
          from: `${y}-${String(m).padStart(2, '0')}-20`,
          to:   `${nextYear}-${String(nextMonth).padStart(2, '0')}-04`,
        }
      }
    } else {
      // Staff periods: 1st–15th, 16th–End
      if (selectedHalf.value === '1') {
        return {
          from: `${y}-${String(m).padStart(2, '0')}-01`,
          to:   `${y}-${String(m).padStart(2, '0')}-15`,
        }
      } else {
        const lastDay = new Date(y, m, 0).getDate()
        return {
          from: `${y}-${String(m).padStart(2, '0')}-16`,
          to:   `${y}-${String(m).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`,
        }
      }
    }
  }

  // Daily summary: full month
  const lastDay = new Date(y, m, 0).getDate()
  return {
    from: `${y}-${String(m).padStart(2, '0')}-01`,
    to:   `${y}-${String(m).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`,
  }
}

// ── Daily totals ──────────────────────────────────────────────────────────────
const dailyTotals = computed(() => {
  const s = store.dailySummaries
  return {
    collected:         s.reduce((a, d) => a + d.totalCollectedCents, 0),
    cash:              s.reduce((a, d) => a + d.cashCollectedCents, 0),
    gcash:             s.reduce((a, d) => a + d.gcashCollectedCents, 0),
    transfer:          s.reduce((a, d) => a + d.transferCollectedCents, 0),
    card:              s.reduce((a, d) => a + d.cardCollectedCents, 0),
    expenses:          s.reduce((a, d) => a + d.totalExpensesCents, 0),
    internalTransfers: s.reduce((a, d) => a + d.totalInternalTransfersCents, 0),
    net:               s.reduce((a, d) => a + d.netCashCents, 0),
  }
})

// ── Commission breakdown (Task 49) ───────────────────────────────────────────
const showBreakdownModal = ref(false)
const selectedCommissionUserId = ref(null)
const selectedCommissionPeriod = ref(null)
const selectedCommissionStaffName = ref('')

function openCommissionBreakdown(entry) {
  const { from, to } = periodDates()
  selectedCommissionUserId.value = entry.userId
  selectedCommissionPeriod.value = { from, to }
  selectedCommissionStaffName.value = entry.staffName
  showBreakdownModal.value = true
}

// ── Load ──────────────────────────────────────────────────────────────────────
async function loadReport() {
  const { from, to } = periodDates()
  if (activeTab.value === 'daily') {
    await store.fetchDailySummaries(from, to)
  } else {
    await store.fetchPayroll(from, to)
  }
}

watch(activeTab, () => loadReport())

// ── Formatters ────────────────────────────────────────────────────────────────
function fmt(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

function formatDate(d) {
  if (!d) return '—'
  return new Date(d + 'T00:00:00').toLocaleDateString('en-PH', {
    weekday: 'short', month: 'short', day: 'numeric',
  })
}

onMounted(() => loadReport())
</script>

<style scoped>
.commission-link {
  cursor: pointer;
  color: inherit;
}
.commission-link:hover {
  text-decoration: underline !important;
}
</style>
