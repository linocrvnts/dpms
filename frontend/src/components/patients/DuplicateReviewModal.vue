<template>
  <AppModal v-model="show" id="duplicate-review-modal" title="Review Duplicate Candidate" size="xl">
    <!-- Loading -->
    <div v-if="loading" class="text-center text-secondary py-5">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading patient details…
    </div>

    <!-- Error -->
    <div v-else-if="loadError" class="alert alert-danger alert-dismissible" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ loadError }}</div>
      <a class="btn-close" @click="loadError = ''" aria-label="close"></a>
    </div>

    <template v-else-if="patientA && patientB">
      <!-- Match info -->
      <div class="mb-3 d-flex flex-wrap align-items-center gap-2">
        <span :class="confidenceBadgeClass(candidate.confidenceScore)">
          {{ Math.round(candidate.confidenceScore) }}% match
        </span>
        <span v-for="label in parseReasons(candidate.matchReason)" :key="label" class="badge bg-blue-lt">{{ label }}</span>
      </div>

      <!-- Side-by-side comparison -->
      <div class="row g-3 mb-4">
        <!-- Patient A -->
        <div class="col-md-6">
          <div class="card" :class="{ 'border-primary': selectedTarget === 'A' }">
            <div class="card-header">
              <h3 class="card-title">
                <i class="icon ti ti-user me-1"></i>Patient A
              </h3>
              <div class="card-options">
                <button
                  class="btn btn-sm"
                  :class="selectedTarget === 'A' ? 'btn-primary' : 'btn-ghost-primary'"
                  @click="selectedTarget = 'A'"
                  :disabled="!canMerge"
                >
                  <i class="icon ti ti-check me-1"></i>Keep
                </button>
              </div>
            </div>
            <div class="card-body p-0">
              <table class="table table-sm table-vcenter mb-0">
                <tbody>
                  <tr v-for="field in comparisonFields" :key="field.key">
                    <td class="text-secondary" style="width:40%">{{ field.label }}</td>
                    <td :class="{ 'bg-yellow-lt': isDifferent(field.key) }">
                      {{ displayValue(patientA, field.key) }}
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>
        </div>

        <!-- Patient B -->
        <div class="col-md-6">
          <div class="card" :class="{ 'border-primary': selectedTarget === 'B' }">
            <div class="card-header">
              <h3 class="card-title">
                <i class="icon ti ti-user me-1"></i>Patient B
              </h3>
              <div class="card-options">
                <button
                  class="btn btn-sm"
                  :class="selectedTarget === 'B' ? 'btn-primary' : 'btn-ghost-primary'"
                  @click="selectedTarget = 'B'"
                  :disabled="!canMerge"
                >
                  <i class="icon ti ti-check me-1"></i>Keep
                </button>
              </div>
            </div>
            <div class="card-body p-0">
              <table class="table table-sm table-vcenter mb-0">
                <tbody>
                  <tr v-for="field in comparisonFields" :key="field.key">
                    <td class="text-secondary" style="width:40%">{{ field.label }}</td>
                    <td :class="{ 'bg-yellow-lt': isDifferent(field.key) }">
                      {{ displayValue(patientB, field.key) }}
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>
        </div>
      </div>

      <!-- Related Records Section -->
      <div class="card mb-4">
        <div class="card-header">
          <h3 class="card-title">Related Records to Reconcile</h3>
        </div>
        <div class="card-body p-0">
          <table class="table table-sm table-vcenter mb-0">
            <thead>
              <tr>
                <th>Record Type</th>
                <th class="text-center">Patient A</th>
                <th class="text-center">Patient B</th>
                <th>Reconciliation</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>Medical history</td>
                <td class="text-center">
                  <span :class="countsA.medicalHistory ? 'badge bg-green-lt' : 'badge bg-secondary-lt'">
                    {{ countsA.medicalHistory ? 'Complete' : 'None' }}
                  </span>
                </td>
                <td class="text-center">
                  <span :class="countsB.medicalHistory ? 'badge bg-green-lt' : 'badge bg-secondary-lt'">
                    {{ countsB.medicalHistory ? 'Complete' : 'None' }}
                  </span>
                </td>
                <td class="small text-secondary">
                  <template v-if="countsA.medicalHistory && countsB.medicalHistory">
                    <span class="text-warning"><i class="icon ti ti-alert-triangle me-1"></i>Both exist — conflict</span>
                  </template>
                  <template v-else-if="countsA.medicalHistory || countsB.medicalHistory">
                    Kept with canonical patient
                  </template>
                  <template v-else>No records</template>
                </td>
              </tr>
              <tr>
                <td>Dental history</td>
                <td class="text-center">
                  <span :class="countsA.dentalHistory ? 'badge bg-green-lt' : 'badge bg-secondary-lt'">
                    {{ countsA.dentalHistory ? 'Complete' : 'None' }}
                  </span>
                </td>
                <td class="text-center">
                  <span :class="countsB.dentalHistory ? 'badge bg-green-lt' : 'badge bg-secondary-lt'">
                    {{ countsB.dentalHistory ? 'Complete' : 'None' }}
                  </span>
                </td>
                <td class="small text-secondary">
                  <template v-if="countsA.dentalHistory && countsB.dentalHistory">
                    <span class="text-warning"><i class="icon ti ti-alert-triangle me-1"></i>Both exist — conflict</span>
                  </template>
                  <template v-else-if="countsA.dentalHistory || countsB.dentalHistory">
                    Kept with canonical patient
                  </template>
                  <template v-else>No records</template>
                </td>
              </tr>
              <tr v-for="rec in recordTypes" :key="rec.key">
                <td>{{ rec.label }}</td>
                <td class="text-center">{{ countsA[rec.key] }}</td>
                <td class="text-center">{{ countsB[rec.key] }}</td>
                <td class="small text-secondary">Reassigned to canonical patient</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <!-- Medical history conflict warning -->
      <div v-if="hasMedicalConflict" class="alert alert-warning" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
        <div>
          <strong>Medical history conflict.</strong>
          Both patients have medical history records. The target patient's medical history will be kept.
          The source patient's medical history is preserved in the merge snapshot for reference.
        </div>
      </div>

      <!-- Merge summary (shown when a target is selected) -->
      <div v-if="selectedTarget && canMerge" class="card">
        <div class="card-header">
          <h3 class="card-title">Merge Summary</h3>
        </div>
        <div class="card-body">
          <div class="row">
            <div class="col-md-6">
              <div class="mb-2">
                <span class="text-secondary">Keep (target):</span>
                <strong class="ms-1">{{ selectedTarget === 'A' ? fullName(patientA) : fullName(patientB) }}</strong>
              </div>
              <div class="mb-2">
                <span class="text-secondary">Merge away (source):</span>
                <strong class="ms-1">{{ selectedTarget === 'A' ? fullName(patientB) : fullName(patientA) }}</strong>
              </div>
            </div>
            <div class="col-md-6">
              <div class="mb-2">
                <span class="text-secondary">Records to move:</span>
                <strong class="ms-1">{{ totalRecordsToMove }}</strong>
              </div>
              <div v-if="hasMedicalConflict" class="mb-2">
                <span class="badge bg-warning-lt">Medical history conflict</span>
              </div>
            </div>
          </div>
          <div class="mt-2">
            <label class="form-label">Merge reason (optional)</label>
            <input type="text" class="form-control" v-model="mergeReason"
                   placeholder="e.g. Confirmed duplicate from data migration" />
          </div>
        </div>
      </div>
    </template>

    <template #footer-actions>
      <div class="d-flex gap-2">
        <!-- Not Duplicate -->
        <button
          class="btn btn-ghost-secondary"
          :disabled="store.submitting"
          @click="onNotDuplicate"
        >
          <i class="icon ti ti-x me-1"></i>Not Duplicate
        </button>

        <!-- Merge -->
        <button
          v-if="canMerge"
          class="btn btn-primary"
          :disabled="!selectedTarget || store.submitting"
          @click="onMerge"
        >
          <span v-if="store.submitting" class="spinner-border spinner-border-sm me-2" role="status"></span>
          <i v-else class="icon ti ti-git-merge me-1"></i>
          Merge Patients
        </button>
        <span v-else class="text-secondary small align-self-center">
          <i class="icon ti ti-lock me-1"></i>Admin role required to merge
        </span>
      </div>
    </template>
  </AppModal>

  <!-- Not Duplicate confirmation modal -->
  <AppModal v-model="showNotDupConfirm" id="not-dup-confirm-modal" title="Confirm Not Duplicate" size="sm">
    <p>Mark this pair as <strong>not duplicate</strong>? They will not be flagged again.</p>
    <div class="mt-2">
      <label class="form-label">Reason (optional)</label>
      <input type="text" class="form-control" v-model="notDupReason"
             placeholder="e.g. Different people with same name" />
    </div>
    <template #footer-actions>
      <button
        class="btn btn-primary"
        :disabled="store.submitting"
        @click="confirmNotDuplicate"
      >
        <span v-if="store.submitting" class="spinner-border spinner-border-sm me-2" role="status"></span>
        Confirm
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { usePatientDuplicatesStore } from '@/stores/patientDuplicates'
import { parseReasons } from '@/lib/matchReasons'
import { useAuthStore } from '@/stores/auth'
import AppModal from '@/components/ui/AppModal.vue'
import { formatPhone } from '@/lib/formatPhone'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  candidate:  { type: Object,  default: null },
})

const emit = defineEmits(['update:modelValue', 'resolved'])

const store = usePatientDuplicatesStore()
const auth  = useAuthStore()

const show = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v),
})

// ── State ─────────────────────────────────────────────────────────────────────
const loading       = ref(false)
const loadError     = ref('')
const patientA      = ref(null)
const patientB      = ref(null)
const countsA       = ref(emptyCounts())
const countsB       = ref(emptyCounts())
const selectedTarget = ref(null)
const mergeReason   = ref('')
const showNotDupConfirm = ref(false)
const notDupReason  = ref('')

const ROLE_HIERARCHY = ['staff', 'dentist', 'admin', 'owner']
const canMerge = computed(() => {
  const userRole = auth.user?.role?.toLowerCase()
  return ROLE_HIERARCHY.indexOf(userRole) >= ROLE_HIERARCHY.indexOf('admin')
})

const comparisonFields = [
  { key: 'fullName',     label: 'Name' },
  { key: 'dateOfBirth',  label: 'Date of birth' },
  { key: 'gender',       label: 'Gender' },
  { key: 'phone',        label: 'Mobile' },
  { key: 'email',        label: 'Email' },
  { key: 'address',      label: 'Address' },
  { key: 'createdAt',    label: 'Created' },
]

const recordTypes = [
  { key: 'appointments',     label: 'Appointments' },
  { key: 'treatmentRecords', label: 'Treatment records' },
  { key: 'attachments',      label: 'Attachments' },
  { key: 'notes',            label: 'Notes' },
  { key: 'invoices',         label: 'Invoices' },
  { key: 'consentForms',     label: 'Consent forms' },
]

const hasMedicalConflict = computed(() => countsA.value.medicalHistory && countsB.value.medicalHistory)

const totalRecordsToMove = computed(() => {
  const source = selectedTarget.value === 'A' ? countsB.value : countsA.value
  return source.appointments + source.treatmentRecords + source.attachments +
         source.notes + source.invoices + source.consentForms
})

// ── Load data when candidate changes ──────────────────────────────────────────
watch(() => props.candidate, async (c) => {
  if (!c) return
  selectedTarget.value = null
  mergeReason.value    = ''
  loading.value        = true
  loadError.value      = ''
  patientA.value       = null
  patientB.value       = null
  countsA.value        = emptyCounts()
  countsB.value        = emptyCounts()

  try {
    const [a, b, cA, cB] = await Promise.all([
      store.fetchPatientDetail(c.sourcePatient.id),
      store.fetchPatientDetail(c.matchedPatient.id),
      store.fetchRelatedCounts(c.sourcePatient.id),
      store.fetchRelatedCounts(c.matchedPatient.id),
    ])
    patientA.value = a
    patientB.value = b
    countsA.value  = cA
    countsB.value  = cB
  } catch (e) {
    loadError.value = e.message
  } finally {
    loading.value = false
  }
}, { immediate: true })

// ── Actions ───────────────────────────────────────────────────────────────────
function onNotDuplicate() {
  notDupReason.value = ''
  showNotDupConfirm.value = true
}

async function confirmNotDuplicate() {
  try {
    await store.markNotDuplicate(props.candidate.id, notDupReason.value || null)
    showNotDupConfirm.value = false
    show.value = false
    emit('resolved', { action: 'not_duplicate', candidateId: props.candidate.id })
  } catch (e) {
    loadError.value = e.message
  }
}

async function onMerge() {
  if (!selectedTarget.value) return

  const targetId = selectedTarget.value === 'A'
    ? props.candidate.sourcePatient.id
    : props.candidate.matchedPatient.id
  const sourceId = selectedTarget.value === 'A'
    ? props.candidate.matchedPatient.id
    : props.candidate.sourcePatient.id

  try {
    await store.mergePatients({
      candidateId: props.candidate.id,
      targetPatientId: targetId,
      sourcePatientId: sourceId,
      mergeReason: mergeReason.value || null,
    })
    show.value = false
    emit('resolved', { action: 'merged', candidateId: props.candidate.id })
  } catch (e) {
    loadError.value = e.message
  }
}

// ── Helpers ───────────────────────────────────────────────────────────────────
function emptyCounts() {
  return {
    medicalHistory: false, dentalHistory: false,
    appointments: 0, treatmentRecords: 0, attachments: 0,
    notes: 0, invoices: 0, consentForms: 0,
  }
}

function fullName(p) {
  if (!p) return '—'
  return [p.firstName, p.middleName, p.lastName, p.suffix].filter(Boolean).join(' ')
}

function displayValue(patient, key) {
  if (!patient) return '—'
  if (key === 'fullName') return fullName(patient)
  if (key === 'dateOfBirth') return formatDob(patient.dateOfBirth)
  if (key === 'createdAt') return formatDate(patient.createdAt)
  if (key === 'gender') return patient.gender ?? '—'
  if (key === 'phone') return formatPhone(patient.phone)
  return patient[key] ?? '—'
}

function isDifferent(key) {
  if (!patientA.value || !patientB.value) return false
  return displayValue(patientA.value, key) !== displayValue(patientB.value, key)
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
</script>
