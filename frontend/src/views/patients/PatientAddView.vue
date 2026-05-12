<template>
  <PageHeader :title="PAGE_TITLES[step]">
    <template #pretitle>
      <RouterLink :to="isResolveFlow ? { name: 'appointments' } : { name: 'patients' }"
                  class="text-decoration-none text-secondary">
        <i class="icon ti ti-arrow-left me-1"></i>{{ isResolveFlow ? 'Appointments' : 'Patients' }}
      </RouterLink>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Step indicator -->
      <div class="card mb-4">
        <div class="card-body py-3">
          <ul class="steps my-2">
            <template v-for="s in STEPS" :key="s.id">
              <!-- Active step -->
              <a v-if="step === s.id"
                 href="#" class="step-item active"
                 @click.prevent>
                {{ s.label }}
              </a>
              <!-- Navigable step -->
              <a v-else-if="canNavigateTo(s.id)"
                 href="#" class="step-item"
                 :class="{
                   'step-done': stepStatus(s.id) === 'done',
                   'text-warning': stepStatus(s.id) === 'skipped',
                 }"
                 @click.prevent="goToStep(s.id)">
                {{ s.label }}
              </a>
              <!-- Locked step -->
              <a v-else
                 href="#" class="step-item step-item-locked"
                 aria-disabled="true"
                 @click.prevent>
                {{ s.label }}
              </a>
            </template>
          </ul>
        </div>
      </div>

      <!-- Resolve appointment context banner -->
      <div v-if="isResolveFlow" class="alert alert-info mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
        <div>
          Creating a new patient to resolve an unverified appointment.
          The patient will be automatically linked to the appointment after saving.
        </div>
      </div>

      <!-- Draft restored banner -->
      <div v-if="draftRestored" class="alert alert-info alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-device-floppy"></i></div>
        <div>
          A previous draft was restored. You can continue where you left off, or
          <a href="#" class="alert-link" @click.prevent="discardDraft">discard it and start fresh</a>.
        </div>
        <a class="btn-close" @click="dismissDraftBanner" aria-label="close"></a>
      </div>

      <!-- Error -->
      <div v-if="saveError" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ saveError }}</div>
        <a class="btn-close" @click="saveError = ''" aria-label="close"></a>
      </div>

      <!-- ── Step 1: Patient information ──────────────────────────────── -->
      <form v-if="step === 1" id="patient-form" @submit.prevent="onStep1Next" novalidate>
        <PatientInfoFields
          :form="form" :v="v"
          :phone-input="phoneInput"
          :office-phone-input="officePhoneInput"
          :ec-phone-input="ecPhoneInput"
          :ref-phone-input="refPhoneInput"
          :phone-placeholder="phonePlaceholder"
          :email-placeholder="emailPlaceholder"
          @update:photo-file="onPhotoFileChange"
        />

        <!-- Duplicate warning -->
        <div v-if="duplicates.length > 0 && !duplicateAccepted" class="alert alert-warning mb-4" role="alert">
          <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
          <div>
            <h4 class="alert-heading">Possible duplicate patient{{ duplicates.length > 1 ? 's' : '' }} found</h4>
            <div class="table-responsive mt-2">
              <table class="table table-sm table-vcenter mb-0">
                <thead>
                  <tr>
                    <th>Name</th>
                    <th>Date of birth</th>
                    <th>Phone</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="d in duplicates" :key="d.id">
                    <td class="fw-medium">{{ d.firstName }} {{ d.lastName }}</td>
                    <td>{{ d.dateOfBirth ? new Date(d.dateOfBirth + 'T00:00:00').toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' }) : '—' }}</td>
                    <td>{{ formatPhone(d.phone) }}</td>
                    <td><span class="badge" :class="d.status === 'ACTIVE' ? 'bg-success-lt' : 'bg-secondary-lt'">{{ d.status }}</span></td>
                  </tr>
                </tbody>
              </table>
            </div>
            <div class="mt-3">
              <button type="button" class="btn btn-warning btn-sm" @click="acceptDuplicateWarning">
                <i class="icon ti ti-check me-1"></i>Not a Duplicate — Continue
              </button>
            </div>
          </div>
        </div>

        <div class="d-flex justify-content-end mt-3 gap-2">
          <RouterLink :to="isResolveFlow ? { name: 'appointments' } : { name: 'patients' }"
                      class="btn btn-ghost-secondary">Cancel</RouterLink>
          <button type="submit" class="btn btn-primary" :disabled="!isStep1Valid || checkingDuplicates">
            <span v-if="checkingDuplicates" class="spinner-border spinner-border-sm me-2" role="status"></span>
            <i v-else class="icon ti ti-arrow-right me-1"></i>
            Next: Medical History
          </button>
        </div>
      </form>

      <!-- ── Step 2: Medical history ──────────────────────────────────── -->
      <template v-if="step === 2">
        <div class="card mb-4">
          <div class="card-header">
            <h3 class="card-title">Medical History</h3>
          </div>
          <div class="card-body">
            <MedicalHistoryFields ref="medicalHistoryFieldsRef" :mh="mh" :phone-placeholder="phonePlaceholder" />
          </div>
        </div>
        <div class="d-flex mt-3 gap-2">
          <button type="button" class="btn btn-ghost-secondary me-auto" @click="goToStep(1)">
            <i class="icon ti ti-arrow-left me-1"></i> Back
          </button>
          <button type="button" class="btn btn-primary"
                  :disabled="!medicalHistoryFieldsRef?.isValid"
                  @click="onStep2Next">
            <i class="icon ti ti-arrow-right me-1"></i>
            Next: Dental History
          </button>
        </div>
      </template>

      <!-- ── Step 3: Dental history ────────────────────────────────────── -->
      <template v-if="step === 3">
        <div class="card mb-4">
          <div class="card-header">
            <h3 class="card-title">Dental History</h3>
            <div class="card-options"><span class="text-secondary small">Optional</span></div>
          </div>
          <div class="card-body">
            <DentalHistoryFields :dh="dh" />
          </div>
        </div>
        <div class="d-flex mt-3 gap-2">
          <button type="button" class="btn btn-ghost-secondary me-auto" @click="goToStep(2)">
            <i class="icon ti ti-arrow-left me-1"></i> Back
          </button>
          <button type="button" class="btn btn-ghost-secondary" @click="skipStep3">
            Skip
          </button>
          <button type="button" class="btn btn-primary" @click="onStep3Next">
            <i class="icon ti ti-arrow-right me-1"></i>
            Next: Consent
          </button>
        </div>
      </template>

      <!-- ── Step 4: Informed consent ──────────────────────────────────── -->
      <template v-if="step === 4">
        <!-- Privacy / DPA consent -->
        <div class="card mb-4">
          <div class="card-header">
            <h3 class="card-title">Data Privacy Consent</h3>
            <div class="card-options"><span class="badge bg-blue-lt">RA 10173</span></div>
          </div>
          <div class="card-body">
            <PrivacyConsentFields
              :date-of-birth="form.dateOfBirth"
              :initial-consent-data="privacyConsentData"
              @update:valid="v => privacyConsentValid = v"
              @update:consent-data="d => privacyConsentData = d"
            />
          </div>
        </div>

        <!-- Clinical informed consent -->
        <div class="card mb-4">
          <div class="card-header">
            <h3 class="card-title">Informed Consent</h3>
          </div>
          <div class="card-body">
            <InformedConsentFields
              ref="consentFieldsRef"
              :patient-id="null"
              :saving="false"
              @sign="onConsentCollect"
            />
          </div>
        </div>
        <div class="d-flex mt-3 gap-2">
          <button type="button" class="btn btn-ghost-secondary me-auto" @click="goToStep(3)">
            <i class="icon ti ti-arrow-left me-1"></i> Back
          </button>
          <button type="button" class="btn btn-primary"
                  :disabled="!consentFieldsRef?.isFormValid || !privacyConsentValid"
                  @click="onStep4Next">
            <i class="icon ti ti-arrow-right me-1"></i>
            Next: Dental Chart
          </button>
        </div>
      </template>

      <!-- ── Step 5: Dental chart ───────────────────────────────────────── -->
      <template v-if="step === 5">
        <div class="card mb-4">
          <div class="card-header">
            <h3 class="card-title">Dental Chart</h3>
            <div class="card-options"><span class="text-secondary small">Optional</span></div>
          </div>
          <div class="card-body">
            <DentalChartFields :chart="chart" :notes="chartNotes" @update:notes="v => chartNotes = v" />
          </div>
        </div>
        <div class="d-flex mt-3 gap-2">
          <button type="button" class="btn btn-ghost-secondary me-auto" @click="goToStep(4)">
            <i class="icon ti ti-arrow-left me-1"></i> Back
          </button>
          <button type="button" class="btn btn-ghost-secondary" @click="skipToSummary">
            Skip to Summary
          </button>
          <button type="button" class="btn btn-primary" @click="onStep5Next">
            <i class="icon ti ti-arrow-right me-1"></i>
            Next: Summary
          </button>
        </div>
      </template>

      <!-- ── Step 6: Summary ────────────────────────────────────────────── -->
      <template v-if="step === 6">
        <div class="card mb-4">
          <div class="card-header">
            <h3 class="card-title">
              <template v-if="createdId">Patient Added</template>
              <template v-else>Review &amp; Save</template>
            </h3>
          </div>
          <div class="card-body">
            <p v-if="!createdId" class="text-secondary mb-4">
              Review what you've filled in. Click <strong>Save Patient</strong> to create the record,
              or go back to complete any section first.
            </p>
            <p v-else class="text-secondary mb-4">
              The patient record has been created. You can go back to fill in any skipped sections,
              or finish and edit later from the patient profile.
            </p>

            <div class="list-group list-group-flush">
              <div v-for="s in SUMMARY_STEPS" :key="s.id"
                   class="list-group-item d-flex align-items-center gap-3 px-0">
                <span v-if="stepStatus(s.id) === 'done'"
                      class="avatar avatar-sm bg-success-lt text-success rounded">
                  <i class="icon ti ti-check"></i>
                </span>
                <span v-else
                      class="avatar avatar-sm bg-warning-lt text-warning rounded">
                  <i class="icon ti ti-clock"></i>
                </span>
                <div class="flex-fill">
                  <div class="fw-medium">{{ s.label }}</div>
                  <div class="text-secondary small">
                    {{ stepStatus(s.id) === 'done' ? s.doneText : s.skippedText }}
                  </div>
                </div>
                <a v-if="stepStatus(s.id) !== 'done' && !createdId"
                   href="#"
                   class="btn btn-sm btn-ghost-secondary"
                   @click.prevent="goToStep(s.id)">
                  Fill in
                </a>
              </div>
            </div>
          </div>
        </div>

        <div class="d-flex mt-3 gap-2">
          <!-- Before save -->
          <template v-if="!createdId">
            <button type="button" class="btn btn-ghost-secondary me-auto" @click="goToStep(5)">
              <i class="icon ti ti-arrow-left me-1"></i> Back
            </button>
            <button type="button" class="btn btn-primary"
                    :disabled="saving" @click="commitAll">
              <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
              <i v-else class="icon ti ti-device-floppy me-1"></i>
              Save Patient
            </button>
          </template>
          <!-- After save -->
          <template v-else>
            <RouterLink :to="isResolveFlow ? { name: 'appointments' } : { name: 'patients' }"
                        class="btn btn-ghost-secondary me-auto">
              {{ isResolveFlow ? 'Back to appointments' : 'Back to patients' }}
            </RouterLink>
            <RouterLink :to="{ name: 'patient-edit', params: { id: createdId }, query: { name: [form.firstName, form.lastName].filter(Boolean).join(' ') } }"
                        class="btn btn-primary">
              <i class="icon ti ti-user me-1"></i>
              View Patient
            </RouterLink>
          </template>
        </div>
      </template>

    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, watch } from 'vue'
import { RouterLink, useRouter, useRoute } from 'vue-router'
import PageHeader from '@/components/ui/PageHeader.vue'
import PatientInfoFields from '@/components/patients/PatientInfoFields.vue'
import MedicalHistoryFields from '@/components/patients/MedicalHistoryFields.vue'
import DentalHistoryFields from '@/components/patients/DentalHistoryFields.vue'
import DentalChartFields from '@/components/patients/DentalChartFields.vue'
import InformedConsentFields from '@/components/patients/InformedConsentFields.vue'
import PrivacyConsentFields from '@/components/patients/PrivacyConsentFields.vue'
import { usePatientForm } from '@/composables/usePatientForm'
import { useAppointmentsStore } from '@/stores/appointments'
import { usePatientsStore } from '@/stores/patients'
import { usePrivacyStore } from '@/stores/privacy'
import { useWizardDraft, hasDraft, readDraft, restoreDraft, clearDraft } from '@/composables/useWizardDraft'
import { useUnsavedGuard } from '@/composables/useUnsavedGuard'
import { useFileUpload } from '@/composables/useFileUpload'
import { log } from '@/lib/logger'
import { gql } from '@/lib/gqlClient'
import { formatPhone } from '@/lib/formatPhone'

const phonePlaceholder = import.meta.env.VITE_PHONE_PLACEHOLDER || '0900 000 0000'
const emailPlaceholder = import.meta.env.VITE_EMAIL_PLACEHOLDER || 'you@example.com'

const router = useRouter()
const route  = useRoute()
const patientsStore = usePatientsStore()

// ── Appointment resolution context ────────────────────────────────────────────
const resolveAppointmentId = route.query.resolveAppointmentId ?? null
const isResolveFlow        = !!resolveAppointmentId

const PAGE_TITLES = {
  1: 'New Patient',
  2: 'Medical History',
  3: 'Dental History',
  4: 'Consent',
  5: 'Dental Chart',
  6: 'Summary',
}

const STEPS = [
  { id: 1, label: 'Patient Information' },
  { id: 2, label: 'Medical History'     },
  { id: 3, label: 'Dental History'      },
  { id: 4, label: 'Consent'             },
  { id: 5, label: 'Dental Chart'        },
  { id: 6, label: 'Summary'             },
]

const SUMMARY_STEPS = [
  {
    id: 1, label: 'Patient Information',
    doneText:    'Basic information recorded.',
    skippedText: '',
  },
  {
    id: 2, label: 'Medical History',
    doneText:    'Medical history recorded.',
    skippedText: 'Required. Please go back and complete this step.',
  },
  {
    id: 3, label: 'Dental History',
    doneText:    'Dental history recorded.',
    skippedText: 'Skipped. Can be completed from the patient profile.',
  },
  {
    id: 4, label: 'Consent',
    doneText:    'Privacy and clinical consent collected.',
    skippedText: 'Required. Please go back and complete this step.',
  },
  {
    id: 5, label: 'Dental Chart',
    doneText:    'Dental chart filled in — will be saved with the patient record.',
    skippedText: 'Skipped. Can be completed from the patient profile.',
  },
]

// ── State ─────────────────────────────────────────────────────────────────────
const step      = ref(1)
const createdId = ref(null)
const saving    = ref(false)
const consentFieldsRef = ref(null)
const medicalHistoryFieldsRef = ref(null)

// Privacy consent state
const privacyStore = usePrivacyStore()
const privacyConsentValid = ref(false)
const privacyConsentData  = ref(null)

// Completion flags — set based on actual content, not just button clicks
const step1Done     = ref(false)
const mhFilled      = ref(false)
const dhFilled      = ref(false)
const consentFilled = ref(false)
const chartFilled   = ref(false)

// Locally collected consent payload — saved at Step 6
const pendingConsent = ref(null)

// Duplicate detection state
const duplicates        = ref([])
const duplicateChecked  = ref(false)
const duplicateAccepted = ref(false)
const checkingDuplicates = ref(false)

// Draft restoration banner
const draftRestored = ref(false)

// Patient photo (held in memory until save)
const pendingPhotoFile = ref(null)

function onPhotoFileChange(file) {
  pendingPhotoFile.value = file
}

const {
  form, mh, dh, chart, chartNotes, v,
  savingMh, saveError,
  phoneInput, officePhoneInput, ecPhoneInput, refPhoneInput,
  validateStep1, commitWizard, validate: validateForm,
} = usePatientForm()

// ── Draft persistence ─────────────────────────────────────────────────────────
const phoneInputs = {
  phone:       phoneInput,
  officePhone: officePhoneInput,
  ecPhone:     ecPhoneInput,
  refPhone:    refPhoneInput,
}

function getStepFlags() {
  return {
    step:           step.value,
    step1Done:      step1Done.value,
    mhFilled:       mhFilled.value,
    dhFilled:       dhFilled.value,
    consentFilled:  consentFilled.value,
    chartFilled:    chartFilled.value,
  }
}

useWizardDraft(form, mh, dh, chart, chartNotes, phoneInputs, getStepFlags, {
  privacyConsentData: privacyConsentData,
})

// ── Unsaved changes guard ─────────────────────────────────────────────────────
const formHasContent = computed(() =>
  !!form.firstName.trim() ||
  !!form.lastName.trim() ||
  !!form.dateOfBirth ||
  !!form.gender ||
  mhHasContent.value ||
  dhHasContent.value ||
  chartHasContent.value
)

const { markClean } = useUnsavedGuard(() => {
  // Don't warn if nothing was entered or if already saved
  if (createdId.value) return false
  return formHasContent.value
})

// ── Prefill from query params (resolve unverified flow) ───────────────────────
onMounted(() => {
  const prefillName  = route.query.prefillFirstName
  const prefillPhone = route.query.prefillPhone

  // If this is a resolve flow with prefill data, skip draft restoration
  if (prefillName || prefillPhone) {
    clearDraft()
    if (prefillName) {
      const parts = prefillName.trim().split(/\s+/)
      if (parts.length >= 2) {
        form.firstName = parts[0]
        form.lastName  = parts.slice(1).join(' ')
      } else {
        form.firstName = prefillName.trim()
      }
    }
    if (prefillPhone) {
      phoneInput.setValue(prefillPhone)
    }
    return
  }

  // Try to restore a draft from a previous session
  if (hasDraft()) {
    const draft = readDraft()
    if (draft) {
      const restored = restoreDraft(draft, form, mh, dh, chart, chartNotes, phoneInputs)
      const flags = restored?.stepFlags ?? restored
      if (flags) {
        step.value          = flags.step ?? 1
        step1Done.value     = flags.step1Done ?? false
        mhFilled.value      = flags.mhFilled ?? false
        dhFilled.value      = flags.dhFilled ?? false
        consentFilled.value = flags.consentFilled ?? false
        chartFilled.value   = flags.chartFilled ?? false
      }
      // Restore privacy consent selections (checkboxes, purpose IDs)
      if (restored?.privacyConsent) {
        privacyConsentData.value = restored.privacyConsent
        privacyConsentValid.value = true
      }
      draftRestored.value = true
      log('info', 'draft.restored', { ageMs: Date.now() - draft.savedAt, step: flags?.step ?? 1 })
    }
  }
})

// ── Content detection ─────────────────────────────────────────────────────────
// Reset duplicate check when key fields change
watch(
  () => [form.firstName, form.lastName, form.dateOfBirth],
  () => {
    if (duplicateChecked.value) {
      duplicateChecked.value  = false
      duplicateAccepted.value = false
      duplicates.value        = []
    }
  }
)

// Returns true if the user has entered anything meaningful in medical history
const mhHasContent = computed(() =>
  mh.inGoodHealth !== null ||
  mh.underMedicalTreatment !== null ||
  mh.hasSeriousIllness !== null ||
  mh.hasBeenHospitalized !== null ||
  mh.takingMedications !== null ||
  mh.usesTobacco !== null ||
  mh.usesDrugsAlcohol !== null ||
  mh.conditions.length > 0 ||
  !!mh.physicianName.trim() ||
  !!mh.allergiesOther.trim() ||
  !!mh.bloodType.trim() ||
  !!mh.bloodPressure.trim()
)

const dhHasContent = computed(() =>
  !!dh.previousDentist.trim() ||
  !!dh.consultationReason.trim() ||
  !!dh.brushingFrequency.trim() ||
  dh.receivedFluorides !== null ||
  dh.firstDentalVisit !== null ||
  dh.hadBadExperience !== null ||
  !!dh.dentalVisitFrequency ||
  !!dh.snackingFrequency ||
  dh.habits.length > 0
)

const chartHasContent = computed(() => {
  return Object.keys(chart).length > 0 || !!chartNotes.value?.trim()
})

// ── Step status ───────────────────────────────────────────────────────────────
function stepStatus(id) {
  if (id === 1) return step1Done.value     ? 'done' : (step.value === 1 ? 'active' : 'pending')
  if (id === 2) return mhFilled.value      ? 'done' : (step.value === 2 ? 'active' : 'pending')
  if (id === 3) return dhFilled.value      ? 'done' : (step.value > 3 ? 'skipped' : (step.value === 3 ? 'active' : 'pending'))
  if (id === 4) return consentFilled.value ? 'done' : (step.value === 4 ? 'active' : 'pending')
  if (id === 5) return chartFilled.value   ? 'done' : (step.value > 5 ? 'skipped' : 'pending')
  if (id === 6) return step.value === 6    ? 'active' : 'pending'
  return 'pending'
}

// ── Step navigation guard ─────────────────────────────────────────────────────
// Determines whether the user can click a step in the indicator bar.
// Rules:
//   - Can always go back to a completed or skipped step
//   - Can go to the current step (no-op)
//   - Cannot jump ahead past an incomplete required step
//   - Summary (6) requires all required steps complete

const allRequiredDone = computed(() =>
  step1Done.value && mhFilled.value && consentFilled.value
)

/**
 * Returns true if the user is allowed to navigate to the given step
 * via the step indicator bar.
 */
function canNavigateTo(target) {
  // Current step — always allowed (no-op)
  if (target === step.value) return true

  // Going backward — allowed if the target step was already reached
  if (target < step.value) return true

  // Summary — only when all required steps are complete
  if (target === 6) return allRequiredDone.value

  // Going forward — check that every required step before the target is done.
  // Required steps: 1, 2, 4. Optional steps: 3, 5.
  if (target >= 2 && !step1Done.value) return false
  if (target >= 3 && !mhFilled.value)  return false
  // Step 3 (dental history) is optional — never blocks forward navigation
  if (target >= 5 && !consentFilled.value) return false
  // Step 5 (dental chart) is optional — never blocks forward navigation

  return true
}

// ── Helpers ───────────────────────────────────────────────────────────────────
function scrollTop() { window.scrollTo({ top: 0, behavior: 'smooth' }) }
function goToStep(n) { step.value = n; scrollTop() }

// ── Step readiness (computed, no side effects) ────────────────────────────────
// Controls button disabled state. Separate from validateStep1() which
// sets error messages — this is purely reactive UI gating.

/**
 * True when all Step 1 required fields have non-empty values.
 * Does NOT set validation error messages — that's validateStep1()'s job.
 */
const isStep1Valid = computed(() => {
  const hasFirstName = !!form.firstName?.trim()
  const hasLastName  = !!form.lastName?.trim()
  const hasDob       = !!form.dateOfBirth
  const hasGender    = !!form.gender
  return hasFirstName && hasLastName && hasDob && hasGender
})

// ── Step 1 ────────────────────────────────────────────────────────────────────
async function onStep1Next() {
  if (!validateStep1()) return

  // Run duplicate check on first advancement (or if name/DOB changed)
  if (!duplicateChecked.value || !duplicateAccepted.value) {
    checkingDuplicates.value = true
    try {
      const candidates = await patientsStore.checkDuplicates({
        firstName:   form.firstName,
        lastName:    form.lastName,
        dateOfBirth: form.dateOfBirth || null,
        phone:       phoneInput.payload.value || null,
      })
      duplicates.value       = candidates
      duplicateChecked.value = true
      log('info', 'duplicate.check', { count: candidates.length })

      if (candidates.length > 0 && !duplicateAccepted.value) {
        log('info', 'duplicate.warning_shown', { count: candidates.length })
        // Don't advance — show the warning. User must acknowledge.
        checkingDuplicates.value = false
        return
      }
    } catch {
      // Non-fatal — proceed if check fails
    } finally {
      checkingDuplicates.value = false
    }
  }

  step1Done.value = true
  goToStep(2)
}

function acceptDuplicateWarning() {
  duplicateAccepted.value = true
  step1Done.value = true
  log('info', 'duplicate.accepted', { count: duplicates.value.length })
  goToStep(2)
}

function dismissDraftBanner() {
  draftRestored.value = false
}

function discardDraft() {
  log('info', 'draft.discarded')
  clearDraft()
  // Reload the page to get a fresh wizard
  window.location.reload()
}

// ── Step 2 — required, mark done after validation passes ─────────────────────
function onStep2Next() {
  if (!medicalHistoryFieldsRef.value?.validate()) return
  mhFilled.value = true
  goToStep(3)
}

// ── Step 3 — optional, mark done only if content was entered ─────────────────
function onStep3Next() {
  dhFilled.value = dhHasContent.value
  goToStep(4)
}

function skipStep3() {
  dhFilled.value = false
  goToStep(4)
}

// ── Step 4 — consent collected via @sign event ────────────────────────────────
function onConsentCollect({ templateId, signatures }) {
  if (signatures?.length) {
    pendingConsent.value = { templateId, signatures }
    consentFilled.value  = true
  }
  goToStep(5)
}
function onStep4Next() {
  // Validate all fields and signatures before proceeding
  if (!consentFieldsRef.value?.validate()) return
  // Collect consent data directly and advance
  const payload = consentFieldsRef.value.collectAll()
  if (payload.signatures?.length) {
    pendingConsent.value = payload
    consentFilled.value  = true
  }
  goToStep(5)
}

// ── Step 5 — mark done only if chart has content ─────────────────────────────
function onStep5Next() {
  chartFilled.value = chartHasContent.value
  goToStep(6)
}

// ── Skip to summary (from optional steps) ─────────────────────────────────────
function skipToSummary() {
  if (!dhFilled.value) dhFilled.value = dhHasContent.value
  chartFilled.value = chartHasContent.value
  goToStep(6)
}

// ── Step 6: commit everything at once ─────────────────────────────────────────
const UPSERT_MH = `
  mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
    upsertMedicalHistory(patientId: $patientId, input: $input) { patientId }
  }
`
const UPSERT_DH = `
  mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
    upsertDentalHistory(patientId: $patientId, input: $input) { patientId }
  }
`
const SIGN_CONSENT = `
  mutation SignConsent($input: SignConsentInput!) {
    signConsent(input: $input) { id }
  }
`
const UPSERT_CHART = `
  mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
    upsertDentalChart(patientId: $patientId, input: $input) { patientId }
  }
`
const SET_PATIENT_PHOTO = `
  mutation SetPatientPhoto($patientId: UUID!, $key: String!) {
    setPatientPhoto(patientId: $patientId, key: $key)
  }
`

async function commitAll() {
  saving.value    = true
  saveError.value = ''

  // Generate a correlation ID for this save session
  const correlationId = crypto.randomUUID()
  const startTime = Date.now()

  // Determine which sections will be saved
  const plannedSections = ['Patient record']
  if (mhFilled.value)                              plannedSections.push('Medical history')
  if (dhFilled.value)                               plannedSections.push('Dental history')
  if (consentFilled.value && pendingConsent.value)  plannedSections.push('Informed consent')
  if (privacyConsentData.value)                     plannedSections.push('Privacy consent')
  if (chartFilled.value)                            plannedSections.push('Dental chart')
  if (pendingPhotoFile.value)                       plannedSections.push('Patient photo')
  if (resolveAppointmentId)                         plannedSections.push('Appointment link')

  log('info', 'patient.save.start', { correlationId, sections: plannedSections })

  // ── Re-validate Step 1 before final commit ──────────────────────────────────
  // The user may have navigated back and cleared required fields.
  if (!validateForm()) {
    saving.value = false
    saveError.value = 'Patient information is incomplete. Please go back to Step 1 and fill in all required fields.'
    log('warn', 'patient.save.validation_failed', { correlationId, fields: Object.keys(v).filter(k => v[k]) })
    scrollTop()
    return
  }

  // Track what succeeded for partial-failure reporting
  let pid = null
  const saved   = []
  const failed  = []

  try {
    // 1. Create patient (critical — abort entirely if this fails)
    pid = await commitWizard({ includeMh: false, includeDh: false })
    if (!pid) return // commitWizard sets saveError internally
    saved.push('Patient record')

    // 2. Medical history (non-critical — continue on failure)
    if (mhFilled.value) {
      try {
        await gql(UPSERT_MH, { patientId: pid, input: buildMhInput() })
        saved.push('Medical history')
      } catch (e) {
        failed.push({ step: 'Medical history', error: e.message })
      }
    }

    // 3. Dental history (non-critical)
    if (dhFilled.value) {
      try {
        await gql(UPSERT_DH, { patientId: pid, input: buildDhInput() })
        saved.push('Dental history')
      } catch (e) {
        failed.push({ step: 'Dental history', error: e.message })
      }
    }

    // 4. Consent signatures (non-critical)
    if (consentFilled.value && pendingConsent.value) {
      try {
        await gql(SIGN_CONSENT, {
          input: {
            patientId:  pid,
            templateId: pendingConsent.value.templateId,
            signatures: pendingConsent.value.signatures,
          },
        })
        saved.push('Informed consent')
      } catch (e) {
        failed.push({ step: 'Informed consent', error: e.message })
      }
    }

    // 4b. Privacy notice acknowledgement + data processing consent (non-critical)
    if (privacyConsentData.value) {
      try {
        if (privacyConsentData.value.noticeAcknowledged && privacyConsentData.value.privacyNoticeId) {
          await privacyStore.acknowledgePrivacyNotice({
            patientId: pid,
            privacyNoticeId: privacyConsentData.value.privacyNoticeId,
          })
        }
        if (privacyConsentData.value.selectedPurposeIds?.length) {
          await privacyStore.grantConsent({
            patientId: pid,
            purposeIds: privacyConsentData.value.selectedPurposeIds,
            givenBy: privacyConsentData.value.givenBy,
            guardianName: privacyConsentData.value.guardianName,
            guardianRelationship: privacyConsentData.value.guardianRelationship,
          })
        }
        saved.push('Privacy consent')
      } catch (e) {
        failed.push({ step: 'Privacy consent', error: e.message })
      }
    }

    // 5. Dental chart (non-critical)
    if (chartFilled.value) {
      try {
        await gql(UPSERT_CHART, {
          patientId: pid,
          input: {
            chartData: JSON.stringify(chart),
            notes:     chartNotes.value || null,
          },
        })
        saved.push('Dental chart')
      } catch (e) {
        failed.push({ step: 'Dental chart', error: e.message })
      }
    }

    // 5b. Patient photo (non-critical — upload to patient-files bucket)
    if (pendingPhotoFile.value) {
      try {
        const uploader = useFileUpload()
        await uploader.upload(pendingPhotoFile.value, 'patient-avatar', pid)
        if (uploader.uploadedKey.value) {
          await gql(SET_PATIENT_PHOTO, { patientId: pid, key: uploader.uploadedKey.value })
          saved.push('Patient photo')
        } else if (uploader.error.value) {
          failed.push({ step: 'Patient photo', error: uploader.error.value })
        }
      } catch (e) {
        failed.push({ step: 'Patient photo', error: e.message })
      }
    }

    // 6. Link to appointment if resolving an unverified patient
    if (resolveAppointmentId) {
      try {
        const appointmentsStore = useAppointmentsStore()
        await appointmentsStore.resolveUnverifiedAppointment(resolveAppointmentId, {
          patientId:    pid,
          isNewPatient: true,
        })
        saved.push('Appointment link')
      } catch (e) {
        saveError.value = `Patient created, but failed to link to appointment: ${e.message}. You can link manually from the Appointments page.`
        createdId.value = pid
        clearDraft()
        markClean()
        log('error', 'patient.save.partial', { correlationId, patientId: pid, saved, failed: [{ step: 'Appointment link', error: e.message }], durationMs: Date.now() - startTime })
        scrollTop()
        return
      }
      clearDraft()
      markClean()
      log('info', 'patient.save.complete', { correlationId, patientId: pid, saved, durationMs: Date.now() - startTime })
      router.push({ name: 'appointments' })
      return
    }

    // ── Report partial failures ───────────────────────────────────────────────
    if (failed.length > 0) {
      const failedNames = failed.map(f => f.step).join(', ')
      saveError.value = `Patient created successfully, but the following could not be saved: ${failedNames}. You can complete these from the patient profile.`
      log('error', 'patient.save.partial', { correlationId, patientId: pid, saved, failed, durationMs: Date.now() - startTime })
    } else {
      log('info', 'patient.save.complete', { correlationId, patientId: pid, saved, durationMs: Date.now() - startTime })
    }

    createdId.value = pid
    clearDraft()
    markClean()
    scrollTop()
  } catch (e) {
    saveError.value = e.message
    // If patient was created but something else threw unexpectedly,
    // still record the ID so the user isn't stuck
    if (pid) {
      createdId.value = pid
      clearDraft()
      markClean()
    }
    log('error', 'patient.save.error', { correlationId, patientId: pid, error: e.message, saved, durationMs: Date.now() - startTime })
    scrollTop()
  } finally {
    saving.value = false
  }
}

// ── Build inputs ──────────────────────────────────────────────────────────────
function buildMhInput() {
  return {
    physicianName:           mh.physicianName.trim()      || null,
    physicianSpecialty:      mh.physicianSpecialty.trim() || null,
    physicianAddress:        mh.physicianAddress.trim()   || null,
    physicianContact:        mh.physicianContact.trim()   || null,
    inGoodHealth:            mh.inGoodHealth,
    healthCondition:         mh.healthCondition.trim()    || null,
    underMedicalTreatment:   mh.underMedicalTreatment,
    treatmentCondition:      mh.treatmentCondition.trim() || null,
    hasSeriousIllness:       mh.hasSeriousIllness,
    illnessDetails:          mh.illnessDetails.trim()     || null,
    hasBeenHospitalized:     mh.hasBeenHospitalized,
    hospitalizationDetails:  mh.hospitalizationDetails.trim() || null,
    takingMedications:       mh.takingMedications,
    medicationsList:         mh.medicationsList.trim()    || null,
    usesTobacco:             mh.usesTobacco,
    usesDrugsAlcohol:        mh.usesDrugsAlcohol,
    allergicLocalAnesthetic: mh.allergicLocalAnesthetic,
    allergicPenicillin:      mh.allergicPenicillin,
    allergicAntibiotics:     mh.allergicAntibiotics,
    allergicSulfaDrugs:      mh.allergicSulfaDrugs,
    allergicAspirin:         mh.allergicAspirin,
    allergicLatex:           mh.allergicLatex,
    allergiesOther:          mh.allergiesOther.trim()     || null,
    bleedingTime:            mh.bleedingTime.trim()       || null,
    bloodType:               mh.bloodType.trim()          || null,
    bloodPressure:           mh.bloodPressure.trim()      || null,
    isPregnant:              mh.isPregnant,
    isNursing:               mh.isNursing,
    onBirthControl:          mh.onBirthControl,
    conditions:              mh.conditions.length ? mh.conditions : [],
    conditionsOther:         mh.conditionsOther.trim()    || null,
    signatureData:           mh.signatureData             || null,
  }
}

function buildDhInput() {
  return {
    previousDentist:         dh.previousDentist.trim()       || null,
    lastVisit:               dh.lastVisit                    || null,
    consultationReason:      dh.consultationReason.trim()    || null,
    toothpasteBrand:         dh.toothpasteBrand.trim()       || null,
    brushingFrequency:       dh.brushingFrequency.trim()     || null,
    receivedFluorides:       dh.receivedFluorides,
    firstDentalVisit:        dh.firstDentalVisit,
    hadBadExperience:        dh.hadBadExperience,
    difficultyBrushingChild: dh.difficultyBrushingChild,
    familyMemberToothDecay:  dh.familyMemberToothDecay,
    dentalVisitFrequency:    dh.dentalVisitFrequency         || null,
    snackingFrequency:       dh.snackingFrequency            || null,
    mealsSnacksConsistOf:    dh.mealsSnacksConsistOf.trim()  || null,
    habits:                  dh.habits.length ? dh.habits : [],
    remarks:                 dh.remarks.trim()               || null,
  }
}
</script>

<style scoped>
/* Neutralise the border-left that _type.scss adds to .steps */
ul.steps {
  border-left: none;
  padding-left: 0;
  margin-bottom: 0;
}

/* Locked (unreachable) step indicator items */
.step-item-locked {
  opacity: 0.45;
  cursor: not-allowed;
  pointer-events: none;
}

/* Completed step — green dot */
.step-done::before {
  background: var(--tblr-success) !important;
}
</style>
