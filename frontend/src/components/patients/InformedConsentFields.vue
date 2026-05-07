<template>
  <div>
    <!-- Loading -->
    <div v-if="loadingTemplate" class="text-center text-secondary py-4">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading consent form…
    </div>

    <!-- No template -->
    <div v-else-if="!template" class="alert alert-warning" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
      No active consent template found. Please ask an administrator to configure one.
    </div>

    <template v-else>
      <!-- Header -->
      <div class="mb-4">
        <div class="d-flex align-items-center gap-2 mb-1">
          <div class="subheader">{{ template.title }}</div>
          <span class="badge bg-secondary-lt">v{{ template.version }}</span>
        </div>
        <div class="text-secondary small">
          Please read each section carefully. Enter your initials to acknowledge each statement,
          then sign at the bottom.
        </div>
      </div>

      <!-- All signed notice -->
      <div v-if="allSigned" class="alert alert-success mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-circle-check"></i></div>
        <div>
          <h4 class="alert-heading">Consent recorded</h4>
          <div class="alert-description">
            All sections have been initialled and signed. This record is permanent.
          </div>
        </div>
      </div>

      <!-- ── Initials sections (requires_initials = true) ──────────────── -->
      <div v-for="stmt in initialsStatements" :key="stmt.id" class="mb-3">
        <div class="card">
          <div v-if="isSigned(stmt.id)" class="card-status-start bg-success"></div>
          <div class="card-header">
            <h3 class="card-title">{{ stmt.title }}</h3>
            <div class="card-options">
              <span v-if="isSigned(stmt.id)" class="badge bg-success-lt">
                <i class="icon ti ti-check me-1"></i>Initialled
              </span>
              <span v-else-if="initialsValues[stmt.id]" class="badge bg-blue-lt">
                <i class="icon ti ti-pencil me-1"></i>Ready
              </span>
              <span v-else class="badge bg-warning-lt">Pending</span>
            </div>
          </div>
          <div class="card-body">
            <!-- Body -->
            <p class="text-secondary lh-lg mb-3">{{ stmt.body }}</p>

            <!-- Already initialled -->
            <template v-if="isSigned(stmt.id)">
              <label class="form-label">
                <i class="icon ti ti-writing me-1 text-success"></i>Initials on file
              </label>
              <input
                type="text"
                class="form-control"
                :value="getInitials(stmt.id)"
                readonly
                disabled
                style="max-width:120px;"
              />
              <div class="text-secondary small mt-1">
                {{ formatDate(getSignedAt(stmt.id)) }}
              </div>
            </template>

            <!-- Initials input -->
            <template v-else-if="!readonly">
              <label class="form-label required" :for="`initials-${stmt.id}`">Initials</label>
              <input
                type="text"
                class="form-control"
                :class="{ 'is-invalid': !initialsValues[stmt.id]?.trim() && (initialsTouched[stmt.id] || submitAttempted) }"
                :id="`initials-${stmt.id}`"
                v-model="initialsValues[stmt.id]"
                @blur="initialsTouched[stmt.id] = true"
                placeholder="e.g. JD"
                maxlength="10"
                style="max-width:120px;"
              />
              <div v-if="!initialsValues[stmt.id]?.trim() && (initialsTouched[stmt.id] || submitAttempted)"
                   class="invalid-feedback">
                Initials are required.
              </div>
            </template>
          </div>
        </div>
      </div>

      <!-- ── Preamble (no initials, no signature) ────────────────────── -->
      <div v-for="stmt in preambleStatements" :key="stmt.id" class="mb-3">
        <div class="alert alert-info" role="alert">
          <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
          <div class="fw-medium">{{ stmt.body }}</div>
        </div>
      </div>

      <!-- ── Closing paragraph + full signatures ───────────────────────── -->
      <div v-if="closingStatement" class="mb-3">
        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Declaration</h3>
          </div>
          <div class="card-body">
          <p class="text-secondary lh-lg mb-4">{{ closingStatement.body }}</p>

          <div class="d-flex flex-wrap gap-4">
            <!-- Patient signature -->
            <div>
              <div class="subheader mb-2">Patient / Parent / Guardian signature <span class="text-danger">*</span></div>
              <template v-if="getDrawnSig(closingStatement.id, 'patient')">
                <div class="border rounded p-2" style="width:400px;max-width:100%;aspect-ratio:2.5/1;display:flex;align-items:center;justify-content:center;">
                  <img :src="getDrawnSig(closingStatement.id, 'patient')"
                       alt="Patient signature" style="max-width:100%;max-height:100%;object-fit:contain;" />
                </div>
                <div class="text-secondary small mt-1">
                  {{ formatDate(getSignedAt(closingStatement.id, 'patient')) }}
                </div>
              </template>
              <template v-else-if="!readonly">
                <div class="signature mb-2" style="width:400px;max-width:100%;"
                     :class="{ 'border border-danger rounded': !padHasSig['patient'] && submitAttempted }">
                  <canvas :ref="el => canvasRefs['patient'] = el"
                          id="sig-canvas-patient"
                          class="signature-canvas"
                          style="width:400px;max-width:100%;aspect-ratio:2.5/1;"></canvas>
                </div>
                <div class="d-flex gap-2 align-items-center">
                  <button type="button" class="btn btn-sm btn-ghost-secondary"
                          @click="clearPad('patient')">
                    <i class="icon ti ti-eraser me-1"></i>Clear
                  </button>
                  <span v-if="padHasSig['patient']" class="badge bg-success-lt ms-1">
                    <i class="icon ti ti-check me-1"></i>Signed
                  </span>
                </div>
                <div v-if="!padHasSig['patient'] && submitAttempted"
                     class="text-danger small mt-1">
                  Patient signature is required.
                </div>
              </template>
            </div>

            <!-- Dentist signature -->
            <div>
              <div class="subheader mb-2">Dentist signature <span class="text-danger">*</span></div>
              <template v-if="getDrawnSig(closingStatement.id, 'dentist')">
                <div class="border rounded p-2" style="width:400px;max-width:100%;aspect-ratio:2.5/1;display:flex;align-items:center;justify-content:center;">
                  <img :src="getDrawnSig(closingStatement.id, 'dentist')"
                       alt="Dentist signature" style="max-width:100%;max-height:100%;object-fit:contain;" />
                </div>
                <div class="text-secondary small mt-1">
                  {{ formatDate(getSignedAt(closingStatement.id, 'dentist')) }}
                </div>
              </template>
              <template v-else-if="!readonly">
                <div class="signature mb-2" style="width:400px;max-width:100%;"
                     :class="{ 'border border-danger rounded': !padHasSig['dentist'] && submitAttempted }">
                  <canvas :ref="el => canvasRefs['dentist'] = el"
                          id="sig-canvas-dentist"
                          class="signature-canvas"
                          style="width:400px;max-width:100%;aspect-ratio:2.5/1;"></canvas>
                </div>
                <div class="d-flex gap-2 align-items-center">
                  <button type="button" class="btn btn-sm btn-ghost-secondary"
                          @click="clearPad('dentist')">
                    <i class="icon ti ti-eraser me-1"></i>Clear
                  </button>
                  <span v-if="padHasSig['dentist']" class="badge bg-success-lt ms-1">
                    <i class="icon ti ti-check me-1"></i>Signed
                  </span>
                </div>
                <div v-if="!padHasSig['dentist'] && submitAttempted"
                     class="text-danger small mt-1">
                  Dentist signature is required.
                </div>
              </template>
            </div>
          </div><!-- row -->
          </div><!-- card-body -->
        </div><!-- card -->
      </div><!-- mb-3 wrapper -->

      <!-- Submit button removed — now in parent card-footer -->
    </template>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import SignaturePad from 'signature_pad'
import { gql } from '@/lib/gqlClient'

const props = defineProps({
  patientId:     { type: String,  default: null  },
  readonly:      { type: Boolean, default: false },
  saving:        { type: Boolean, default: false },
  triggerReload: { type: Number,  default: 0     }, // increment to force reload
})

const emit = defineEmits(['sign'])

// ── GraphQL ───────────────────────────────────────────────────────────────────
const ACTIVE_CONSENT_QUERY = `
  query { activeConsentTemplate(branchId: null) {
    id version title
    statements { id sortOrder title body requiresInitials isClosing }
  }}`

const PATIENT_CONSENT_QUERY = `
  query PatientConsentSignatures($patientId: UUID!) {
    patientConsentSignatures(patientId: $patientId) {
      id statementId signerRole signedAt initialsText signatureData
    }
  }`

// ── State ─────────────────────────────────────────────────────────────────────
const template        = ref(null)
const loadingTemplate = ref(true)
const existingSigs    = ref([])
const initialsValues  = reactive({})  // stmtId → typed initials string
const initialsTouched = reactive({})  // stmtId → bool (blur tracking)
const padHasSig       = reactive({})  // 'patient'|'dentist' → bool
const submitAttempted = ref(false)

// ── Load ──────────────────────────────────────────────────────────────────────
onMounted(async () => {
  try {
    const data = await gql(ACTIVE_CONSENT_QUERY)
    template.value = data.activeConsentTemplate
    if (props.patientId && template.value) {
      const sigData = await gql(PATIENT_CONSENT_QUERY, { patientId: props.patientId })
      existingSigs.value = sigData.patientConsentSignatures ?? []
    }
  } catch (e) {
    console.error('Failed to load consent template', e)
  } finally {
    loadingTemplate.value = false
    await nextTick()
    initPads()
  }
})

onUnmounted(destroyPads)

watch(() => props.patientId, async (id) => {
  if (!id || !template.value) return
  try {
    const sigData = await gql(PATIENT_CONSENT_QUERY, { patientId: id })
    existingSigs.value = sigData.patientConsentSignatures ?? []
  } catch {}
})

// Reload when parent increments triggerReload (e.g. after successful sign)
watch(() => props.triggerReload, async (val) => {
  if (!val || !props.patientId) return
  try {
    const sigData = await gql(PATIENT_CONSENT_QUERY, { patientId: props.patientId })
    existingSigs.value = sigData.patientConsentSignatures ?? []
    await nextTick()
    for (const role of ['patient', 'dentist']) {
      if (closingStatement.value && isSigned(closingStatement.value.id, role)) {
        pads.value[role]?.clear()
        padHasSig[role] = false
      }
    }
  } catch (e) {
    console.error('triggerReload error', e)
  }
})

// ── Derived ───────────────────────────────────────────────────────────────────
const initialsStatements = computed(() =>
  template.value?.statements.filter(s => s.requiresInitials) ?? []
)
const preambleStatements = computed(() =>
  template.value?.statements.filter(s => !s.requiresInitials && !s.isClosing) ?? []
)
const closingStatement = computed(() =>
  template.value?.statements.find(s => s.isClosing) ?? null
)

function isSigned(stmtId, role = 'patient') {
  return existingSigs.value.some(s => s.statementId === stmtId && s.signerRole === role)
}
function getInitials(stmtId) {
  return existingSigs.value.find(s => s.statementId === stmtId)?.initialsText ?? ''
}
function getDrawnSig(stmtId, role) {
  return existingSigs.value.find(s => s.statementId === stmtId && s.signerRole === role)?.signatureData ?? ''
}
function getSignedAt(stmtId, role = 'patient') {
  return existingSigs.value.find(s => s.statementId === stmtId && s.signerRole === role)?.signedAt ?? ''
}

const closingSigned = computed(() => {
  if (!closingStatement.value) return false
  return isSigned(closingStatement.value.id, 'patient') &&
         isSigned(closingStatement.value.id, 'dentist')
})

const allSigned = computed(() => {
  if (!template.value) return false
  const initialsOk = initialsStatements.value.every(s => isSigned(s.id))
  return initialsOk && closingSigned.value
})

const canSubmit = computed(() => {
  // All unsigned initials sections must be filled before submitting
  const allInitialsFilled = initialsStatements.value
    .filter(s => !isSigned(s.id))
    .every(s => initialsValues[s.id]?.trim())
  // Both signature pads must be signed (unless already recorded)
  const patientSigOk = closingStatement.value
    ? (isSigned(closingStatement.value.id, 'patient') || !!padHasSig['patient'])
    : true
  const dentistSigOk = closingStatement.value
    ? (isSigned(closingStatement.value.id, 'dentist') || !!padHasSig['dentist'])
    : true
  return allInitialsFilled && patientSigOk && dentistSigOk
})

// isFormValid — used by parent to control Next button state
const isFormValid = computed(() => {
  if (!template.value) return false
  if (allSigned.value) return true
  return canSubmit.value
})

// ── SignaturePad ──────────────────────────────────────────────────────────────
const canvasRefs = ref({})
const pads       = ref({})

function resizeCanvas(canvas, key) {
  const dpr  = window.devicePixelRatio || 1
  const rect = canvas.getBoundingClientRect()
  const pad  = pads.value[key]
  const data = pad?.toData()
  canvas.width  = Math.round(rect.width  * dpr)
  canvas.height = Math.round(rect.height * dpr)
  canvas.getContext('2d').scale(dpr, dpr)
  if (pad) { pad.clear(); if (data?.length) pad.fromData(data) }
}

function initPads() {
  if (props.readonly) return
  for (const key of ['patient', 'dentist']) {
    const canvas = canvasRefs.value[key]
    if (!canvas) continue
    resizeCanvas(canvas, key)
    const pad = new SignaturePad(canvas, {
      penColor: '#1a1a2e', minWidth: 0.5, maxWidth: 2.5, velocityFilterWeight: 0.7,
    })
    pad.addEventListener('afterUpdateStroke', () => {
      padHasSig[key] = !pad.isEmpty()
    })
    pads.value[key] = pad
    padHasSig[key]  = false
  }
}

function destroyPads() {
  Object.values(pads.value).forEach(p => p.off())
  pads.value = {}
}

function clearPad(key) {
  pads.value[key]?.clear()
  padHasSig[key] = false
}

let resizeTimer = null
function onResize() {
  clearTimeout(resizeTimer)
  resizeTimer = setTimeout(() => {
    for (const [key, canvas] of Object.entries(canvasRefs.value)) {
      if (canvas && pads.value[key]) resizeCanvas(canvas, key)
    }
  }, 150)
}
onMounted(() => window.addEventListener('resize', onResize))
onUnmounted(() => { window.removeEventListener('resize', onResize); clearTimeout(resizeTimer) })

// ── Collect all for submission ────────────────────────────────────────────────
function collectAll() {
  if (!template.value) return { templateId: null, signatures: [] }
  const signatures = []

  // Initials
  for (const stmt of initialsStatements.value) {
    if (!isSigned(stmt.id) && initialsValues[stmt.id]?.trim()) {
      signatures.push({
        statementId:  stmt.id,
        initialsText: initialsValues[stmt.id].trim(),
        signerRole:   'patient',
      })
    }
  }

  // Drawn signatures for closing paragraph
  if (closingStatement.value) {
    const cid = closingStatement.value.id
    for (const role of ['patient', 'dentist']) {
      if (!isSigned(cid, role) && pads.value[role] && !pads.value[role].isEmpty()) {
        signatures.push({
          statementId:   cid,
          signatureData: pads.value[role].toDataURL('image/png'),
          signerRole:    role,
        })
      }
    }
  }

  return { templateId: template.value.id, signatures }
}

// ── Trigger validation (marks all fields as touched) ──────────────────────────
function triggerValidation() {
  submitAttempted.value = true
  for (const stmt of initialsStatements.value) {
    if (!isSigned(stmt.id)) initialsTouched[stmt.id] = true
  }
  return isFormValid.value
}

// ── Submit & self-reload ──────────────────────────────────────────────────────
async function submitConsent() {
  if (!triggerValidation()) return
  const payload = collectAll()
  emit('sign', payload)
  // Wait for the parent's saving flag to go true then false (API call completes)
  await new Promise(resolve => {
    // If saving is already true, wait for it to go false
    // If saving hasn't started yet, wait a tick then watch
    let started = false
    const stop = watch(() => props.saving, (val) => {
      if (val) { started = true; return }
      if (started) { stop(); resolve() }
    }, { immediate: true })
    // Fallback: resolve after 2s regardless
    setTimeout(() => { stop(); resolve() }, 2000)
  })
  if (props.patientId) {
    try {
      const sigData = await gql(PATIENT_CONSENT_QUERY, { patientId: props.patientId })
      existingSigs.value = sigData.patientConsentSignatures ?? []
      await nextTick()
      for (const role of ['patient', 'dentist']) {
        if (closingStatement.value && isSigned(closingStatement.value.id, role)) {
          pads.value[role]?.clear()
          padHasSig[role] = false
        }
      }
    } catch (e) {
      console.error('consent reload error', e)
    }
  }
}

defineExpose({ reloadSignatures: async () => {}, canSubmit, isFormValid, allSigned, submitConsent, validate: triggerValidation, collectAll })
function formatDate(iso) {
  if (!iso) return ''
  return new Date(iso).toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
    hour: '2-digit', minute: '2-digit',
  })
}
</script>
