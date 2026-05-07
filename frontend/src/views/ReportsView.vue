<template>
  <PageHeader title="Reports &amp; Analytics" pretitle="Insights" />

  <div class="page-body">
    <div class="container-xl">

      <!-- ── Revenue card ─────────────────────────────────────────────── -->
      <div class="card">
        <div class="card-header">
          <h3 class="card-title">Revenue</h3>
        </div>

        <!-- Filter bar -->
        <div class="card-body py-3 border-bottom">
          <div class="d-flex flex-wrap gap-2 align-items-center">
            <select class="form-select w-auto" v-model="selectedYear" aria-label="Year">
              <option v-for="y in yearOptions" :key="y" :value="y">{{ y }}</option>
            </select>
            <select class="form-select w-auto" v-model="selectedMonth" aria-label="Month">
              <option :value="null">All months</option>
              <option v-for="(m, i) in MONTHS" :key="i" :value="i + 1">{{ m }}</option>
            </select>
            <button class="btn btn-primary" :disabled="revenueLoading" @click="loadRevenue">
              <span v-if="revenueLoading" class="spinner-border spinner-border-sm me-1" role="status"></span>
              <i v-else class="icon ti ti-refresh me-1"></i>
              Generate
            </button>
            <span class="text-secondary small ms-auto">{{ periodLabel }}</span>
          </div>
        </div>

        <!-- Revenue loading -->
        <div v-if="revenueLoading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading revenue data…
        </div>

        <!-- Revenue error -->
        <div v-else-if="revenueError" class="card-body">
          <div class="alert alert-danger alert-dismissible mb-0" role="alert">
            <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
            <div>{{ revenueError }}</div>
            <a class="btn-close" @click="revenueError = ''" aria-label="close"></a>
          </div>
        </div>

        <!-- Revenue empty (no data loaded yet) -->
        <div v-else-if="!summary" class="card-body text-center text-secondary py-5">
          <i class="icon ti ti-chart-bar" style="font-size:3rem;opacity:.3;"></i>
          <div class="mt-2">Select a period and click <strong>Generate</strong> to view revenue data.</div>
        </div>

        <!-- Revenue data -->
        <template v-else>
          <!-- KPI row inside card body -->
          <div class="card-body">
            <div class="row g-3">
              <div class="col-6 col-lg-3">
                <div class="subheader">Total billed</div>
                <div class="h1 mb-0">{{ fmt(summary.totalBilledCents) }}</div>
              </div>
              <div class="col-6 col-lg-3">
                <div class="subheader">Total collected</div>
                <div class="h1 mb-0 text-success">{{ fmt(summary.totalCollectedCents) }}</div>
              </div>
              <div class="col-6 col-lg-3">
                <div class="subheader">Outstanding</div>
                <div class="h1 mb-0 text-danger">{{ fmt(summary.totalOutstandingCents) }}</div>
              </div>
              <div class="col-6 col-lg-3">
                <div class="subheader">Collection rate</div>
                <div class="h1 mb-0">{{ collectionRate }}</div>
              </div>
            </div>
          </div>

          <!-- Revenue trend chart -->
          <div class="card-body border-top">
            <h3 class="card-title mb-3">Monthly Revenue Trend</h3>
            <apexchart
              type="area"
              height="260"
              :options="chartOptions"
              :series="chartSeries"
            />
          </div>
        </template>
      </div>

    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { gql } from '@/lib/gqlClient'
import PageHeader from '@/components/ui/PageHeader.vue'

// ── Period selection ──────────────────────────────────────────────────────────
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
  return `Full year ${selectedYear.value}`
})

// ── Revenue ───────────────────────────────────────────────────────────────────
const summary        = ref(null)
const revenueLoading = ref(false)
const revenueError   = ref('')
const trendData      = ref([])

const REVENUE_TREND_QUERY = `
  query RevenueTrend($year: Int!) {
    revenueTrend(year: $year) { month billedCents collectedCents }
  }
`

const BILLING_SUMMARY_QUERY = `
  query BillingSummary($year: Int, $month: Int) {
    billingSummary(year: $year, month: $month) {
      totalBilledCents totalCollectedCents totalOutstandingCents
    }
  }
`

async function loadRevenue() {
  revenueLoading.value = true
  revenueError.value   = ''
  try {
    const [trendRes, summaryRes] = await Promise.all([
      gql(REVENUE_TREND_QUERY, { year: selectedYear.value }),
      gql(BILLING_SUMMARY_QUERY, {
        year:  selectedYear.value,
        month: selectedMonth.value ?? undefined,
      }),
    ])
    trendData.value = trendRes.revenueTrend ?? []
    summary.value   = summaryRes.billingSummary
  } catch (e) {
    revenueError.value = e.message ?? 'Failed to load revenue data.'
  } finally {
    revenueLoading.value = false
  }
}

const collectionRate = computed(() => {
  const billed    = summary.value?.totalBilledCents ?? 0
  const collected = summary.value?.totalCollectedCents ?? 0
  if (!billed) return '—'
  return `${Math.round((collected / billed) * 100)}%`
})

const chartOptions = computed(() => ({
  chart: { type: 'area', toolbar: { show: false }, fontFamily: 'inherit' },
  stroke: { curve: 'smooth', width: 2 },
  fill: { type: 'gradient', gradient: { shadeIntensity: 1, opacityFrom: 0.4, opacityTo: 0.05 } },
  dataLabels: { enabled: false },
  xaxis: {
    categories: MONTHS,
    labels: { style: { fontSize: '12px' } },
  },
  yaxis: {
    labels: {
      formatter: v => `₱${(v / 100).toLocaleString('en-PH', { minimumFractionDigits: 0 })}`,
    },
  },
  tooltip: {
    y: {
      formatter: v => `₱${(v / 100).toLocaleString('en-PH', { minimumFractionDigits: 2 })}`,
    },
  },
  colors: [tblrColor('--tblr-primary', '#d6336c'), tblrColor('--tblr-success', '#2fb344')],
  grid: { borderColor: 'var(--tblr-border-color)' },
}))

const chartSeries = computed(() => {
  const billedByMonth = {}
  const collectedByMonth = {}
  for (const d of trendData.value) {
    const m = parseInt(d.month, 10)
    billedByMonth[m] = d.billedCents
    collectedByMonth[m] = d.collectedCents
  }
  return [
    {
      name: 'Revenue billed',
      data: Array.from({ length: 12 }, (_, i) => billedByMonth[i + 1] ?? 0),
    },
    {
      name: 'Revenue collected',
      data: Array.from({ length: 12 }, (_, i) => collectedByMonth[i + 1] ?? 0),
    },
  ]
})

// ── Helpers ───────────────────────────────────────────────────────────────────
function fmt(cents) {
  if (cents == null) return '—'
  return `₱${(cents / 100).toLocaleString('en-PH', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`
}

function tblrColor(varName, fallback) {
  return getComputedStyle(document.documentElement).getPropertyValue(varName).trim() || fallback
}

onMounted(() => loadRevenue())
</script>
