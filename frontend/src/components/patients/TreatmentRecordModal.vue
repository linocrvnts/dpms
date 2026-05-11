<template>
  <AppModal
    :id="editingId ? 'modal-edit-tr' : 'modal-new-tr'"
    :title="editingId ? 'Edit Treatment Record' : (prefill?.appointmentId ? 'Record Treatment' : 'New Treatment Record')"
    v-model="isOpen"
    size="lg"
  >
    <div v-if="error" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ error }}</div>
      <a class="btn-close" @click="error = ''" aria-label="close"></a>
    </div>

    <!-- Invoiced/paid notice -->
    <div v-if="(isInvoiced || hasPaid) && !overrideEnabled" class="alert alert-warning mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-lock"></i></div>
      <div>
        <div class="fw-medium">{{ hasPaid ? 'Payment recorded' : 'Invoice generated' }}</div>
        <div class="small">
          <template v-if="hasPaid">
            This record has been paid. All fields are locked.
            <template v-if="isAdmin">
              Administrators can unlock for corrections.
            </template>
            <template v-else> Contact an administrator to make changes.</template>
          </template>
          <template v-else>
            Procedures and amounts are locked. Staff assignment and visit notes can still be edited.
          </template>
        </div>
        <button v-if="isAdmin && hasPaid && !overrideEnabled" type="button"
                class="btn btn-sm btn-ghost-warning mt-2"
                @click="overrideEnabled = true">
          <i class="icon ti ti-lock-open me-1"></i>Enable Editing
        </button>
      </div>
    </div>

    <!-- Override active notice -->
    <div v-if="overrideEnabled" class="alert alert-info alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-shield-check"></i></div>
      <div>
        <div class="fw-medium">Admin override active</div>
        <div class="small">You are editing a paid record. An override reason is required before saving.</div>
      </div>
      <a class="btn-close" @click="overrideEnabled = false" aria-label="close"></a>
    </div>

    <div class="row g-3">
      <!-- Patient (read-only if from appointment, locked patient, or editing) -->
      <div v-if="prefill?.appointmentId || editingId || lockedPatientId" class="col-md-6">
        <label class="form-label">Patient</label>
        <input type="text" class="form-control" disabled :value="patientDisplayName" />
      </div>
      <div v-else class="col-md-6">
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
                       v-model="form.date" id="tr-date" placeholder="Select date"
                       :class="{ 'is-invalid': ve.date }" />
        <input v-else type="text" class="form-control" disabled :value="form.date" />
        <div v-if="ve.date" class="invalid-feedback">{{ ve.date }}</div>
      </div>

      <!-- Staff (dentist / assistant / receptionist) -->
      <div class="col-12">
        <label class="form-label required">Staff</label>
        <fieldset :disabled="effectiveFullLock">
        <div v-for="(s, i) in form.staff" :key="i" class="d-flex gap-2 mb-2">
          <select class="form-select" v-model="s.userId" @change="onStaffSelect(i)"
                  :class="{ 'is-invalid': ve.staff && !s.userId }">
            <option value="">Select staff…</option>
            <option v-for="member in availableStaffFor(i)" :key="member.id" :value="member.id">
              {{ member.firstName }} {{ member.lastName }}
            </option>
          </select>
          <select class="form-select w-auto" v-model="s.role">
            <option value="primary">Primary Dentist</option>
            <option value="assisting">Assisting Dentist</option>
            <option value="assistant">Assistant</option>
            <option value="assistant_2">2nd Assistant</option>
            <option value="receptionist">Receptionist</option>
          </select>
          <button type="button" class="btn btn-ghost-danger btn-icon"
                  @click="form.staff.splice(i, 1)"
                  :disabled="form.staff.length === 1">
            <i class="icon ti ti-x"></i>
          </button>
        </div>
        <div v-if="ve.staff" class="text-danger small mb-2">{{ ve.staff }}</div>
        <div v-if="staffRoleWarnings.length" class="mb-2">
          <div v-for="(w, wi) in staffRoleWarnings" :key="wi" class="text-warning small">
            <i class="icon ti ti-alert-triangle me-1"></i>{{ w }}
          </div>
        </div>
        <button type="button" class="btn btn-ghost-secondary btn-sm"
                @click="form.staff.push({ userId: '', staffName: '', role: 'assisting' })">
          <i class="icon ti ti-plus me-1"></i>Add Staff
        </button>
        </fieldset>
      </div>

      <!-- Procedure lines -->
      <div class="col-12">
        <div class="d-flex align-items-center justify-content-between mb-2">
          <label class="form-label mb-0 required">Procedures</label>
          <span class="text-secondary small">Total: <strong>{{ formatMoney(totalChargedDisplay) }}</strong></span>
        </div>

        <fieldset :disabled="effectiveProcedureLock">
          <!-- Column headers -->
          <div class="row g-2 mb-1 d-none d-md-flex">
            <div class="col-md-2"><span class="text-secondary small">Tooth No./s</span></div>
            <div class="col-md-3"><span class="text-secondary small">Procedure</span></div>
            <div class="col-md-2"><span class="text-secondary small">Amount charged (₱)</span></div>
            <div class="col-md-1"><span class="text-secondary small">Qty</span></div>
            <div class="col-md-2"><span class="text-secondary small">Lab fee (₱)</span></div>
            <div class="col-md-1"></div>
          </div>

          <div v-for="(line, i) in form.lines" :key="i" class="mb-3">
            <div class="row g-2 align-items-center">
              <div class="col-md-2">
                <input type="text" class="form-control"
                       v-model="line.toothNumbersRaw"
                       :class="{ 'is-invalid': ve.lines?.[i]?.tooth }"
                       placeholder="e.g. 46, 47" />
                <div v-if="ve.lines?.[i]?.tooth" class="invalid-feedback">{{ ve.lines[i].tooth }}</div>
              </div>
              <div class="col-md-3">
                <LocalSearchSelect
                  v-model="line.treatmentId"
                  :options="activeTreatments"
                  label-field="name"
                  value-field="id"
                  group-field="category"
                  :group-order="TREATMENT_CATEGORY_ORDER"
                  :recent-ids="filteredRecentIds"
                  placeholder="Select procedure…"
                  search-placeholder="Search procedures…"
                  :disabled="effectiveProcedureLock"
                  :error="ve.lines?.[i]?.procedure || ''"
                  @select="(t) => { onLinetreatmentChange(i); trackProcedure(t.id) }"
                />
              </div>
              <div class="col-md-2">
                <input type="number" class="form-control text-end"
                       v-model.number="line.amountChargedDisplay"
                       min="0" step="0.01" placeholder="0.00"
                       :readonly="effectiveAmountLock"
                       :class="{ 'bg-light': effectiveAmountLock, 'is-invalid': ve.lines?.[i]?.amount }" />
                <div v-if="ve.lines?.[i]?.amount" class="invalid-feedback">{{ ve.lines[i].amount }}</div>
              </div>
              <div class="col-md-1">
                <input type="number" class="form-control text-center"
                       v-model.number="line.quantity"
                       min="1" step="1" placeholder="1" />
              </div>
              <div class="col-md-2">
                <div v-if="isDentureProc(line.procedureName)" class="input-group">
                  <span class="input-group-text">₱</span>
                  <input type="number" class="form-control"
                         v-model.number="line.labFeeDisplay"
                         min="0" step="0.01" placeholder="0.00" />
                </div>
                <span v-else class="text-secondary small">—</span>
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

            <!-- Inline plan creation (multi-session treatment with no existing plan) -->
            <div v-else-if="needsPlanCreation(line)" class="row g-2 mt-2 ms-0">
              <div class="col-md-9 offset-md-3">
                <div class="border rounded p-3 bg-light">
                  <div class="d-flex align-items-center justify-content-between mb-2">
                    <span class="fw-medium small">
                      <i class="icon ti ti-refresh me-1"></i>Multi-session treatment
                    </span>
                    <a v-if="!line.showPlanSetup" href="#" class="small"
                       @click.prevent="line.showPlanSetup = true">
                      Set up payment plan
                    </a>
                    <a v-else href="#" class="small text-secondary"
                       @click.prevent="line.showPlanSetup = false; clearPlanSetup(i)">
                      Skip
                    </a>
                  </div>

                  <template v-if="line.showPlanSetup">
                    <div class="row g-2">
                      <div class="col-12">
                        <label class="form-label small required">Payment mode</label>
                        <select class="form-select form-select-sm" v-model="line.planPaymentMode">
                          <option value="">Select…</option>
                          <option value="per_session">Per session (fixed charge each visit)</option>
                          <option value="half_down">Half down, balance on completion</option>
                          <option value="deposit_balance">Deposit + deferred final price</option>
                        </select>
                      </div>

                      <!-- Per session price -->
                      <div v-if="line.planPaymentMode === 'per_session'" class="col-md-6">
                        <label class="form-label small required">Session price (₱)</label>
                        <div class="input-group input-group-sm">
                          <span class="input-group-text">₱</span>
                          <input type="number" class="form-control" min="0" step="0.01"
                                 v-model.number="line.planSessionPrice" />
                        </div>
                      </div>

                      <!-- Half down: agreed price -->
                      <div v-if="line.planPaymentMode === 'half_down'" class="col-md-6">
                        <label class="form-label small required">Agreed total price (₱)</label>
                        <div class="input-group input-group-sm">
                          <span class="input-group-text">₱</span>
                          <input type="number" class="form-control" min="0" step="0.01"
                                 v-model.number="line.planAgreedPrice" />
                        </div>
                      </div>
                      <div v-if="line.planPaymentMode === 'half_down'" class="col-md-6">
                        <label class="form-label small">Down payment (50%)</label>
                        <div class="input-group input-group-sm">
                          <span class="input-group-text">₱</span>
                          <input type="text" class="form-control bg-light" readonly
                                 :value="formatNumber((line.planAgreedPrice || 0) / 2)" />
                        </div>
                      </div>

                      <!-- Deposit balance -->
                      <div v-if="line.planPaymentMode === 'deposit_balance'" class="col-md-6">
                        <label class="form-label small required">Deposit amount (₱)</label>
                        <div class="input-group input-group-sm">
                          <span class="input-group-text">₱</span>
                          <input type="number" class="form-control" min="0" step="0.01"
                                 v-model.number="line.planDownPayment" />
                        </div>
                      </div>

                      <!-- Estimated sessions -->
                      <div class="col-md-6">
                        <label class="form-label small">Estimated sessions</label>
                        <input type="number" class="form-control form-control-sm" min="1"
                               v-model.number="line.planEstimatedSessions" placeholder="Open-ended" />
                      </div>
                    </div>
                  </template>

                  <div v-else class="text-secondary small">
                    This is the first session. Set up a payment plan to track sessions and billing.
                  </div>
                </div>
              </div>
            </div>
          </div>

          <button type="button" class="btn btn-ghost-secondary btn-sm mt-1"
                  @click="addLine">
            <i class="icon ti ti-plus me-1"></i>Add Procedure
          </button>
        </fieldset>

        <div v-if="ve.lines?.general" class="text-danger small mt-2">{{ ve.lines.general }}</div>

        <div v-if="effectiveAmountLock && !effectiveProcedureLock" class="form-hint mt-2">
          <i class="icon ti ti-lock me-1"></i>
          Amount charged is locked. Contact an administrator to make changes.
        </div>
      </div>

      <!-- Visit notes -->
      <div class="col-12">
        <label class="form-label" for="tr-notes">Visit notes</label>
        <textarea class="form-control" id="tr-notes" rows="2"
                  v-model="form.procedureNotes"
                  :disabled="effectiveFullLock"
                  placeholder="General visit observations…"></textarea>
      </div>

      <!-- Next appointment -->
      <div class="col-md-6">
        <div class="d-flex align-items-center justify-content-between mb-1">
          <label class="form-label mb-0" for="tr-next-appt">Next appointment date</label>
          <a v-if="form.nextAppointmentDate && !effectiveFullLock" href="#"
             class="text-secondary small"
             @click.prevent="form.nextAppointmentDate = ''">
            <i class="icon ti ti-x me-1"></i>Clear
          </a>
        </div>
        <AppDatePicker v-if="!effectiveFullLock" v-model="form.nextAppointmentDate" id="tr-next-appt"
                       placeholder="Select date"
                       :class="{ 'is-invalid': ve.nextAppointmentDate }" />
        <input v-else type="text" class="form-control" disabled
               :value="form.nextAppointmentDate || '—'" />
        <div v-if="ve.nextAppointmentDate" class="invalid-feedback d-block">{{ ve.nextAppointmentDate }}</div>
      </div>

      <!-- Override reason (shown only when admin override is active) -->
      <div v-if="overrideEnabled" class="col-12">
        <label class="form-label required" for="tr-override-reason">Override reason</label>
        <textarea class="form-control" id="tr-override-reason" rows="2"
                  v-model="form.overrideReason"
                  :class="{ 'is-invalid': ve.overrideReason }"
                  placeholder="Explain why this paid record needs to be modified…"></textarea>
        <div v-if="ve.overrideReason" class="invalid-feedback">{{ ve.overrideReason }}</div>
      </div>
    </div>

    <template #footer-actions>
      <button v-if="!effectiveFullLock || overrideEnabled" type="button" class="btn btn-primary"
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
  lockedPatientName: { type: String, default: null },
  patients:        { type: Array,   default: () => [] },
  dentists:        { type: Array,   default: () => [] },
  treatments:      { type: Array,   default: () => [] },
  patientPlans:    { type: Array,   default: () => [] },
})
const emit = defineEmits(['update:modelValue', 'saved'])

const auth    = useAuthStore()
const isAdmin = computed(() => ['admin', 'owner'].includes(auth.user?.role))

// ── Recent procedures (scoped by user ID) ───────────────────────────────────
const recentStorageKey = computed(() => {
  const userId = auth.user?.id || 'anon'
  return `cervantiq:recent-procedures:${userId}`
})
const { recentIds: recentProcedureIds, trackSelection: trackProcedure } =
  useRecentSelections(recentStorageKey.value, { max: 5 })

// Filter recent IDs to exclude inactive/deleted treatments
const filteredRecentIds = computed(() =>
  recentProcedureIds.value.filter(id =>
    props.treatments.some(t => t.id === id && t.isActive !== false)
  )
)

// Only show active treatments in the procedure selector
const activeTreatments = computed(() =>
  props.treatments.filter(t => t.isActive !== false)
)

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

// ── Lock states ─────────────────────────────────────────────────────────────
// Invoiced: record is linked to an invoice — locks procedures/amounts
const isInvoiced   = computed(() => !!props.prefill?.invoiceId)
// Paid: any payment has been recorded — locks the entire record including staff
const hasPaid      = computed(() => (props.prefill?.paidCents ?? 0) > 0)
// Amount locked: invoiced OR editing as non-admin
const amountLocked = computed(() => isInvoiced.value || (!!props.editingId && !isAdmin.value))
// Full lock: paid (staff + everything) — admin can still edit via override
const fullyLocked  = computed(() => hasPaid.value && !isAdmin.value)

// Admin override state — requires deliberate action
const overrideEnabled = ref(false)

// Effective locks consider override state
const effectiveFullLock      = computed(() => fullyLocked.value || (hasPaid.value && isAdmin.value && !overrideEnabled.value))
const effectiveProcedureLock = computed(() => effectiveFullLock.value || (isInvoiced.value && !overrideEnabled.value))
const effectiveAmountLock    = computed(() => effectiveProcedureLock.value || (!!props.editingId && !isAdmin.value))

const isOpen = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v),
})

const patientDisplayName = computed(() => {
  if (props.prefill?.patientName) return props.prefill.patientName
  if (props.lockedPatientName) return props.lockedPatientName
  if (!form.patientId) return ''
  const p = props.patients.find(p => p.id === form.patientId)
  return p ? `${p.firstName} ${p.lastName}` : ''
})

// ── GraphQL ───────────────────────────────────────────────────────────────────
const CREATE_MUTATION = `
  mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
    createTreatmentRecord(input: $input) {
      id patientId appointmentId date totalChargedCents
      patientName dentists { userId dentistName role }
      lines { id toothNumbers treatmentId procedureName amountChargedCents quantity labFeeCents }
    }
  }
`
const UPDATE_MUTATION = `
  mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
    updateTreatmentRecord(id: $id, input: $input) {
      id patientId date totalChargedCents
      patientName dentists { userId dentistName role }
      lines { id toothNumbers treatmentId procedureName amountChargedCents quantity labFeeCents }
    }
  }
`
const CREATE_PLAN_MUTATION = `
  mutation CreateTreatmentPlan($input: CreateTreatmentPlanInput!) {
    createTreatmentPlan(input: $input) {
      id treatmentId status paymentMode completedSessions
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
  quantity:             1,
  labFeeDisplay:        0,
  planId:               '',
  sessionNumber:        null,
  // Inline plan creation fields
  showPlanSetup:        false,
  planPaymentMode:      '',
  planSessionPrice:     0,
  planAgreedPrice:      0,
  planDownPayment:      0,
  planEstimatedSessions: null,
})

const EMPTY_FORM = () => ({
  patientId:            '',
  appointmentId:        null,
  date:                 new Date().toISOString().split('T')[0],
  procedureNotes:       '',
  nextAppointmentDate:  '',
  overrideReason:       '',
  staff: [{ userId: '', staffName: '', role: 'primary' }],
  lines: [EMPTY_LINE()],
})

const form = reactive(EMPTY_FORM())
const ve   = reactive({ patientId: '', date: '', staff: '', lines: null, nextAppointmentDate: '', overrideReason: '' })

const totalChargedDisplay = computed(() =>
  form.lines.reduce((sum, l) => sum + (Number(l.amountChargedDisplay) || 0), 0)
)

// ── Duplicate staff prevention ────────────────────────────────────────────────
function availableStaffFor(index) {
  const selectedIds = form.staff
    .filter((s, i) => i !== index && s.userId)
    .map(s => s.userId)
  return props.dentists.filter(d => !selectedIds.includes(d.id))
}

// ── Watch modelValue to reset/prefill ─────────────────────────────────────────
watch(() => props.modelValue, (open) => {
  if (!open) return
  error.value = ''
  overrideEnabled.value = false
  Object.keys(ve).forEach(k => { ve[k] = k === 'lines' ? null : '' })

  if (props.prefill?._editing) {
    Object.assign(form, {
      patientId:           props.prefill.patientId           ?? '',
      appointmentId:       props.prefill.appointmentId       ?? null,
      date:                props.prefill.date                ?? new Date().toISOString().split('T')[0],
      procedureNotes:      props.prefill.procedureNotes      ?? '',
      nextAppointmentDate: props.prefill.nextAppointmentDate ?? '',
      overrideReason:      '',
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
            quantity:             l.quantity ?? 1,
            labFeeDisplay:        (l.labFeeCents ?? 0) / 100,
            planId:               l.planId ?? '',
            sessionNumber:        l.sessionNumber ?? null,
            showPlanSetup:        false,
            planPaymentMode:      '',
            planSessionPrice:     0,
            planAgreedPrice:      0,
            planDownPayment:      0,
            planEstimatedSessions: null,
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
        const plan = matchingPlans[0]
        form.lines[i].planId = plan.id
        form.lines[i].sessionNumber = plan.completedSessions + 1
        if (!form.lines[i].toothNumbersRaw.trim()) {
          try {
            const teeth = JSON.parse(plan.toothNumbers || '[]')
            form.lines[i].toothNumbersRaw = teeth.join(', ')
          } catch {}
        }
        if (plan.paymentMode === 'per_session' && plan.sessionPriceCents) {
          form.lines[i].amountChargedDisplay = plan.sessionPriceCents / 100
        }
        form.lines[i].showPlanSetup = false
      } else if (matchingPlans.length === 0) {
        form.lines[i].planId = ''
        form.lines[i].sessionNumber = null
        form.lines[i].planSessionPrice = t.basePriceCents ? t.basePriceCents / 100 : 0
        form.lines[i].planAgreedPrice = t.basePriceCents ? t.basePriceCents / 100 : 0
        if (t.defaultPaymentMode) form.lines[i].planPaymentMode = t.defaultPaymentMode
        if (t.defaultSessions) form.lines[i].planEstimatedSessions = t.defaultSessions
      }
    } else {
      form.lines[i].planId = ''
      form.lines[i].sessionNumber = null
      form.lines[i].showPlanSetup = false
    }
  }
}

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
    if (!form.lines[i].toothNumbersRaw.trim()) {
      try {
        const teeth = JSON.parse(plan.toothNumbers || '[]')
        form.lines[i].toothNumbersRaw = teeth.join(', ')
      } catch {}
    }
    if (plan.paymentMode === 'per_session' && plan.sessionPriceCents) {
      form.lines[i].amountChargedDisplay = plan.sessionPriceCents / 100
    }
  } else {
    form.lines[i].sessionNumber = null
  }
}

function needsPlanCreation(line) {
  if (!line.treatmentId) return false
  const t = props.treatments.find(t => t.id === line.treatmentId)
  if (!t || !t.isMultiSession) return false
  const existing = props.patientPlans.filter(
    p => p.treatmentId === line.treatmentId && p.status === 'in_progress'
  )
  return existing.length === 0
}

function clearPlanSetup(i) {
  form.lines[i].planPaymentMode = ''
  form.lines[i].planSessionPrice = 0
  form.lines[i].planAgreedPrice = 0
  form.lines[i].planDownPayment = 0
  form.lines[i].planEstimatedSessions = null
}

function onStaffSelect(i) {
  const member = props.dentists.find(d => d.id === form.staff[i].userId)
  if (member) {
    form.staff[i].staffName = `${member.firstName} ${member.lastName}`
  } else {
    form.staff[i].staffName = ''
  }
}

// ── Clinical role mismatch warnings ───────────────────────────────────────────
const staffRoleWarnings = computed(() => {
  const warnings = []
  for (const s of form.staff) {
    if (!s.userId) continue
    const member = props.dentists.find(d => d.id === s.userId)
    if (!member) continue

    const systemRole = member.role // 'owner', 'admin', 'dentist', 'staff'
    const clinicalRole = s.role    // 'primary', 'assisting', 'assistant', 'assistant_2', 'receptionist'

    // Dentist clinical roles should be assigned to dentist/owner users
    if ((clinicalRole === 'primary' || clinicalRole === 'assisting') && systemRole === 'staff') {
      warnings.push(`${member.firstName} ${member.lastName} is a staff member assigned as ${clinicalRole === 'primary' ? 'Primary Dentist' : 'Assisting Dentist'}. Typically only dentists fill this role.`)
    }
    // Non-dentist clinical roles assigned to dentist users
    if ((clinicalRole === 'assistant' || clinicalRole === 'assistant_2' || clinicalRole === 'receptionist') && systemRole === 'dentist') {
      const roleLabel = { assistant: 'Assistant', assistant_2: '2nd Assistant', receptionist: 'Receptionist' }
      warnings.push(`${member.firstName} ${member.lastName} is a dentist assigned as ${roleLabel[clinicalRole]}. This is unusual but allowed.`)
    }
  }
  return warnings
})

// ── Validation ────────────────────────────────────────────────────────────────
function validate() {
  let valid = true

  // Patient
  ve.patientId = form.patientId ? '' : 'Patient is required.'
  if (ve.patientId) valid = false

  // Date
  ve.date = form.date ? '' : 'Date is required.'
  if (ve.date) valid = false

  // Staff: at least one selected, at least one primary
  const selectedStaff = form.staff.filter(s => s.userId)
  if (selectedStaff.length === 0) {
    ve.staff = 'At least one staff member is required.'
    valid = false
  } else if (!selectedStaff.some(s => s.role === 'primary')) {
    ve.staff = 'At least one Primary staff member is required.'
    valid = false
  } else {
    ve.staff = ''
  }

  // Procedures: at least one line, each must have a procedure, amount >= 0
  const lineErrors = []
  let hasGeneralLineError = ''

  if (form.lines.length === 0 || form.lines.every(l => !l.treatmentId)) {
    hasGeneralLineError = 'At least one procedure is required.'
    valid = false
  }

  for (let i = 0; i < form.lines.length; i++) {
    const line = form.lines[i]
    const err = {}

    if (!line.treatmentId) {
      err.procedure = 'Procedure is required.'
      valid = false
    }

    const amount = Number(line.amountChargedDisplay)
    if (isNaN(amount) || amount < 0) {
      err.amount = 'Amount must be zero or greater.'
      valid = false
    }

    // Tooth number validation: required if treatment requires tooth-level tracking
    // Since there's no explicit `requiresToothNumber` field, we skip mandatory tooth validation
    // but validate format if provided
    if (line.toothNumbersRaw.trim()) {
      const teeth = line.toothNumbersRaw.split(',').map(s => s.trim()).filter(Boolean)
      const invalidTooth = teeth.find(t => !/^\d{2}$/.test(t))
      if (invalidTooth) {
        err.tooth = 'Use FDI notation (two-digit numbers), e.g. 11, 46.'
        valid = false
      }
    }

    lineErrors.push(Object.keys(err).length > 0 ? err : null)
  }

  ve.lines = lineErrors.some(e => e !== null) || hasGeneralLineError
    ? { ...lineErrors, general: hasGeneralLineError }
    : null

  // Next appointment date: must not be earlier than treatment date
  if (form.nextAppointmentDate && form.date) {
    if (form.nextAppointmentDate < form.date) {
      ve.nextAppointmentDate = 'Next appointment date cannot be earlier than the treatment date.'
      valid = false
    } else {
      ve.nextAppointmentDate = ''
    }
  } else {
    ve.nextAppointmentDate = ''
  }

  // Override reason required when override is active
  if (overrideEnabled.value) {
    if (!form.overrideReason.trim()) {
      ve.overrideReason = 'Override reason is required when editing a paid record.'
      valid = false
    } else {
      ve.overrideReason = ''
    }
  } else {
    ve.overrideReason = ''
  }

  return valid
}

function buildLines() {
  return form.lines.map((l, i) => ({
    toothNumbers:        l.toothNumbersRaw.trim()
      ? JSON.stringify(l.toothNumbersRaw.split(',').map(s => s.trim()).filter(Boolean))
      : '[]',
    treatmentId:         l.treatmentId   || null,
    procedureName:       l.procedureName || null,
    amountChargedCents:  Math.round((Number(l.amountChargedDisplay) || 0) * 100),
    quantity:            Number(l.quantity) || 1,
    labFeeCents:         isDentureProc(l.procedureName) && l.labFeeDisplay
      ? Math.round((Number(l.labFeeDisplay) || 0) * 100)
      : null,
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
      dentistName: s.staffName.trim(),
      role:        s.role || 'primary',
    }))
}

async function submit() {
  if (!validate()) return
  saving.value = true
  error.value  = ''
  try {
    // Step 1: Create any inline plans before saving the record
    if (!props.editingId) {
      for (const line of form.lines) {
        if (line.showPlanSetup && line.planPaymentMode && line.treatmentId) {
          const toothNumbers = line.toothNumbersRaw.trim()
            ? JSON.stringify(line.toothNumbersRaw.split(',').map(s => s.trim()).filter(Boolean))
            : '[]'

          const planInput = {
            patientId:         form.patientId,
            treatmentId:       line.treatmentId,
            toothNumbers,
            estimatedSessions: line.planEstimatedSessions || null,
            paymentMode:       line.planPaymentMode,
            agreedPriceCents:  line.planPaymentMode === 'half_down'
              ? Math.round((line.planAgreedPrice || 0) * 100) : null,
            sessionPriceCents: line.planPaymentMode === 'per_session'
              ? Math.round((line.planSessionPrice || 0) * 100) : null,
            downPaymentCents:  line.planPaymentMode === 'deposit_balance'
              ? Math.round((line.planDownPayment || 0) * 100) : null,
          }

          const planData = await gql(CREATE_PLAN_MUTATION, { input: planInput })
          line.planId = planData.createTreatmentPlan.id
          line.sessionNumber = 1
        }
      }
    }

    // Step 2: Save the treatment record
    let result
    if (props.editingId) {
      const input = {
        date:                form.date,
        procedureNotes:      form.procedureNotes.trim() || null,
        nextAppointmentDate: form.nextAppointmentDate   || null,
        dentists:            buildStaff(),
        lines:               effectiveProcedureLock.value && !overrideEnabled.value ? undefined : buildLines(),
        overrideReason:      overrideEnabled.value ? form.overrideReason.trim() : null,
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
function isDentureProc(name) {
  return name && name.toLowerCase().includes('denture')
}

function formatMoney(val) {
  return '₱' + (Number(val) || 0).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

function formatNumber(val) {
  return (Number(val) || 0).toLocaleString('en-PH', {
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
