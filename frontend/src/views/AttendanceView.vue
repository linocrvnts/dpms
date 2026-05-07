<template>
  <PageHeader title="Attendance" pretitle="Team" />

  <div class="page-body">
    <div class="container-xl">

      <!-- Error -->
      <div v-if="attendanceStore.error" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ attendanceStore.error }}</div>
        <a class="btn-close" @click="attendanceStore.error = ''" aria-label="close"></a>
      </div>

      <!-- Success -->
      <div v-if="successMsg" class="alert alert-success alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-check"></i></div>
        <div>{{ successMsg }}</div>
        <a class="btn-close" @click="successMsg = ''" aria-label="close"></a>
      </div>

      <!-- Week navigation -->
      <div class="card mb-4">
        <div class="card-body py-3">
          <div class="d-flex flex-wrap align-items-center gap-3">
            <button class="btn btn-ghost-secondary btn-icon" @click="prevWeek" aria-label="Previous week">
              <i class="icon ti ti-chevron-left"></i>
            </button>
            <div class="fw-medium">
              {{ formatDate(weekDates[0]) }} — {{ formatDate(weekDates[6]) }}
            </div>
            <button class="btn btn-ghost-secondary btn-icon" @click="nextWeek" aria-label="Next week">
              <i class="icon ti ti-chevron-right"></i>
            </button>
            <button class="btn btn-ghost-secondary btn-sm" @click="goToCurrentWeek">Today</button>
            <div class="ms-auto d-flex align-items-center gap-2">
              <button
                v-if="todayStr && weekDates.includes(todayStr)"
                class="btn btn-outline-primary btn-sm"
                @click="markAllPresentToday"
              >
                <i class="icon ti ti-checks me-1"></i> Mark All Present Today
              </button>
              <button class="btn btn-primary" :disabled="!isDirty || saving" @click="saveAll">
                <span v-if="saving" class="spinner-border spinner-border-sm me-1" role="status"></span>
                <i v-else class="icon ti ti-device-floppy me-1"></i>
                Save Attendance
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- Timesheet grid -->
      <div class="card">
        <div v-if="attendanceStore.loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading…
        </div>

        <template v-else>
          <div class="table-responsive">
            <table class="table table-vcenter table-hover table-nowrap card-table">
              <thead>
                <tr>
                  <th style="min-width:180px">Staff member</th>
                  <th
                    v-for="d in weekDates"
                    :key="d"
                    class="text-center"
                    :class="{ 'bg-azure-lt': d === todayStr }"
                    style="min-width:100px"
                  >
                    <div class="small text-secondary">
                      {{ dayLabel(d) }}
                      <span v-if="d === todayStr" class="badge bg-azure-lt ms-1">Today</span>
                    </div>
                    <div>{{ shortDate(d) }}</div>
                  </th>
                  <th class="text-center" style="min-width:80px">Payable</th>
                  <th style="min-width:60px"></th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="s in staffList" :key="s.id">
                  <td class="fw-medium">
                    {{ s.firstName }} {{ s.lastName }}
                    <div class="text-secondary small">{{ s.role?.replace(/^\w/, c => c.toUpperCase()) }}</div>
                  </td>
                  <td
                    v-for="d in weekDates"
                    :key="d"
                    class="text-center p-1"
                    :class="{ 'bg-azure-lt': d === todayStr }"
                  >
                    <select
                      class="form-select form-select-sm text-center"
                      :class="[
                        statusClass(grid[s.id]?.[d]),
                        { 'text-muted': isFutureDate(d) }
                      ]"
                      :style="isFutureDate(d) ? 'opacity:0.5;pointer-events:none' : ''"
                      :disabled="isFutureDate(d)"
                      :value="grid[s.id]?.[d] ?? ''"
                      @change="setCell(s.id, d, $event.target.value)"
                      :aria-label="`${s.firstName} ${s.lastName} — ${shortDate(d)}`"
                    >
                      <option value="">—</option>
                      <option v-for="st in STATUSES" :key="st.value" :value="st.value" :title="st.label">
                        {{ st.short }}
                      </option>
                    </select>
                  </td>
                  <td class="text-center text-secondary">
                    {{ payableDays(s.id) }}
                  </td>
                  <td class="text-center p-1" @click.stop>
                    <div class="dropdown">
                      <a href="#" class="btn btn-sm btn-ghost-secondary btn-icon" data-bs-toggle="dropdown" aria-label="Row actions">
                        <i class="icon ti ti-dots-vertical"></i>
                      </a>
                      <div class="dropdown-menu dropdown-menu-end">
                        <a href="#" class="dropdown-item" @click.prevent="markWeekdaysPresent(s.id)">
                          <i class="ti ti-calendar-check dropdown-item-icon"></i> Mark Mon–Fri Present
                        </a>
                        <a
                          href="#"
                          class="dropdown-item"
                          :class="{ disabled: !canCopyYesterday(s.id) }"
                          @click.prevent="copyYesterday(s.id)"
                        >
                          <i class="ti ti-copy dropdown-item-icon"></i> Copy Yesterday → Today
                        </a>
                        <a href="#" class="dropdown-item text-danger" @click.prevent="clearWeek(s.id)">
                          <i class="ti ti-trash dropdown-item-icon"></i> Clear Week
                        </a>
                      </div>
                    </div>
                  </td>
                </tr>
                <tr v-if="staffList.length === 0">
                  <td :colspan="10" class="text-center text-secondary py-4">
                    No active staff members.
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <!-- Empty week guidance -->
          <div v-if="staffList.length > 0 && !hasAnyEntries" class="card-body text-center text-secondary py-4 border-top">
            <div>No attendance recorded for this week yet.</div>
            <div class="small mt-1">
              Use "Mark Mon–Fri Present" or "Mark All Present Today" to quickly fill.
            </div>
          </div>
        </template>
      </div>

    </div>
  </div>

</template>

<script setup>
import { ref, computed, onMounted, watch } from 'vue'
import { useAttendanceStore } from '@/stores/attendance'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { gql } from '@/lib/gqlClient'
import PageHeader from '@/components/ui/PageHeader.vue'

const attendanceStore = useAttendanceStore()

// ── Unsaved changes guard ─────────────────────────────────────────────────────
const { markClean } = useUnsavedGuard(() => isDirty.value)

// ── Staff list ────────────────────────────────────────────────────────────────
const staffList = ref([])

const STAFF_QUERY = `
  query { staff(activeOnly: true) { id firstName lastName role } }
`

async function loadStaff() {
  try {
    const data = await gql(STAFF_QUERY)
    staffList.value = data.staff ?? []
  } catch (e) {
    attendanceStore.error = e.message
  }
}

// ── Today helper ──────────────────────────────────────────────────────────────
const todayStr = computed(() => toISODate(new Date()))

function isFutureDate(d) {
  return d > todayStr.value
}

// ── Week navigation ───────────────────────────────────────────────────────────
const weekStart = ref(getMonday(new Date()))

function getMonday(d) {
  const dt = new Date(d)
  const day = dt.getDay()
  const diff = dt.getDate() - day + (day === 0 ? -6 : 1)
  dt.setDate(diff)
  return toISODate(dt)
}

function toISODate(d) {
  const y = d.getFullYear()
  const m = String(d.getMonth() + 1).padStart(2, '0')
  const day = String(d.getDate()).padStart(2, '0')
  return `${y}-${m}-${day}`
}

const weekDates = computed(() => {
  const dates = []
  const start = new Date(weekStart.value + 'T00:00:00')
  for (let i = 0; i < 7; i++) {
    const d = new Date(start)
    d.setDate(start.getDate() + i)
    dates.push(toISODate(d))
  }
  return dates
})

function prevWeek() {
  const d = new Date(weekStart.value + 'T00:00:00')
  d.setDate(d.getDate() - 7)
  weekStart.value = toISODate(d)
}

function nextWeek() {
  const d = new Date(weekStart.value + 'T00:00:00')
  d.setDate(d.getDate() + 7)
  weekStart.value = toISODate(d)
}

function goToCurrentWeek() {
  weekStart.value = getMonday(new Date())
}

// ── Attendance grid ───────────────────────────────────────────────────────────
const STATUSES = [
  { value: 'PRESENT',      short: 'P',  label: 'Present'      },
  { value: 'HALF_DAY',     short: 'HD', label: 'Half Day'     },
  { value: 'ABSENT',       short: 'A',  label: 'Absent'       },
  { value: 'PAID_LEAVE',   short: 'PL', label: 'Paid Leave'   },
  { value: 'UNPAID_LEAVE', short: 'UL', label: 'Unpaid Leave' },
]

// grid[userId][date] = status
const grid     = ref({})
const snapshot = ref({})

function buildGrid(logs) {
  const g = {}
  for (const s of staffList.value) {
    g[s.id] = {}
  }
  for (const log of logs) {
    if (!g[log.userId]) g[log.userId] = {}
    g[log.userId][log.date] = log.status
  }
  grid.value     = JSON.parse(JSON.stringify(g))
  snapshot.value  = JSON.parse(JSON.stringify(g))
}

function setCell(userId, date, status) {
  if (!grid.value[userId]) grid.value[userId] = {}
  if (status) {
    grid.value[userId][date] = status
  } else {
    delete grid.value[userId][date]
  }
  grid.value = { ...grid.value }
}

const isDirty = computed(() => {
  return JSON.stringify(grid.value) !== JSON.stringify(snapshot.value)
})

const hasAnyEntries = computed(() => {
  for (const userId in grid.value) {
    for (const d of weekDates.value) {
      if (grid.value[userId][d]) return true
    }
  }
  return false
})

function statusClass(status) {
  switch (status) {
    case 'PRESENT':      return 'border-success'
    case 'HALF_DAY':     return 'border-warning'
    case 'ABSENT':       return 'border-danger'
    case 'PAID_LEAVE':   return 'border-info'
    case 'UNPAID_LEAVE': return 'border-secondary'
    default:             return ''
  }
}

// ── Row quick actions ─────────────────────────────────────────────────────────

function markWeekdaysPresent(userId) {
  if (!grid.value[userId]) grid.value[userId] = {}
  for (const d of weekDates.value) {
    if (isFutureDate(d)) continue
    const dayOfWeek = new Date(d + 'T00:00:00').getDay()
    if (dayOfWeek >= 1 && dayOfWeek <= 5) {
      grid.value[userId][d] = 'PRESENT'
    }
  }
  grid.value = { ...grid.value }
}

function clearWeek(userId) {
  if (!grid.value[userId]) grid.value[userId] = {}
  for (const d of weekDates.value) {
    delete grid.value[userId][d]
  }
  grid.value = { ...grid.value }
}

// ── Global quick action ───────────────────────────────────────────────────────

function markAllPresentToday() {
  const today = todayStr.value
  if (!weekDates.value.includes(today)) return
  for (const s of staffList.value) {
    if (!grid.value[s.id]) grid.value[s.id] = {}
    grid.value[s.id][today] = 'PRESENT'
  }
  grid.value = { ...grid.value }
}

// ── Copy yesterday → today ────────────────────────────────────────────────────

function canCopyYesterday(userId) {
  const today = todayStr.value
  if (!weekDates.value.includes(today)) return false
  const idx = weekDates.value.indexOf(today)
  if (idx <= 0) return false
  const yesterday = weekDates.value[idx - 1]
  return !!grid.value[userId]?.[yesterday]
}

function copyYesterday(userId) {
  const today = todayStr.value
  if (!weekDates.value.includes(today)) return
  const idx = weekDates.value.indexOf(today)
  if (idx <= 0) return
  const yesterday = weekDates.value[idx - 1]
  const status = grid.value[userId]?.[yesterday]
  if (!status) return
  if (!grid.value[userId]) grid.value[userId] = {}
  grid.value[userId][today] = status
  grid.value = { ...grid.value }
}

// ── Payable days preview ──────────────────────────────────────────────────────

const STATUS_MULTIPLIER = {
  PRESENT:      1.0,
  HALF_DAY:     0.5,
  PAID_LEAVE:   1.0,
  ABSENT:       0.0,
  UNPAID_LEAVE: 0.0,
}

function payableDays(userId) {
  const row = grid.value[userId]
  if (!row) return '0'
  let total = 0
  for (const d of weekDates.value) {
    const status = row[d]
    if (status && STATUS_MULTIPLIER[status] != null) {
      total += STATUS_MULTIPLIER[status]
    }
  }
  return total % 1 === 0 ? total.toString() : total.toFixed(1)
}

// ── Save ──────────────────────────────────────────────────────────────────────
const saving     = ref(false)
const successMsg = ref('')

async function saveAll() {
  saving.value     = true
  successMsg.value = ''
  try {
    for (const date of weekDates.value) {
      const entries = []
      const deletes = []
      for (const s of staffList.value) {
        const current  = grid.value[s.id]?.[date]
        const original = snapshot.value[s.id]?.[date]
        if (current !== original) {
          if (current) {
            entries.push({ userId: s.id, status: current, notes: null })
          } else if (original) {
            deletes.push(s.id)
          }
        }
      }
      if (entries.length > 0) {
        await attendanceStore.batchSetAttendance(date, entries)
      }
      for (const userId of deletes) {
        await attendanceStore.deleteAttendance(userId, date)
      }
    }
    successMsg.value = 'Attendance saved.'
    markClean()
    await loadWeek()
  } catch (e) {
    attendanceStore.error = e.message
  } finally {
    saving.value = false
  }
}

// ── Load week ─────────────────────────────────────────────────────────────────
async function loadWeek() {
  await attendanceStore.fetchLogs({
    dateFrom: weekDates.value[0],
    dateTo:   weekDates.value[6],
  })
  buildGrid(attendanceStore.logs)
}

watch(weekStart, () => loadWeek())

// ── Formatters ────────────────────────────────────────────────────────────────
function formatDate(d) {
  if (!d) return '—'
  return new Date(d + 'T00:00:00').toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}

function shortDate(d) {
  return new Date(d + 'T00:00:00').toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric',
  })
}

function dayLabel(d) {
  return new Date(d + 'T00:00:00').toLocaleDateString('en-PH', { weekday: 'short' })
}

onMounted(async () => {
  await loadStaff()
  await loadWeek()
})
</script>
