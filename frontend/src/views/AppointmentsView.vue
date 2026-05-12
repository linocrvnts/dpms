<template>
  <PageHeader title="Appointments" pretitle="Clinical">
    <template #actions>
      <button class="btn btn-primary" @click="openCreate">
        <i class="icon ti ti-plus me-1"></i> New Appointment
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

      <div class="card">
        <!-- Filter bar — single row, filters left, search right -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex flex-column flex-sm-row gap-2 align-items-stretch align-items-sm-center">
            <div class="ms-sm-auto order-0 order-sm-1">
              <div class="input-group input-group-flat">
                <span class="input-group-text">
                  <i class="icon ti ti-search"></i>
                </span>
                <input type="text" class="form-control"
                       placeholder="Patient name…"
                       v-model="searchQuery"
                       @input="onSearchInput"
                       aria-label="Search by patient name" />
              </div>
            </div>
            <AppDatePicker class="order-1 order-sm-0" v-model="filters.date"
                           placeholder="Filter by date"
                           aria-label="Filter by date"
                           @update:modelValue="onFilter" />
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.status"
                    aria-label="Filter by status" @change="onFilter">
              <option value="">All statuses</option>
              <option v-for="s in STATUS_OPTIONS" :key="s.value" :value="s.value">{{ s.label }}</option>
            </select>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.dentistId"
                    aria-label="Filter by dentist" @change="onFilter">
              <option value="">All dentists</option>
              <option v-for="d in dentists" :key="d.id" :value="d.id">
                {{ d.firstName }} {{ d.lastName }}
              </option>
            </select>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.branchId"
                    aria-label="Filter by branch" @change="onFilter">
              <option value="">All branches</option>
              <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
            </select>
            <button v-if="hasFilters" type="button"
                    class="btn btn-ghost-secondary btn-sm order-1 order-sm-0"
                    @click="clearFilters">
              <i class="icon ti ti-x me-1"></i>Clear
            </button>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="store.loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading appointments…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Date &amp; time</th>
                <th>Patient</th>
                <th>Treatment</th>
                <th>Dentist</th>
                <th>Branch</th>
                <th>Duration</th>
                <th>Status</th>
                <th class="w-1"></th>
              </tr>
            </thead>
            <tbody>
              <template v-for="group in groupedAppointments" :key="group.date">
                <!-- Section header row -->
                <tr class="bg-surface-tertiary">
                  <td colspan="8" class="py-2 px-3">
                    <span class="subheader"
                          :class="group.isToday ? 'text-primary' : ''">
                      <i v-if="group.isToday" class="icon ti ti-calendar-event me-1"></i>
                      {{ group.label }}
                    </span>
                  </td>
                </tr>
                <!-- Appointment rows -->
                <tr v-for="appt in group.items" :key="appt.id"
                    class="cursor-pointer"
                    tabindex="0"
                    role="button"
                    :aria-label="`Edit appointment for ${appt.patientName || appt.unverifiedName || 'patient'}`"
                    @click="openEdit(appt)"
                    @keydown.enter.prevent="openEdit(appt)"
                    @keydown.space.prevent="openEdit(appt)"
                >
                  <td>
                    <div class="fw-medium">{{ formatTime(appt.startTime) }}</div>
                  </td>
                  <td>
                    <template v-if="appt.patientResolutionStatus === 'UNRESOLVED'">
                      {{ appt.unverifiedName ?? '—' }}
                      <span class="badge bg-orange-lt ms-1">Unverified</span>
                    </template>
                    <template v-else-if="appt.patientResolutionStatus === 'LINKED'">
                      {{ appt.patientName ?? '—' }}
                      <span class="badge bg-green-lt ms-1">Linked</span>
                    </template>
                    <template v-else-if="appt.patientResolutionStatus === 'NEW_PATIENT'">
                      {{ appt.patientName ?? '—' }}
                      <span class="badge bg-green-lt ms-1">New</span>
                    </template>
                    <template v-else>
                      {{ appt.patientName ?? '—' }}
                    </template>
                  </td>
                  <td>{{ appt.treatmentName ?? '—' }}</td>
                  <td>{{ appt.dentistName ?? '—' }}</td>
                  <td>{{ appt.branchName ?? '—' }}</td>
                  <td>{{ appt.durationMinutes }} min</td>
                  <td><AppointmentStatusBadge :status="appt.status" /></td>
                  <td @click.stop>
                    <TableDropdown>
                    <a href="#" class="dropdown-item" @click.prevent="openEdit(appt)">
                      <i class="ti ti-edit dropdown-item-icon"></i>Edit
                    </a>
                    <template v-if="appt.patientResolutionStatus === 'UNRESOLVED'">
                      <a href="#" class="dropdown-item"
                         @click.prevent="openResolve(appt)">
                        <i class="ti ti-user-check dropdown-item-icon"></i>Resolve Patient
                      </a>
                    </template>
                    <template v-if="appt.status === 'PENDING'">
                      <a href="#" class="dropdown-item"
                         @click.prevent="updateStatus(appt.id, 'CONFIRMED')">
                        <i class="ti ti-circle-check dropdown-item-icon"></i>Confirm
                      </a>
                    </template>
                    <template v-if="appt.status === 'CONFIRMED'">
                      <a v-if="appt.patientResolutionStatus === 'UNRESOLVED'"
                         href="#" class="dropdown-item disabled"
                         title="Resolve patient first"
                         @click.prevent>
                        <i class="ti ti-clipboard-plus dropdown-item-icon"></i>Complete &amp; Record
                      </a>
                      <a v-else href="#" class="dropdown-item"
                         @click.prevent="completeAndRecord(appt)">
                        <i class="ti ti-clipboard-plus dropdown-item-icon"></i>Complete &amp; Record
                      </a>
                    </template>
                    <template v-if="appt.status === 'CONFIRMED'">
                      <a href="#" class="dropdown-item"
                         @click.prevent="updateStatus(appt.id, 'NO_SHOW')">
                        <i class="ti ti-user-off dropdown-item-icon"></i>No Show
                      </a>
                    </template>
                    <template v-if="!['COMPLETED','CANCELLED'].includes(appt.status)">
                      <div class="dropdown-divider"></div>
                      <a href="#" class="dropdown-item text-danger"
                         @click.prevent="confirmCancel(appt)">
                        <i class="ti ti-x dropdown-item-icon"></i>Cancel
                      </a>
                    </template>
                  </TableDropdown>
                </td>
              </tr>
              </template>
              <tr v-if="!store.loading && store.appointments.length === 0">
                <td colspan="8" class="text-center text-secondary py-4">No appointments found.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ store.appointments.length }}</strong> of
                <strong>{{ store.total }}</strong> appointments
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
    </div>
  </div>

  <!-- ── Create / Edit modal ─────────────────────────────────────────────── -->
  <AppModal
    :id="editingId ? 'modal-edit-appointment' : 'modal-new-appointment'"
    :title="editingId ? 'Edit Appointment' : 'New Appointment'"
    v-model="showModal"
    size="lg"
  >
    <div v-if="modalError" class="alert alert-danger mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ modalError }}</div>
    </div>

    <!-- Completed notice -->
    <div v-if="isCompleted" class="alert alert-success mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-circle-check"></i></div>
      <div>This appointment has been completed. Details are read-only.</div>
    </div>

    <fieldset :disabled="isCompleted">
    <div class="row g-3">

      <!-- ── 1. Patient ──────────────────────────────────────────────── -->
      <div class="col-12">
        <label class="form-label required" for="appt-patient">Patient</label>
        <RemoteSearchSelect
          v-model="form.patientId"
          v-model:free-text="form.unverifiedName"
          v-model:free-text-phone="form.unverifiedPhone"
          :search-fn="patientSearchFn"
          :fetch-fn="patientFetchFn"
          :label-fn="p => `${p.firstName} ${p.lastName}`"
          value-field="id"
          placeholder="Search patients…"
          input-id="appt-patient"
          :disabled="isCompleted"
          :allow-free-text="true"
          :error="ve.patientId"
        />
      </div>

      <!-- ── 2. Treatment + Duration ─────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label" for="appt-treatment">Treatment</label>
        <LocalSearchSelect
          v-model="form.treatmentId"
          :options="treatments"
          label-field="name"
          value-field="id"
          group-field="category"
          :group-order="TREATMENT_CATEGORY_ORDER"
          :recent-ids="recentTreatmentIds"
          placeholder="Select treatment…"
          search-placeholder="Search treatments…"
          input-id="appt-treatment"
          :disabled="isCompleted"
          @select="t => trackTreatment(t.id)"
        />
      </div>

      <div class="col-md-6">
        <label class="form-label required">Duration</label>
        <div v-if="!durationOverride" class="d-flex align-items-center gap-2" style="min-height:2.375rem;">
          <span class="badge bg-blue-lt fs-6">{{ form.durationMinutes }} min</span>
          <a href="#" class="small" @click.prevent="durationOverride = true">Override</a>
        </div>
        <div v-else>
          <div class="input-group">
            <input type="number" class="form-control" id="appt-duration"
                   v-model.number="form.durationMinutes" min="15" step="15"
                   :class="{ 'is-invalid': ve.durationMinutes }" />
            <span class="input-group-text">min</span>
            <button type="button" class="btn btn-outline-secondary" @click="resetDuration">
              <i class="ti ti-arrow-back-up me-1"></i>Reset
            </button>
          </div>
          <div v-if="ve.durationMinutes" class="invalid-feedback d-block">{{ ve.durationMinutes }}</div>
          <div v-if="durationDiffers" class="form-hint text-warning">
            Duration differs from treatment default ({{ treatmentDefaultDuration }} min).
          </div>
        </div>
      </div>

      <!-- ── 3. Date & Time ──────────────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label required" for="appt-date">Date</label>
        <AppDatePicker v-model="form.date" id="appt-date" placeholder="Select date" />
        <div v-if="ve.date" class="text-danger small mt-1">{{ ve.date }}</div>
      </div>

      <div class="col-md-6">
        <label class="form-label required" for="appt-branch">Branch</label>
        <select class="form-select" id="appt-branch" v-model="form.branchId"
                :class="{ 'is-invalid': ve.branchId }">
          <option value="">Select branch…</option>
          <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
        </select>
        <div v-if="ve.branchId" class="invalid-feedback">{{ ve.branchId }}</div>
      </div>

      <div class="col-12">
        <label class="form-label required">Time Slot</label>

        <!-- Collapsed: summary card -->
        <SlotSummaryCard
          v-if="selectedSlot && !slotPickerExpanded"
          :slot="selectedSlot"
          :date="form.date"
          :duration="form.durationMinutes"
          @expand="slotPickerExpanded = true"
        />

        <!-- Expanded: slot picker -->
        <div v-else class="border rounded p-2">
          <SlotPicker
            v-model="selectedSlot"
            :slots="availableSlots"
            :loading="slotsLoading"
            :ready="!!(form.branchId && form.date)"
          />
        </div>

        <div v-if="ve.startTime" class="text-danger small mt-1">{{ ve.startTime }}</div>
      </div>

      <!-- ── 4. Assignment ───────────────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label" for="appt-dentist">Dentist</label>
        <select class="form-select" id="appt-dentist" v-model="form.dentistId">
          <option value="">Unassigned</option>
          <option v-for="d in dentists" :key="d.id" :value="d.id">
            {{ d.firstName }} {{ d.lastName }}
          </option>
        </select>
      </div>

      <!-- ── 5. Notes ────────────────────────────────────────────────── -->
      <div class="col-12">
        <label class="form-label" for="appt-notes">Notes</label>
        <textarea class="form-control" id="appt-notes" rows="2"
                  v-model="form.notes"
                  placeholder="Special instructions or clinical notes…"></textarea>
      </div>

    </div>
    </fieldset>

    <!-- Treatment record (completed appointments only) — outside fieldset so buttons work -->
    <div v-if="isCompleted" class="mt-3">
      <div class="alert alert-secondary d-flex align-items-center justify-content-between mb-0"
           role="alert">
        <div>
          <div class="fw-medium">Treatment Record</div>
          <div class="small mt-1">
            {{ apptTrRecord ? 'A treatment record exists for this appointment.' : 'No treatment record recorded yet.' }}
          </div>
        </div>
        <button v-if="apptTrRecord" type="button"
                class="btn btn-ghost-secondary btn-sm ms-3"
                @click="openApptTrEdit">
          <i class="icon ti ti-edit me-1"></i>Edit Record
        </button>
        <button v-else type="button"
                class="btn btn-ghost-secondary btn-sm ms-3"
                @click="openApptTrCreate">
          <i class="icon ti ti-plus me-1"></i>Create Record
        </button>
      </div>
    </div>

    <template #footer-actions>
      <button v-if="!isCompleted" type="button" class="btn btn-primary"
              :disabled="modalSaving" @click="submitForm">
        <span v-if="modalSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-device-floppy me-1"></i>
        {{ editingId ? 'Save Changes' : 'Book Appointment' }}
      </button>
    </template>
  </AppModal>

  <!-- ── Treatment Record Modal (Complete & Record flow) ────────────────── -->
  <TreatmentRecordModal
    v-model="showTrModal"
    :editing-id="trEditingId"
    :prefill="trPrefill"
    :patients="patients"
    :dentists="dentists"
    :treatments="treatments"
    :patient-plans="apptPatientPlans"
    @saved="onTrSaved"
  />

  <!-- ── Resolve Unverified Modal ─────────────────────────────────────── -->
  <ResolveUnverifiedModal
    :appointment="resolveAppt"
    :show="showResolveModal"
    @close="showResolveModal = false"
    @resolved="onUnverifiedResolved"
  />
</template>

<script setup>
import { ref, reactive, computed, onMounted, watch } from 'vue'
import { useAppointmentsStore } from '@/stores/appointments'
import PageHeader from '@/components/ui/PageHeader.vue'
import AppModal from '@/components/ui/AppModal.vue'
import TreatmentRecordModal from '@/components/patients/TreatmentRecordModal.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import AppDatePicker from '@/components/ui/AppDatePicker.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import RemoteSearchSelect from '@/components/ui/RemoteSearchSelect.vue'
import LocalSearchSelect from '@/components/ui/LocalSearchSelect.vue'
import { useRecentSelections } from '@/composables/useRecentSelections'
import ResolveUnverifiedModal from '@/components/appointments/ResolveUnverifiedModal.vue'
import SlotPicker from '@/components/appointments/SlotPicker.vue'
import SlotSummaryCard from '@/components/appointments/SlotSummaryCard.vue'
import { gql } from '@/lib/gqlClient'

// ── Status badge component (inline) ──────────────────────────────────────────
import { defineComponent, h } from 'vue'
const AppointmentStatusBadge = defineComponent({
  props: { status: String },
  setup(props) {
    const MAP = {
      PENDING:     { label: 'Pending',     color: 'warning' },
      CONFIRMED:   { label: 'Confirmed',   color: 'blue'    },
      COMPLETED:   { label: 'Completed',   color: 'success' },
      CANCELLED:   { label: 'Cancelled',   color: 'danger'  },
      NO_SHOW:     { label: 'No show',     color: 'secondary'},
    }
    return () => {
      const s = MAP[props.status] ?? { label: props.status, color: 'secondary' }
      return h('span', { class: `badge bg-${s.color}-lt` }, s.label)
    }
  },
})

// ── GraphQL for reference data ────────────────────────────────────────────────
const REF_QUERY = `
  query AppointmentRefs {
    branches(activeOnly: true) { id name }
    staff(activeOnly: true) { id firstName lastName role }
    treatments(activeOnly: true) { id name category durationMinutes isMultiSession basePriceCents }
    patients(filter: { pageSize: 500 }) { items { id firstName lastName } }
  }
`

// ── Store & state ─────────────────────────────────────────────────────────────
const store = useAppointmentsStore()

const branches   = ref([])
const dentists   = ref([])
const treatments = ref([])
const patients   = ref([]) // kept for TreatmentRecordModal

// ── Recent treatments ───────────────────────────────────────────────────────
const { recentIds: recentTreatmentIds, trackSelection: trackTreatment } =
  useRecentSelections('cervantiq:recent-treatments', { max: 5 })

const TREATMENT_CATEGORY_ORDER = [
  'General Dentistry',
  'Preventive',
  'Restorative',
  'Endodontics',
  'Oral Surgery',
  'Periodontal',
  'Prosthodontics',
  'Orthodontics',
  'Diagnostics',
  'Specialized',
]

// ── Patient search/fetch for RemoteSearchSelect ─────────────────────────────
const PATIENT_SEARCH_QUERY = `
  query PatientSearch($filter: PatientFilter) {
    patients(filter: $filter) {
      total page pageSize
      items { id firstName lastName phone }
    }
  }
`

const PATIENT_FETCH_QUERY = `
  query PatientFetch($id: UUID!) {
    patient(id: $id) { id firstName lastName phone }
  }
`

async function patientSearchFn(query, page, pageSize) {
  const data = await gql(PATIENT_SEARCH_QUERY, {
    filter: { search: query, page, pageSize },
  })
  return data.patients
}

async function patientFetchFn(id) {
  const data = await gql(PATIENT_FETCH_QUERY, { id })
  return data.patient ?? null
}

const STATUS_OPTIONS = [
  { value: 'PENDING',   label: 'Pending'   },
  { value: 'CONFIRMED', label: 'Confirmed' },
  { value: 'COMPLETED', label: 'Completed' },
  { value: 'CANCELLED', label: 'Cancelled' },
  { value: 'NO_SHOW',   label: 'No show'   },
]

// ── Filters ───────────────────────────────────────────────────────────────────
const filters = reactive({
  date:      '',
  status:    '',
  dentistId: '',
  branchId:  '',
})
const searchQuery = ref('')
let searchTimer   = null

const hasFilters = computed(() =>
  filters.date || filters.status || filters.dentistId || filters.branchId || searchQuery.value
)

function buildFilter() {
  return {
    date:      filters.date      || undefined,
    status:    filters.status    || undefined,
    dentistId: filters.dentistId || undefined,
    branchId:  filters.branchId  || undefined,
    page:      store.page,
    pageSize:  store.pageSize,
  }
}

function onFilter() {
  store.page = 1
  store.fetchAppointments(buildFilter())
}

function onSearchInput() {
  // Patient search is client-side for now (no search param in backend filter)
  clearTimeout(searchTimer)
  searchTimer = setTimeout(onFilter, 300)
}

function clearFilters() {
  filters.date      = ''
  filters.status    = ''
  filters.dentistId = ''
  filters.branchId  = ''
  searchQuery.value = ''
  store.page = 1
  store.fetchAppointments()
}

// ── Grouped appointments ──────────────────────────────────────────────────────
const TODAY = new Date().toISOString().split('T')[0]

const groupedAppointments = computed(() => {
  const groups = new Map()
  for (const appt of store.appointments) {
    if (!groups.has(appt.date)) groups.set(appt.date, [])
    groups.get(appt.date).push(appt)
  }
  const today = TODAY
  return Array.from(groups.entries())
    .sort(([a], [b]) => {
      // Today first, then future (asc), then past (desc)
      if (a === today) return -1
      if (b === today) return 1
      const aFuture = a > today
      const bFuture = b > today
      if (aFuture && bFuture) return a < b ? -1 : 1  // future: asc
      if (!aFuture && !bFuture) return a > b ? -1 : 1 // past: desc
      return aFuture ? -1 : 1  // future before past
    })
    .map(([date, items]) => {
      const isToday = date === today
      const d = new Date(date + 'T00:00:00')
      const label = isToday
        ? 'Today'
        : d.toLocaleDateString('en-PH', { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })
      return { date, label, isToday, items }
    })
})
const totalPages = computed(() => Math.max(1, Math.ceil(store.total / store.pageSize)))
const pageNumbers = computed(() => {
  const pages = []
  for (let i = Math.max(1, store.page - 2); i <= Math.min(totalPages.value, store.page + 2); i++) {
    pages.push(i)
  }
  return pages
})

// Completed appointments are read-only — status changes via explicit actions only
const isCompleted = computed(() => form.status === 'COMPLETED')

function goToPage(p) {
  store.page = p
  store.fetchAppointments(buildFilter())
}

// ── Modal state ───────────────────────────────────────────────────────────────
const showModal   = ref(false)
const editingId   = ref(null)
const modalSaving = ref(false)
const modalError  = ref('')
const conflicts   = ref([])

const CONFLICT_QUERY = `
  query AppointmentConflicts(
    $branchId: UUID!, $date: NaiveDate!,
    $startTime: NaiveTime!, $durationMinutes: Int!, $excludeId: UUID
  ) {
    appointmentConflicts(
      branchId: $branchId, date: $date,
      startTime: $startTime, durationMinutes: $durationMinutes, excludeId: $excludeId
    ) { id startTime durationMinutes patientName dentistName }
  }
`

let conflictTimer = null
async function checkConflicts() {
  if (!form.branchId || !form.date || !form.startTime) {
    conflicts.value = []
    return
  }
  clearTimeout(conflictTimer)
  conflictTimer = setTimeout(async () => {
    try {
      const data = await gql(CONFLICT_QUERY, {
        branchId:        form.branchId,
        date:            form.date,
        startTime:       form.startTime.includes(':') ? form.startTime + ':00' : form.startTime,
        durationMinutes: form.durationMinutes,
        excludeId:       editingId.value || null,
      })
      conflicts.value = data.appointmentConflicts ?? []
    } catch {
      conflicts.value = []
    }
  }, 400)
}

const EMPTY_FORM = () => ({
  branchId:        '',
  patientId:       '',
  dentistId:       '',
  treatmentId:     '',
  date:            '',
  startTime:       '',
  durationMinutes: 30,
  status:          'PENDING',
  notes:           '',
  unverifiedName:  '',
  unverifiedPhone: '',
})

const form = reactive(EMPTY_FORM())
const ve   = reactive({
  branchId: '', patientId: '', date: '', startTime: '', durationMinutes: '',
})

// ── Slot picker state ─────────────────────────────────────────────────────────
const availableSlots  = ref([])
const slotsLoading    = ref(false)
const selectedSlot    = ref(null)
const slotPickerExpanded = ref(true)
const durationOverride = ref(false)

const treatmentDefaultDuration = computed(() => {
  if (!form.treatmentId) return 30
  const t = treatments.value.find(t => t.id === form.treatmentId)
  return t?.durationMinutes ?? 30
})

const durationDiffers = computed(() => {
  return durationOverride.value && form.durationMinutes !== treatmentDefaultDuration.value
})

function resetDuration() {
  form.durationMinutes = treatmentDefaultDuration.value
  durationOverride.value = false
}

let slotTimer = null
async function loadSlots() {
  if (!form.branchId || !form.date || !form.durationMinutes || form.durationMinutes <= 0) {
    availableSlots.value = []
    return
  }
  clearTimeout(slotTimer)
  slotTimer = setTimeout(async () => {
    slotsLoading.value = true
    try {
      const input = {
        branchId: form.branchId,
        date: form.date,
        durationMinutes: form.durationMinutes,
        excludeId: editingId.value || null,
      }
      availableSlots.value = await store.fetchAvailableSlots(input)
      // Invalidate selected slot if it's no longer in the list
      if (selectedSlot.value) {
        const still = availableSlots.value.some(
          s => s.startTime === selectedSlot.value.startTime && s.endTime === selectedSlot.value.endTime
        )
        if (!still) selectedSlot.value = null
      }
    } catch {
      availableSlots.value = []
    } finally {
      slotsLoading.value = false
    }
  }, 300)
}

// Sync selectedSlot → form.startTime + collapse picker
watch(selectedSlot, (slot) => {
  if (slot) {
    form.startTime = slot.startTime
    slotPickerExpanded.value = false
  }
})

// Re-expand picker when scheduling dependencies change (new slots will load)
watch(
  () => [form.date, form.branchId, form.durationMinutes],
  () => { slotPickerExpanded.value = true }
)

// Auto-populate duration when treatment changes
watch(() => form.treatmentId, (newId) => {
  if (!durationOverride.value) {
    const t = treatments.value.find(t => t.id === newId)
    form.durationMinutes = t?.durationMinutes ?? 30
  }
  loadSlots()
})

// Re-fetch slots when date, branch, or duration changes
watch(() => form.date, () => loadSlots())
watch(() => form.branchId, () => loadSlots())
watch(() => form.durationMinutes, () => loadSlots())

function openCreate() {
  editingId.value = null
  Object.assign(form, EMPTY_FORM())
  Object.keys(ve).forEach(k => ve[k] = '')
  modalError.value = ''
  conflicts.value  = []
  availableSlots.value = []
  selectedSlot.value   = null
  slotPickerExpanded.value = true
  durationOverride.value = false
  showModal.value  = true
}

function openEdit(appt) {
  editingId.value = appt.id
  const isUnresolved = appt.patientResolutionStatus != null && !appt.patientId
  Object.assign(form, {
    branchId:        appt.branchId        ?? '',
    patientId:       isUnresolved ? '' : (appt.patientId ?? ''),
    dentistId:       appt.dentistId       ?? '',
    treatmentId:     appt.treatmentId     ?? '',
    date:            appt.date            ?? '',
    startTime:       appt.startTime?.slice(0, 5) ?? '',
    durationMinutes: appt.durationMinutes ?? 30,
    status:          appt.status          ?? 'PENDING',
    notes:           appt.notes           ?? '',
    unverifiedName:  isUnresolved ? (appt.unverifiedName ?? '') : '',
    unverifiedPhone: isUnresolved ? (appt.unverifiedPhone ?? '') : '',
  })
  Object.keys(ve).forEach(k => ve[k] = '')
  modalError.value = ''
  conflicts.value  = []
  // Pre-select the current time slot
  const st = appt.startTime?.slice(0, 5) ?? ''
  if (st && appt.durationMinutes) {
    const [h, m] = st.split(':').map(Number)
    const totalMin = h * 60 + m + appt.durationMinutes
    const endH = String(Math.floor(totalMin / 60)).padStart(2, '0')
    const endM = String(totalMin % 60).padStart(2, '0')
    selectedSlot.value = { startTime: st, endTime: `${endH}:${endM}` }
    slotPickerExpanded.value = false
  } else {
    selectedSlot.value = null
    slotPickerExpanded.value = true
  }
  durationOverride.value = false
  availableSlots.value = []
  // Load existing treatment record if appointment is completed
  apptTrRecord.value = null
  if (appt.status === 'COMPLETED') loadApptTrRecord(appt.id)
  showModal.value  = true
  // Fetch slots after modal opens (watchers will fire but we want an explicit load too)
  loadSlots()
}

// Watch conflict-relevant fields
watch(
  () => [form.branchId, form.date, form.startTime, form.durationMinutes],
  () => checkConflicts()
)

function validateForm() {
  let ok = true
  ve.branchId        = form.branchId        ? '' : 'Branch is required.'
  ve.date            = form.date            ? '' : 'Date is required.'
  ve.startTime       = form.startTime       ? '' : 'Select a time slot.'
  ve.durationMinutes = form.durationMinutes > 0 ? '' : 'Duration must be greater than 0.'
  // Require either a selected patient or a free-text name
  if (form.patientId) {
    ve.patientId = ''
  } else if (form.unverifiedName && form.unverifiedName.trim()) {
    ve.patientId = ''
  } else {
    ve.patientId = 'Patient is required.'
  }
  if (ve.branchId || ve.patientId || ve.date || ve.startTime || ve.durationMinutes) ok = false
  return ok
}

async function submitForm() {
  if (!validateForm()) return
  modalSaving.value = true
  modalError.value  = ''
  try {
    const input = {
      branchId:        form.branchId,
      dentistId:       form.dentistId   || null,
      treatmentId:     form.treatmentId || null,
      date:            form.date,
      startTime:       form.startTime + ':00',
      durationMinutes: form.durationMinutes,
      notes:           form.notes.trim() || null,
    }
    if (editingId.value) {
      // Update: include patientId for registered appointments; unverified patient fields
      // are immutable and not part of UpdateAppointmentInput
      if (form.patientId) input.patientId = form.patientId
      await store.updateAppointment(editingId.value, { ...input, status: form.status })
    } else {
      // Create: derive patient identification from component state
      if (form.patientId) {
        input.patientId       = form.patientId
        input.unverifiedName  = null
        input.unverifiedPhone = null
      } else {
        input.patientId       = null
        input.unverifiedName  = form.unverifiedName.trim()
        input.unverifiedPhone = form.unverifiedPhone?.trim() || null
      }
      await store.createAppointment(input)
    }
    showModal.value = false
  } catch (e) {
    modalError.value = e.message
  } finally {
    modalSaving.value = false
  }
}

// ── Status actions ────────────────────────────────────────────────────────────
async function updateStatus(id, status) {
  try {
    await store.updateAppointment(id, { status })
  } catch (e) {
    store.error = e.message
  }
}

async function confirmCancel(appt) {
  if (!confirm(`Cancel appointment for ${appt.patientName ?? 'this patient'}?`)) return
  try {
    await store.cancelAppointment(appt.id)
  } catch (e) {
    store.error = e.message
  }
}

// ── Resolve unverified modal ──────────────────────────────────────────────────
const resolveAppt       = ref(null)
const showResolveModal  = ref(false)

function openResolve(appt) {
  resolveAppt.value      = appt
  showResolveModal.value = true
}

function onUnverifiedResolved() {
  showResolveModal.value = false
  resolveAppt.value      = null
  store.fetchAppointments(buildFilter())
}

// ── Treatment record (Complete & Record) ──────────────────────────────────────
const showTrModal  = ref(false)
const trEditingId  = ref(null)
const trPrefill    = ref(null)
const apptTrRecord = ref(null) // existing TR for the appointment being edited
const apptPatientPlans = ref([])

const APPT_PLANS_QUERY = `
  query ApptPatientPlans($filter: TreatmentPlanFilter) {
    treatmentPlans(filter: $filter) {
      items {
        id patientId treatmentId toothNumbers
        estimatedSessions completedSessions status
        paymentMode sessionPriceCents treatmentName
      }
    }
  }
`

async function loadApptPatientPlans(patientId) {
  if (!patientId) { apptPatientPlans.value = []; return }
  try {
    const data = await gql(APPT_PLANS_QUERY, { filter: { patientId, status: 'in_progress', pageSize: 100 } })
    apptPatientPlans.value = data.treatmentPlans?.items ?? []
  } catch { apptPatientPlans.value = [] }
}

const APPT_TR_QUERY = `
  query ApptTreatmentRecord($filter: TreatmentRecordFilter) {
    treatmentRecords(filter: $filter) {
      items {
        id invoiceId date totalChargedCents
        procedureNotes nextAppointmentDate patientName patientId
        lines { id toothNumbers treatmentId procedureName amountChargedCents sortOrder }
        dentists { userId dentistName role }
      }
    }
  }
`

async function loadApptTrRecord(appointmentId) {
  apptTrRecord.value = null
  try {
    const data = await gql(APPT_TR_QUERY, {
      filter: { appointmentId, pageSize: 1 },
    })
    apptTrRecord.value = data.treatmentRecords.items?.[0] ?? null
  } catch {}
}

async function openApptTrEdit() {
  const r = apptTrRecord.value

  // Check if invoice has any payments
  let paidCents = 0
  if (r.invoiceId) {
    try {
      const data = await gql(`
        query InvoicePaid($id: UUID!) {
          invoice(id: $id) { paidCents }
        }
      `, { id: r.invoiceId })
      paidCents = data.invoice?.paidCents ?? 0
    } catch {}
  }

  trEditingId.value = r.id
  trPrefill.value   = {
    _editing:            true,
    invoiceId:           r.invoiceId ?? null,
    paidCents,
    patientId:           r.patientId,
    patientName:         r.patientName ?? null,
    appointmentId:       r.appointmentId,
    date:                r.date,
    procedureNotes:      r.procedureNotes,
    nextAppointmentDate: r.nextAppointmentDate,
    dentists: r.dentists?.map(d => ({ userId: d.userId ?? null, dentistName: d.dentistName, role: d.role ?? 'primary' })) ?? [],
    lines:    r.lines ?? [],
  }
  showModal.value   = false
  loadApptPatientPlans(r.patientId)
  showTrModal.value = true
}

function openApptTrCreate() {
  // Create a new treatment record for this appointment
  const appt = store.appointments.find(a => a.id === editingId.value)
  if (!appt) return
  showModal.value   = false
  trEditingId.value = null
  trPrefill.value   = {
    patientId:     appt.patientId,
    appointmentId: appt.id,
    date:          appt.date,
    treatmentId:   appt.treatmentId ?? null,
    dentistId:     appt.dentistId   ?? null,
    dentistName:   appt.dentistName ?? '',
  }
  loadApptPatientPlans(appt.patientId)
  showTrModal.value = true
}

async function completeAndRecord(appt) {
  // Open treatment record modal — appointment status unchanged until record is saved
  trEditingId.value = null
  trPrefill.value   = {
    patientId:     appt.patientId,
    appointmentId: appt.id,
    date:          appt.date,
    treatmentId:   appt.treatmentId ?? null,
    dentistId:     appt.dentistId   ?? null,
    dentistName:   appt.dentistName ?? '',
  }
  loadApptPatientPlans(appt.patientId)
  showTrModal.value = true
}

async function onTrSaved(record) {
  // Mark appointment completed only after record is successfully saved
  if (record?.appointmentId) {
    try {
      await store.updateAppointment(record.appointmentId, { status: 'COMPLETED' })
    } catch (e) {
      store.error = e.message
    }
    // Refresh the TR record shown in the appointment modal
    apptTrRecord.value = record
  }
  // Refresh appointments list
  store.fetchAppointments(buildFilter())
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatDate(date) {
  if (!date) return '—'
  return new Date(date + 'T00:00:00').toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}

function formatTime(time) {
  if (!time) return '—'
  const parts = time.split(':')
  const h = parseInt(parts[0])
  const m = (parts[1] ?? '00').padStart(2, '0')
  const ampm = h >= 12 ? 'PM' : 'AM'
  const h12  = h % 12 || 12
  return `${h12}:${m} ${ampm}`
}

// ── Load ──────────────────────────────────────────────────────────────────────
onMounted(async () => {
  store.fetchAppointments()
  try {
    const data = await gql(REF_QUERY)
    branches.value   = data.branches   ?? []
    dentists.value   = (data.staff ?? []).filter(s => s.role === 'dentist' || s.role === 'owner')
    treatments.value = data.treatments ?? []
    patients.value   = data.patients?.items ?? []
  } catch (e) {
    store.error = e.message
  }
})
</script>
