<template>
  <AppModal
    :id="editingId ? 'modal-edit-tr' : 'modal-new-tr'"
    :title="editingId ? 'Edit Treatment Record' : (prefill?.appointmentId ? 'Record Treatment' : 'New Treatment Record')"
    v-model="isOpen"
    size="lg"
  >
    <div v-if="error" class="alert alert-danger mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ error }}</div>
    </div>

    <!-- Invoiced/paid notice -->
    <div v-if="isInvoiced || hasPaid" class="alert alert-warning mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-lock"></i></div>
      <div>
        <div class="fw-medium">{{ hasPaid ? 'Payment recorded' : 'Invoice generated' }}</div>
        <div class="small">
          <template v-if="hasPaid">
            This record has been paid. All fields are locked.
            <template v-if="isAdmin"> Administrators can still make corrections.</template>
            <template v-else> Contact an administrator to make changes.</template>
          </template>
          <template v-else>
            Procedures and amounts are locked. Staff assignment and visit notes can still be edited.
          </template>
        </div>
      </div>
    </div>

    <div class="row g-3">
      <!-- Patient (read-only if from appointment, locked patient, or editing) -->
      <div v-if="prefill?.appointmentId || editingId" class="col-md-6">
        <label class="form-label">Patient</label>
        <input type="text" class="form-control" disabled :value="patientDisplayName" />
      </div>
      <div v-else-if="!lockedPatientId" class="col-md-6">
        <label class="form-label required" for="tr-patient">Patient</label>
        <select class="form-select" id="tr-patient" v-model="form.patientId"
                :class="{ 'is-invalid': ve.patientId }">
          <option value="">Select patient…</option>
          <option v-for="p in patients" :key="p.id" :value="p.id">
            {{ p.firstName }} {{ p.lastName }}
          </option>
        </select>
        <div v-if="ve.patientId" class="invalid-feedback">{{ ve.patientId }}</div>
      </div>

      <!-- Date (read-only if from appointment or editing) -->
      <div class="col-md-6">
        <label class="form-label required" for="tr-date">Date</label>
        <AppDatePicker v-if="!prefill?.appointmentId && !editingId"
                       v-model="form.date" id="tr-date" placeholder="Select date" />
        <input v-else type="text" class="form-control" disabled :value="form.date" />
        <div v-if="ve.date" class="text-danger small mt-1">{{ ve.date }}</div>
      </div>

      <!-- Staff (dentist / assistant) -->
      <div class="col-12">
        <label class="form-label">Staff</label>
        <fieldset :disabled="fullyLocked">
        <div v-for="(s, i) in form.staff" :key="i" class="d-flex gap-2 mb-2">
          <select class="form-select" v-model="s.userId" @change="onStaffSelect(i)">
            <option value="">Select staff…</option>
            <option v-for="member in dentists" :key="member.id" :value="member.id">
              {{ member.firstName }} {{ member.lastName }}
            </option>
          </select>
          <select class="form-select w-auto" v-model="s.role">
            <option value="primary">Primary</option>
            <option value="assisting">Assisting</option>
          </select>
          <button type="button" class="btn btn-ghost-danger btn-icon"
                  @click="form.staff.splice(i, 1)"
                  :disabled="form.staff.length === 1">
            <i class="icon ti ti-x"></i>
          </button>
        </div>
        <button type="button" class="btn btn-ghost-secondary btn-sm"
                @click="form.staff.push({ userId: '', staffName: '', role: 'assisting' })">
          <i class="icon ti ti-plus me-1"></i>Add Dentist / Assist
        </button>
        </fieldset>
      </div>

      <!-- Procedure lines -->
      <div class="col-12">
        <div class="d-flex align-items-center justify-content-between mb-2">
          <label class="form-label mb-0">Procedures</label>
          <span class="text-secondary small">Total: <strong>{{ formatMoney(totalChargedDisplay) }}</strong></span>
        </div>

        <fieldset :disabled="isInvoiced">
          <!-- Column headers -->
          <div class="row g-2 mb-1 d-none d-md-flex">
            <div class="col-md-3"><span class="text-secondary small">Tooth No./s</span></div>
            <div class="col-md-5"><span class="text-secondary small">Procedure</span></div>
            <div class="col-md-3"><span class="text-secondary small">Amount charged (₱)</span></div>
            <div class="col-md-1"></div>
          </div>

          <div v-for="(line, i) in form.lines" :key="i" class="mb-3">
            <div class="row g-2 align-items-center">
              <div class="col-md-3">
                <input type="text" class="form-control"
                       v-model="line.toothNumbersRaw"
                       placeholder="e.g. 11, 12" />
              </div>
              <div class="col-md-5">
                <LocalSearchSelect
                  v-model="line.treatmentId"
                  :options="treatments"
                  label-field="name"
                  value-field="id"
                  group-field="category"
                  :group-order="TREATMENT_CATEGORY_ORDER"
                  :recent-ids="recentProcedureIds"
                  placeholder="Select procedure…"
                  search-placeholder="Search procedures…"
                  :disabled="isInvoiced"
                  @select="(t) => { onLinetreatmentChange(i); trackProcedure(t.id) }"
                />
              </div>
              <div class="col-md-3">
                <input type="number" class="form-control text-end"
                       v-model.number="line.amountChargedDisplay"
                       min="0" step="0.01" placeholder="0.00"
                       :readonly="amountLocked"
                       :class="{ 'bg-light': amountLocked }" />
              </div>
              <div class="col-md-1">
                <button type="button" class="btn btn-ghost-danger btn-icon"
                        @click="form.lines.splice(i, 1)"
                        :disabled="form.lines.length === 1">
                  <i class="icon ti ti-x"></i>
                </button>
              </div>
            </div>
            <!-- Plan link row (shown when treatment is multi-session and plans exist) -->
            <div v-if="getPlansForLine(line).length > 0" class="row g-2 mt-1 ms-0">
              <div class="col-md-8 offset-md-3">
                <div class="d-flex align-items-center gap-2">
                  <i class="icon ti ti-link text-secondary"></i>
                  <select class="form-select form-select-sm" v-model="line.planId"
                          @change="onPlanSelect(i)">
                    <option value="">No plan linked</option>
                    <option v-for="p in getPlansForLine(line)" :key="p.id" :value="p.id">
                      {{ p.treatmentName }}
                      <template v-if="formatPlanTeeth(p.toothNumbers)"> ({{ formatPlanTeeth(p.toothNumbers) }})</template>
                      — Session {{ p.completedSessions + 1 }}
                    </option>
                  </select>
                  <span v-if="line.planId && line.sessionNumber" class="badge bg-purple-lt text-nowrap">
                    Session {{ line.sessionNumber }}
                  </span>
                </div>
              </div>
            </div>
          </div>

          <button type="button" class="btn btn-ghost-secondary btn-sm mt-1"
                  @click="addLine">
            <i class="icon ti ti-plus me-1"></i>Add Procedure
          </button>
        </fieldset>

        <div v-if="amountLocked && !isInvoiced" class="form-hint mt-2">
          <i class="icon ti ti-lock me-1"></i>
          Amount charged is locked. Contact an administrator to make changes.
        </div>
      </div>

      <!-- Procedure notes -->
      <div class="col-12">
        <label class="form-label" for="tr-notes">Visit notes</label>
        <textarea class="form-control" id="tr-notes" rows="2"
                  v-model="form.procedureNotes"
                  :disabled="fullyLocked"
                  placeholder="General visit observations…"></textarea>
      </div>

      <!-- Next appointment -->
      <div class="col-md-6">
        <div class="d-flex align-items-center justify-content-between mb-1">
          <label class="form-label mb-0" for="tr-next-appt">Next appointment date</label>
          <a v-if="form.nextAppointmentDate && !fullyLocked" href="#"
             class="text-secondary small"
             @click.prevent="form.nextAppointmentDate = ''">
            <i class="icon ti ti-x me-1"></i>Clear
          </a>
        </div>
        <AppDatePicker v-if="!fullyLocked" v-model="form.nextAppointmentDate" id="tr-next-appt"
                       placeholder="Select date" />
        <input v-else type="text" class="form-control" disabled
               :value="form.nextAppointmentDate || '—'" />
      </div>
    </div>

    <template #footer-actions>
      <button v-if="!fullyLocked" type="button" class="btn btn-primary"
              :disabled="saving" @click="submit">
        <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-device-floppy me-1"></i>
        {{ editingId ? 'Save Changes' : 'Save Record' }}
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, computed, watch } from 'vue'
import AppModal from '@/components/ui/AppModal.vue'
import AppDatePicker from '@/components/ui/AppDatePicker.vue'
import LocalSearchSelect from '@/components/ui/LocalSearchSelect.vue'
import { useRecentSelections } from '@/composables/useRecentSelections'
import { gql } from '@/lib/gqlClient'
import { useAuthStore } from '@/stores/auth'

const props = defineProps({
  modelValue:      { type: Boolean, default: false },
  editingId:       { type: String,  default: null  },
  prefill:         { type: Object,  default: null  },
  lockedPatientId: { type: String,  default: null  },
  patients:        { type: Array,   default: () => [] },
  dentists:        { type: Array,   default: () => [] },
  treatments:      { type: Array,   default: () => [] },
  patientPlans:    { type: Array,   default: () => [] },
})
const emit = defineEmits(['update:modelValue', 'saved'])

const auth    = useAuthStore()
const isAdmin = computed(() => ['admin', 'owner'].includes(auth.user?.role))

// ── Recent procedures ───────────────────────────────────────────────────────
const { recentIds: recentProcedureIds, trackSelection: trackProcedure } =
  useRecentSelections('gcds:recent-procedures', { max: 5 })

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

// Invoiced: record is linked to an invoice — locks procedures/amounts
const isInvoiced   = computed(() => !!props.prefill?.invoiceId)
// Paid: any payment has been recorded — locks the entire record including staff
const hasPaid      = computed(() => (props.prefill?.paidCents ?? 0) > 0)
// Amount locked: invoiced OR editing as non-admin
const amountLocked = computed(() => isInvoiced.value || (!!props.editingId && !isAdmin.value))
// Full lock: paid (staff + everything) — admin can still edit
const fullyLocked  = computed(() => hasPaid.value && !isAdmin.value)

const isOpen = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v),
})

const patientDisplayName = computed(() => {
  if (props.prefill?.patientName) return props.prefill.patientName
  if (!form.patientId) return ''
  const p = props.patients.find(p => p.id === form.patientId)
  return p ? `${p.firstName} ${p.lastName}` : form.patientId
})

// ── GraphQL ───────────────────────────────────────────────────────────────────
const CREATE_MUTATION = `
  mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
    createTreatmentRecord(input: $input) {
      id patientId appointmentId date totalChargedCents
      patientName dentists { dentistName role }
      lines { id toothNumbers procedureName amountChargedCents }
    }
  }
`
const UPDATE_MUTATION = `
  mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
    updateTreatmentRecord(id: $id, input: $input) {
      id patientId date totalChargedCents
      patientName dentists { dentistName role }
      lines { id toothNumbers procedureName amountChargedCents }
    }
  }
`

// ── State ─────────────────────────────────────────────────────────────────────
const saving = ref(false)
const error  = ref('')

const EMPTY_LINE = () => ({
  toothNumbersRaw:      '',
  treatmentId:          '',
  procedureName:        '',
  amountChargedDisplay: 0,
  planId:               '',
  sessionNumber:        null,
})

const EMPTY_FORM = () => ({
  patientId:            '',
  appointmentId:        null,
  date:                 new Date().toISOString().split('T')[0],
  procedureNotes:       '',
  nextAppointmentDate:  '',
  staff: [{ userId: '', staffName: '', role: 'primary' }],
  lines: [EMPTY_LINE()],
})

const form = reactive(EMPTY_FORM())
const ve   = reactive({ patientId: '', date: '' })

const totalChargedDisplay = computed(() =>
  form.lines.reduce((sum, l) => sum + (Number(l.amountChargedDisplay) || 0), 0)
)

// ── Watch modelValue to reset/prefill ─────────────────────────────────────────
watch(() => props.modelValue, (open) => {
  if (!open) return
  error.value = ''
  Object.keys(ve).forEach(k => ve[k] = '')

  if (props.prefill?._editing) {
    Object.assign(form, {
      patientId:           props.prefill.patientId           ?? '',
      appointmentId:       props.prefill.appointmentId       ?? null,
      date:                props.prefill.date                ?? new Date().toISOString().split('T')[0],
      procedureNotes:      props.prefill.procedureNotes      ?? '',
      nextAppointmentDate: props.prefill.nextAppointmentDate ?? '',
      staff: props.prefill.dentists?.length
        ? props.prefill.dentists.map(d => ({
            userId:    d.userId ?? '',
            staffName: d.dentistName ?? '',
            role:      d.role ?? 'primary',
          }))
        : [{ userId: '', staffName: '', role: 'primary' }],
      lines: props.prefill.lines?.length
        ? props.prefill.lines.map(l => ({
            toothNumbersRaw:      (() => { try { return JSON.parse(l.toothNumbers || '[]').join(', ') } catch { return '' } })(),
            treatmentId:          l.treatmentId ?? '',
            procedureName:        l.procedureName ?? '',
            amountChargedDisplay: (l.amountChargedCents ?? 0) / 100,
          }))
        : [EMPTY_LINE()],
    })
  } else if (props.prefill) {
    // From appointment
    Object.assign(form, {
      ...EMPTY_FORM(),
      patientId:     props.prefill.patientId     ?? '',
      appointmentId: props.prefill.appointmentId ?? null,
      date:          props.prefill.date          ?? new Date().toISOString().split('T')[0],
      staff: props.prefill.dentistId
        ? [{ userId: props.prefill.dentistId, staffName: props.prefill.dentistName ?? '', role: 'primary' }]
        : [{ userId: '', staffName: '', role: 'primary' }],
    })
    // Pre-fill first line with appointment treatment
    if (props.prefill.treatmentId) {
      form.lines[0].treatmentId = props.prefill.treatmentId
      const t = props.treatments.find(t => t.id === props.prefill.treatmentId)
      if (t) {
        form.lines[0].procedureName        = t.name
        form.lines[0].amountChargedDisplay = t.basePriceCents / 100
      }
    }
  } else if (props.lockedPatientId) {
    Object.assign(form, { ...EMPTY_FORM(), patientId: props.lockedPatientId })
  } else {
    Object.assign(form, EMPTY_FORM())
  }
})

// ── Handlers ──────────────────────────────────────────────────────────────────
function addLine() {
  form.lines.push(EMPTY_LINE())
}

function onLinetreatmentChange(i) {
  const t = props.treatments.find(t => t.id === form.lines[i].treatmentId)
  if (t) {
    form.lines[i].procedureName = t.name
    if (!form.lines[i].amountChargedDisplay) {
      form.lines[i].amountChargedDisplay = t.basePriceCents / 100
    }
    // Auto-link to active plan if treatment is multi-session
    if (t.isMultiSession) {
      const matchingPlans = props.patientPlans.filter(
        p => p.treatmentId === t.id && p.status === 'in_progress'
      )
      if (matchingPlans.length === 1) {
        // Auto-select the only matching plan
        const plan = matchingPlans[0]
        form.lines[i].planId = plan.id
        form.lines[i].sessionNumber = plan.completedSessions + 1
        // Pre-fill tooth numbers from plan if line is empty
        if (!form.lines[i].toothNumbersRaw.trim()) {
          try {
            const teeth = JSON.parse(plan.toothNumbers || '[]')
            form.lines[i].toothNumbersRaw = teeth.join(', ')
          } catch {}
        }
        // Pre-fill session price for per_session plans
        if (plan.paymentMode === 'per_session' && plan.sessionPriceCents) {
          form.lines[i].amountChargedDisplay = plan.sessionPriceCents / 100
        }
      }
    } else {
      // Clear plan link if treatment is not multi-session
      form.lines[i].planId = ''
      form.lines[i].sessionNumber = null
    }
  }
}

// Get active plans matching a treatment for the plan picker dropdown
function getPlansForLine(line) {
  if (!line.treatmentId) return []
  return props.patientPlans.filter(
    p => p.treatmentId === line.treatmentId && p.status === 'in_progress'
  )
}

function onPlanSelect(i) {
  const plan = props.patientPlans.find(p => p.id === form.lines[i].planId)
  if (plan) {
    form.lines[i].sessionNumber = plan.completedSessions + 1
    // Pre-fill tooth numbers from plan
    if (!form.lines[i].toothNumbersRaw.trim()) {
      try {
        const teeth = JSON.parse(plan.toothNumbers || '[]')
        form.lines[i].toothNumbersRaw = teeth.join(', ')
      } catch {}
    }
    // Pre-fill session price for per_session plans
    if (plan.paymentMode === 'per_session' && plan.sessionPriceCents) {
      form.lines[i].amountChargedDisplay = plan.sessionPriceCents / 100
    }
  } else {
    form.lines[i].sessionNumber = null
  }
}

function onStaffSelect(i) {
  const member = props.dentists.find(d => d.id === form.staff[i].userId)
  if (member) {
    form.staff[i].staffName = `${member.firstName} ${member.lastName}`
  } else {
    form.staff[i].staffName = ''
  }
}

function validate() {
  ve.patientId = form.patientId ? '' : 'Patient is required.'
  ve.date      = form.date      ? '' : 'Date is required.'
  return !ve.patientId && !ve.date
}

function buildLines() {
  return form.lines.map((l, i) => ({
    toothNumbers:        l.toothNumbersRaw.trim()
      ? JSON.stringify(l.toothNumbersRaw.split(',').map(s => s.trim()).filter(Boolean))
      : '[]',
    treatmentId:         l.treatmentId   || null,
    procedureName:       l.procedureName || null,
    amountChargedCents:  Math.round((Number(l.amountChargedDisplay) || 0) * 100),
    sortOrder:           i,
    planId:              l.planId || null,
    sessionNumber:       l.sessionNumber || null,
  }))
}

function buildStaff() {
  return form.staff
    .filter(s => s.userId)
    .map(s => ({
      userId:      s.userId || null,
      dentistName: s.staffName.trim(),  // backend contract uses dentistName
      role:        s.role || 'primary',
    }))
}

async function submit() {
  if (!validate()) return
  saving.value = true
  error.value  = ''
  try {
    let result
    if (props.editingId) {
      const input = {
        date:                form.date,
        procedureNotes:      form.procedureNotes.trim() || null,
        nextAppointmentDate: form.nextAppointmentDate   || null,
        dentists:            buildStaff(),
        lines:               isInvoiced.value ? undefined : buildLines(),
      }
      const data = await gql(UPDATE_MUTATION, { id: props.editingId, input })
      result = data.updateTreatmentRecord
    } else {
      const input = {
        patientId:           form.patientId,
        appointmentId:       form.appointmentId || null,
        date:                form.date,
        procedureNotes:      form.procedureNotes.trim() || null,
        nextAppointmentDate: form.nextAppointmentDate   || null,
        dentists:            buildStaff(),
        lines:               buildLines(),
      }
      const data = await gql(CREATE_MUTATION, { input })
      result = data.createTreatmentRecord
    }
    emit('saved', result)
    emit('update:modelValue', false)
  } catch (e) {
    error.value = e.message
  } finally {
    saving.value = false
  }
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatMoney(val) {
  return '₱' + (Number(val) || 0).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

function formatPlanTeeth(json) {
  try {
    const a = JSON.parse(json || '[]')
    return a.length ? a.join(', ') : ''
  } catch { return '' }
}
</script>
