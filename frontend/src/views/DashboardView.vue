<template>
  <PageHeader title="Dashboard" pretitle="Overview" :subtitle="todayLabel">
    <template #actions>
      <RouterLink to="/appointments" class="btn btn-primary">
        <i class="icon ti ti-plus me-1"></i> New Appointment
      </RouterLink>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- ── KPI Cards ──────────────────────────────────────────────────── -->
      <div class="row row-deck row-cards mb-4">

        <!-- Today's appointments -->
        <div class="col-sm-6 col-lg-3">
          <div class="card card-sm">
            <div class="card-body">
              <div class="row align-items-center">
                <div class="col-auto">
                  <span class="avatar bg-azure-lt">
                    <i class="ti ti-calendar-event"></i>
                  </span>
                </div>
                <div class="col">
                  <div class="subheader">Today's appointments</div>
                  <div class="h1 mb-0">{{ loading ? '…' : stats?.todayTotal ?? 0 }}</div>
                </div>
              </div>
              <div v-if="!loading && stats" class="mt-3 d-flex gap-2 flex-wrap">
                <span class="badge bg-blue-lt">{{ stats.todayConfirmed }} confirmed</span>
                <span class="badge bg-warning-lt">{{ stats.todayPending }} pending</span>
                <span class="badge bg-success-lt">{{ stats.todayCompleted }} done</span>
              </div>
            </div>
          </div>
        </div>

        <!-- Active patients -->
        <div class="col-sm-6 col-lg-3">
          <div class="card card-sm">
            <div class="card-body">
              <div class="row align-items-center">
                <div class="col-auto">
                  <span class="avatar bg-success-lt">
                    <i class="ti ti-users"></i>
                  </span>
                </div>
                <div class="col">
                  <div class="subheader">Active patients</div>
                  <div class="h1 mb-0">{{ loading ? '…' : stats?.totalPatients ?? 0 }}</div>
                </div>
              </div>
              <div v-if="!loading && stats" class="mt-3 text-secondary small">
                <span class="text-success fw-medium">+{{ stats.newPatientsMonth }}</span>
                new this month
              </div>
            </div>
          </div>
        </div>

        <!-- Monthly revenue -->
        <div class="col-sm-6 col-lg-3">
          <div class="card card-sm">
            <div class="card-body">
              <div class="row align-items-center">
                <div class="col-auto">
                  <span class="avatar bg-warning-lt">
                    <i class="ti ti-cash"></i>
                  </span>
                </div>
                <div class="col">
                  <div class="subheader">Billed this month</div>
                  <div class="h1 mb-0">{{ loading ? '…' : formatMoney(stats?.monthBilledCents) }}</div>
                </div>
              </div>
              <div v-if="!loading && stats" class="mt-3 text-secondary small">
                <span class="text-success fw-medium">{{ formatMoney(stats.monthCollectedCents) }}</span>
                collected ·
                <span class="text-danger fw-medium">{{ formatMoney(stats.monthOutstandingCents) }}</span>
                outstanding
              </div>
            </div>
          </div>
        </div>

        <!-- Pending invoices / low stock -->
        <div class="col-sm-6 col-lg-3">
          <div class="card card-sm">
            <div class="card-body">
              <div class="row align-items-center">
                <div class="col-auto">
                  <span class="avatar bg-danger-lt">
                    <i class="ti ti-alert-circle"></i>
                  </span>
                </div>
                <div class="col">
                  <div class="subheader">Pending invoices</div>
                  <div class="h1 mb-0">{{ loading ? '…' : stats?.pendingInvoices ?? 0 }}</div>
                </div>
              </div>
              <div v-if="!loading && stats" class="mt-3 text-secondary small">
                <span :class="stats.lowStockCount > 0 ? 'text-warning fw-medium' : ''">
                  {{ stats.lowStockCount }}
                </span>
                low stock item{{ stats.lowStockCount !== 1 ? 's' : '' }}
              </div>
            </div>
          </div>
        </div>

      </div>

      <!-- ── Revenue trend + Today's schedule ──────────────────────────── -->
      <div class="row row-deck row-cards mb-4">

        <!-- Revenue trend (last 6 months) -->
        <div class="col-12 col-lg-5">
          <div class="card">
            <div class="card-header">
              <h3 class="card-title">Revenue Trend</h3>
              <div class="card-options">
                <span class="text-secondary small">Last 6 months</span>
              </div>
            </div>
            <div class="card-body">
              <div v-if="loading" class="text-center text-secondary py-5">
                <div class="spinner-border spinner-border-sm" role="status"></div>
              </div>
              <div v-else-if="trend.length === 0" class="text-center text-secondary py-5">
                No billing data yet.
              </div>
              <div v-else ref="chartEl" style="min-height:160px;"></div>
            </div>
          </div>
        </div>

        <!-- Today's schedule -->
        <div class="col-12 col-lg-7">
          <div class="card">
            <div class="card-header">
              <h3 class="card-title">Today's Schedule</h3>
              <div class="card-options">
                <RouterLink to="/appointments" class="btn btn-sm btn-ghost-secondary">
                  View all
                </RouterLink>
              </div>
            </div>
            <div v-if="loadingAppts" class="card-body text-center text-secondary py-5">
              <div class="spinner-border spinner-border-sm" role="status"></div>
            </div>
            <div v-else-if="todayAppts.length === 0" class="card-body text-center text-secondary py-5">
              No appointments today.
            </div>
            <div v-else class="table-responsive">
              <table class="table table-vcenter table-nowrap card-table">
                <thead>
                  <tr>
                    <th>Time</th>
                    <th>Patient</th>
                    <th>Treatment</th>
                    <th>Dentist</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="appt in todayAppts" :key="appt.id">
                    <td class="text-secondary">{{ formatTime(appt.startTime) }}</td>
                    <td>
                      <div class="d-flex align-items-center">
                        <span class="avatar avatar-xs avatar-rounded me-2"
                              :style="{ backgroundColor: avatarColor(appt.patientName), color: '#fff' }">
                          {{ initials(appt.patientName) }}
                        </span>
                        {{ appt.patientName ?? '—' }}
                      </div>
                    </td>
                    <td>{{ appt.treatmentName ?? '—' }}</td>
                    <td>{{ appt.dentistName ?? '—' }}</td>
                    <td><AppointmentStatusBadge :status="appt.status" /></td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>
        </div>

      </div>

      <!-- ── Upcoming + Low stock ───────────────────────────────────────── -->
      <div class="row row-deck row-cards">

        <!-- Upcoming appointments (next 7 days) -->
        <div class="col-12 col-lg-8">
          <div class="card">
            <div class="card-header">
              <h3 class="card-title">Upcoming (Next 7 Days)</h3>
              <div class="card-options">
                <span v-if="!loading && stats" class="badge bg-blue-lt">
                  {{ stats.upcoming7Days }} appointment{{ stats.upcoming7Days !== 1 ? 's' : '' }}
                </span>
              </div>
            </div>
            <div v-if="loadingAppts" class="card-body text-center text-secondary py-5">
              <div class="spinner-border spinner-border-sm" role="status"></div>
            </div>
            <div v-else-if="upcomingAppts.length === 0" class="card-body text-center text-secondary py-5">
              No upcoming appointments.
            </div>
            <div v-else class="list-group list-group-flush">
              <div v-for="appt in upcomingAppts" :key="appt.id" class="list-group-item">
                <div class="row align-items-center">
                  <div class="col-auto">
                    <div class="text-center" style="width:40px;">
                      <div class="text-secondary small">{{ formatMonthShort(appt.date) }}</div>
                      <div class="fw-bold h1 mb-0">{{ formatDay(appt.date) }}</div>
                    </div>
                  </div>
                  <div class="col text-truncate">
                    <div class="fw-medium">{{ appt.patientName ?? '—' }}</div>
                    <div class="text-secondary small">
                      {{ appt.treatmentName ?? '—' }} · {{ formatTime(appt.startTime) }}
                    </div>
                  </div>
                  <div class="col-auto">
                    <span v-if="appt.dentistName" class="badge bg-blue-lt">{{ appt.dentistName }}</span>
                    <span v-else class="text-secondary small">Unassigned</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- Low stock alerts -->
        <div class="col-12 col-lg-4">
          <div class="card">
            <div class="card-header">
              <h3 class="card-title">Low Stock Alerts</h3>
              <div class="card-options">
                <RouterLink to="/inventory" class="btn btn-sm btn-ghost-secondary">
                  View inventory
                </RouterLink>
              </div>
            </div>
            <div v-if="loadingInventory" class="card-body text-center text-secondary py-5">
              <div class="spinner-border spinner-border-sm" role="status"></div>
            </div>
            <div v-else-if="lowStockItems.length === 0" class="card-body text-center text-secondary py-5">
              <i class="icon ti ti-circle-check text-success mb-2" style="font-size:2rem;"></i>
              <div>All items are well stocked.</div>
            </div>
            <div v-else class="list-group list-group-flush">
              <div v-for="item in lowStockItems" :key="item.id" class="list-group-item">
                <div class="row align-items-center">
                  <div class="col text-truncate">
                    <div class="fw-medium">{{ item.name }}</div>
                    <div class="text-secondary small">{{ item.category }}</div>
                  </div>
                  <div class="col-auto">
                    <span class="badge"
                          :class="item.stockQuantity === 0 ? 'bg-danger-lt' : 'bg-warning-lt'">
                      {{ item.stockQuantity }} / {{ item.minStockQuantity }}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

      </div>

    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch, defineComponent, h } from 'vue'
import { RouterLink } from 'vue-router'
import PageHeader from '@/components/ui/PageHeader.vue'
import { gql } from '@/lib/gqlClient'
import ApexCharts from 'apexcharts'

// ── Appointment status badge ──────────────────────────────────────────────────
const AppointmentStatusBadge = defineComponent({
  props: { status: String },
  setup(props) {
    const MAP = {
      PENDING:   { label: 'Pending',   color: 'warning' },
      CONFIRMED: { label: 'Confirmed', color: 'blue'    },
      COMPLETED: { label: 'Completed', color: 'success' },
      CANCELLED: { label: 'Cancelled', color: 'danger'  },
      NO_SHOW:   { label: 'No show',   color: 'secondary'},
    }
    return () => {
      const s = MAP[props.status] ?? { label: props.status, color: 'secondary' }
      return h('span', { class: `badge bg-${s.color}-lt` }, s.label)
    }
  },
})

// ── GraphQL ───────────────────────────────────────────────────────────────────
const DASHBOARD_QUERY = `
  query Dashboard {
    dashboardStats {
      todayTotal todayConfirmed todayPending todayCompleted upcoming7Days
      totalPatients newPatientsMonth
      monthBilledCents monthCollectedCents monthOutstandingCents pendingInvoices
      lowStockCount
    }
    revenueTrend(months: 6) { month billedCents collectedCents }
  }
`

const TODAY_APPTS_QUERY = `
  query TodayAppointments($filter: AppointmentFilter) {
    appointments(filter: $filter) {
      items {
        id date startTime patientName treatmentName dentistName status
      }
    }
  }
`

const UPCOMING_QUERY = `
  query UpcomingAppointments($filter: AppointmentFilter) {
    appointments(filter: $filter) {
      items {
        id date startTime patientName treatmentName dentistName status
      }
    }
  }
`

const LOW_STOCK_QUERY = `
  query LowStock {
    inventoryItems(filter: { lowStock: true, pageSize: 10 }) {
      items { id name category stockQuantity minStockQuantity }
    }
  }
`

// ── State ─────────────────────────────────────────────────────────────────────
const loading          = ref(true)
const loadingAppts     = ref(true)
const loadingInventory = ref(true)
const stats            = ref(null)
const trend            = ref([])
const todayAppts       = ref([])
const upcomingAppts    = ref([])
const lowStockItems    = ref([])
const chartEl          = ref(null)
let   chartInstance    = null

const TODAY = new Date().toISOString().split('T')[0]
const IN7   = new Date(Date.now() + 7 * 86400000).toISOString().split('T')[0]

const todayLabel = computed(() =>
  new Date().toLocaleDateString('en-PH', { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })
)

// ── Revenue chart (ApexCharts) ────────────────────────────────────────────────
function renderChart() {
  if (!chartEl.value || trend.value.length === 0) return
  chartInstance?.destroy()

  const primary = getComputedStyle(document.documentElement)
    .getPropertyValue('--tblr-primary').trim() || '#d6336c'
  const success = getComputedStyle(document.documentElement)
    .getPropertyValue('--tblr-success').trim() || '#2fb344'

  const categories = trend.value.map(p => formatMonth(p.month))
  const billed     = trend.value.map(p => +(p.billedCents    / 100).toFixed(2))
  const collected  = trend.value.map(p => +(p.collectedCents / 100).toFixed(2))

  chartInstance = new ApexCharts(chartEl.value, {
    chart: {
      type: 'line',
      height: 160,
      toolbar: { show: false },
      zoom: { enabled: false },
      fontFamily: 'inherit',
      animations: { enabled: false },
    },
    series: [
      { name: 'Billed',    data: billed    },
      { name: 'Collected', data: collected },
    ],
    colors: [primary, success],
    stroke: { width: 2, curve: 'smooth' },
    markers: { size: 3 },
    xaxis: {
      categories,
      labels: { style: { fontSize: '11px' } },
      axisBorder: { show: false },
      axisTicks: { show: false },
    },
    yaxis: {
      labels: {
        formatter: v => '₱' + (v >= 1000 ? (v / 1000).toFixed(0) + 'k' : v),
        style: { fontSize: '11px' },
      },
    },
    grid: { borderColor: 'var(--tblr-border-color)', strokeDashArray: 4 },
    legend: { position: 'top', fontSize: '12px', fontFamily: 'inherit' },
    tooltip: {
      y: { formatter: v => '₱' + v.toLocaleString('en-PH', { minimumFractionDigits: 2 }) },
    },
    dataLabels: { enabled: false },
  })
  chartInstance.render()
}

watch([chartEl, trend], () => {
  if (chartEl.value && trend.value.length > 0) renderChart()
})

onUnmounted(() => chartInstance?.destroy())

function formatMonth(ym) {
  const [y, m] = ym.split('-')
  return new Date(+y, +m - 1).toLocaleString('en-PH', { month: 'short' })
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatMoney(cents) {
  if (!cents) return '₱0'
  return '₱' + (cents / 100).toLocaleString('en-PH', { maximumFractionDigits: 0 })
}

function formatTime(t) {
  if (!t) return '—'
  const [h, m] = t.split(':')
  const hour = parseInt(h)
  return `${hour % 12 || 12}:${m} ${hour >= 12 ? 'PM' : 'AM'}`
}

function formatMonthShort(d) {
  return new Date(d + 'T00:00:00').toLocaleString('en-PH', { month: 'short' }).toUpperCase()
}

function formatDay(d) {
  return new Date(d + 'T00:00:00').getDate()
}

const AVATAR_COLORS = ['#066fd1','#2fb344','#ae3ec9','#f76707','#d63939','#be185d','#4263eb']
function avatarColor(name) {
  if (!name) return AVATAR_COLORS[0]
  let h = 0
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) & 0xffffffff
  return AVATAR_COLORS[Math.abs(h) % AVATAR_COLORS.length]
}
function initials(name) {
  if (!name) return '?'
  return name.split(' ').map(w => w[0]).join('').slice(0, 2).toUpperCase()
}

// ── Load ──────────────────────────────────────────────────────────────────────
onMounted(async () => {
  // Dashboard stats + revenue trend
  gql(DASHBOARD_QUERY).then(data => {
    stats.value = data.dashboardStats
    trend.value = data.revenueTrend ?? []
    loading.value = false
  }).catch(() => { loading.value = false })

  // Today's appointments
  gql(TODAY_APPTS_QUERY, {
    filter: { date: TODAY, pageSize: 50 },
  }).then(data => {
    todayAppts.value = (data.appointments.items ?? [])
      .sort((a, b) => a.startTime < b.startTime ? -1 : 1)
    loadingAppts.value = false
  }).catch(() => { loadingAppts.value = false })

  // Upcoming (next 7 days, excluding today)
  const tomorrow = new Date(Date.now() + 86400000).toISOString().split('T')[0]
  gql(UPCOMING_QUERY, {
    filter: { dateFrom: tomorrow, dateTo: IN7, pageSize: 20 },
  }).then(data => {
    upcomingAppts.value = data.appointments.items ?? []
  }).catch(() => {})

  // Low stock
  gql(LOW_STOCK_QUERY).then(data => {
    lowStockItems.value = data.inventoryItems?.items ?? []
    loadingInventory.value = false
  }).catch(() => { loadingInventory.value = false })
})
</script>
