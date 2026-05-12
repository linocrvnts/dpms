<template>
  <div>
    <!-- Loading -->
    <div v-if="loading" class="card-body text-center text-secondary py-4">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading privacy consent…
    </div>

    <template v-else>
      <!-- ── Edit mode: inline PrivacyConsentFields form ──────────────── -->
      <template v-if="editing">
        <div class="card-body">
          <PrivacyConsentFields
            :date-of-birth="patientDob"
            :initial-consent-data="existingConsentData"
            :locked-purpose-ids="grantedPurposeIds"
            :notice-locked="privacyStatus?.isCurrent ?? false"
            @update:valid="v => consentFormValid = v"
            @update:consent-data="d => consentFormData = d"
          />
        </div>
      </template>

      <!-- ── Read-only summary ────────────────────────────────────────── -->
      <template v-else>
        <!-- Privacy Notice Acknowledgement -->
        <div class="card-body">
          <div class="d-flex align-items-center justify-content-between mb-3">
            <div class="subheader">Privacy Notice</div>
            <span v-if="privacyStatus?.isCurrent" class="badge bg-success-lt">
              <i class="icon ti ti-check me-1"></i>Current
            </span>
            <span v-else-if="privacyStatus?.lastAcknowledgedVersion" class="badge bg-warning-lt">
              <i class="icon ti ti-alert-triangle me-1"></i>Outdated
            </span>
            <span v-else class="badge bg-secondary-lt">Not acknowledged</span>
          </div>

          <div v-if="privacyStatus?.isCurrent" class="d-flex align-items-center gap-3">
            <span class="avatar bg-success-lt">
              <i class="ti ti-shield-check"></i>
            </span>
            <div>
              <div class="fw-semibold">Acknowledged version {{ privacyStatus.lastAcknowledgedVersion }}</div>
              <div class="text-secondary small">{{ formatDate(privacyStatus.lastAcknowledgedAt) }}</div>
            </div>
          </div>

          <div v-else-if="privacyStatus?.lastAcknowledgedVersion" class="d-flex align-items-center gap-3">
            <span class="avatar bg-warning-lt">
              <i class="ti ti-alert-triangle"></i>
            </span>
            <div>
              <div class="fw-semibold">
                Last acknowledged version {{ privacyStatus.lastAcknowledgedVersion }}
              </div>
              <div class="text-secondary small">
                Current version is {{ privacyStatus.requiredVersion }}. Patient needs to re-acknowledge.
              </div>
              <div class="text-secondary small">{{ formatDate(privacyStatus.lastAcknowledgedAt) }}</div>
            </div>
          </div>

          <div v-else class="d-flex align-items-center gap-3">
            <span class="avatar bg-secondary-lt">
              <i class="ti ti-shield-off"></i>
            </span>
            <div>
              <div class="fw-semibold">Not yet acknowledged</div>
              <div class="text-secondary small">
                Patient has not acknowledged any privacy notice version.
              </div>
            </div>
          </div>
        </div>

        <!-- Data Processing Consent Summary -->
        <div class="card-body border-top">
          <div class="d-flex align-items-center justify-content-between">
            <div class="subheader">Data Processing Consent</div>
            <span class="badge bg-blue-lt">RA 10173</span>
          </div>
        </div>

        <!-- Empty state -->
        <div v-if="!consentSummary.length" class="card-body text-center text-secondary py-4">
          No processing purposes configured.
        </div>

        <!-- Consent table (flush with card edges) -->
        <div v-else class="table-responsive border-top">
          <table class="table table-vcenter table-nowrap card-table">
            <thead>
              <tr>
                <th>Purpose</th>
                <th>Basis</th>
                <th>Status</th>
                <th>Last updated</th>
                <th class="w-1"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="item in consentSummary" :key="item.purposeId">
                <td>{{ item.purposeName }}</td>
                <td>
                  <span v-if="item.consentRequired" class="badge bg-blue-lt">Consent</span>
                  <span v-else class="badge bg-secondary-lt">Legal basis</span>
                </td>
                <td>
                  <span v-if="item.currentStatus === 'GRANTED'" class="badge bg-success-lt">Granted</span>
                  <span v-else-if="item.currentStatus === 'WITHDRAWN'" class="badge bg-danger-lt">Withdrawn</span>
                  <span v-else-if="item.currentStatus === 'EXPIRED'" class="badge bg-warning-lt">Expired</span>
                  <span v-else class="badge bg-secondary-lt">—</span>
                </td>
                <td>
                  <span v-if="item.lastUpdated" class="text-secondary small">{{ formatDate(item.lastUpdated) }}</span>
                  <span v-else class="text-secondary">—</span>
                </td>
                <td>
                  <button
                    v-if="item.withdrawalAllowed && item.currentStatus === 'GRANTED'"
                    type="button"
                    class="btn btn-sm btn-ghost-danger"
                    :disabled="withdrawing"
                    @click="confirmWithdraw(item)"
                  >
                    Withdraw
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <!-- Withdraw confirmation modal -->
        <AppModal
          v-model="showWithdrawModal"
          id="withdraw-consent-modal"
          title="Withdraw Consent"
          size="sm"
        >
          <p>
            Are you sure you want to withdraw consent for
            <strong>{{ withdrawTarget?.purposeName }}</strong>?
          </p>
          <p class="text-secondary small mb-0">
            This will stop processing of patient data for this purpose.
            The action is recorded in the audit log.
          </p>

          <div class="mt-3">
            <label class="form-label">Reason (optional)</label>
            <input type="text" class="form-control" v-model="withdrawReason" placeholder="e.g. Patient request" />
          </div>

          <template #footer-actions>
            <button type="button" class="btn btn-ghost-secondary" @click="showWithdrawModal = false">
              Cancel
            </button>
            <button type="button" class="btn btn-danger" :disabled="withdrawing" @click="executeWithdraw">
              <span v-if="withdrawing" class="spinner-border spinner-border-sm me-2" role="status"></span>
              <i v-else class="icon ti ti-shield-off me-1"></i>
              Withdraw Consent
            </button>
          </template>
        </AppModal>
      </template>
    </template>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { gql } from '@/lib/gqlClient'
import { usePrivacyStore } from '@/stores/privacy'
import AppModal from '@/components/ui/AppModal.vue'
import PrivacyConsentFields from '@/components/patients/PrivacyConsentFields.vue'

const props = defineProps({
  patientId: { type: String, required: true },
  patientDob: { type: String, default: null },
})

const privacyStore = usePrivacyStore()

// ── GraphQL ───────────────────────────────────────────────────────────────────
const PRIVACY_STATUS_QUERY = `
  query PatientPrivacyStatus($patientId: UUID!) {
    patientPrivacyStatus(patientId: $patientId) {
      patientId patientName isCurrent
      lastAcknowledgedVersion lastAcknowledgedAt
      requiredVersion
    }
  }
`

const CONSENT_SUMMARY_QUERY = `
  query PatientConsentSummary($patientId: UUID!) {
    patientConsentSummary(patientId: $patientId) {
      purposeId purposeCode purposeName
      consentRequired withdrawalAllowed
      currentStatus lastUpdated
    }
  }
`

const WITHDRAW_MUTATION = `
  mutation WithdrawDataProcessingConsent($input: WithdrawConsentInput!) {
    withdrawDataProcessingConsent(input: $input) {
      id status
    }
  }
`

// ── State ─────────────────────────────────────────────────────────────────────
const loading = ref(true)
const privacyStatus = ref(null)
const consentSummary = ref([])

// Record consent (inline form)
const consentFormValid = ref(false)
const consentFormData = ref(null)
const saving = ref(false)

// Withdraw
const showWithdrawModal = ref(false)
const withdrawTarget = ref(null)
const withdrawReason = ref('')
const withdrawing = ref(false)

// ── Derived ───────────────────────────────────────────────────────────────────

// Purpose IDs already granted — these checkboxes are locked (immutable).
// Under RA 10173, consent already given remains valid until explicitly withdrawn
// via the dedicated withdrawal flow. Re-acknowledgement of an updated privacy
// notice does NOT require re-granting already-given consent.
const grantedPurposeIds = computed(() =>
  consentSummary.value
    .filter(item => item.consentRequired && item.currentStatus === 'GRANTED')
    .map(item => item.purposeId)
)

// True only when the privacy notice needs re-acknowledgement
const needsNoticeAck = computed(() =>
  privacyStatus.value != null && !privacyStatus.value.isCurrent
)

// True only when there are consent-required purposes not yet granted
const needsNewConsent = computed(() =>
  consentSummary.value.some(
    item => item.consentRequired && item.currentStatus !== 'GRANTED'
  )
)

// Show the inline form when either condition is true
const editing = computed(() => needsNoticeAck.value || needsNewConsent.value)

// Build initial consent data from existing records.
// Pre-check granted purposes so they appear checked+locked in the form.
// Only pass granted IDs when there are also un-granted purposes to collect —
// if only the notice needs re-ack, we don't show the consent checkboxes at all
// (PrivacyConsentFields hides them when lockedPurposeIds covers all purposes).
const existingConsentData = computed(() => {
  const grantedIds = grantedPurposeIds.value

  return {
    noticeAcknowledged: privacyStatus.value?.isCurrent ?? false,
    selectedPurposeIds: grantedIds,
    guardianName: '',
    guardianRelationship: '',
  }
})

// Footer button state — exposed for parent card-footer.
// Requires the form to be valid AND have actual new changes to save
// (e.g., notice re-acknowledged or new purposes selected beyond already-granted ones).
const canSave = computed(() => {
  if (!consentFormValid.value || saving.value) return false
  if (!consentFormData.value) return false
  // Check if notice needs re-acknowledgement and user has acknowledged
  const noticeChanged = !privacyStatus.value?.isCurrent && consentFormData.value.noticeAcknowledged
  // Check if any new purposes were selected beyond already-granted ones
  const newPurposes = (consentFormData.value.selectedPurposeIds ?? [])
    .filter(id => !grantedPurposeIds.value.includes(id))
  const hasNewConsent = newPurposes.length > 0
  return noticeChanged || hasNewConsent
})

// ── Load ──────────────────────────────────────────────────────────────────────
onMounted(loadData)

async function loadData() {
  loading.value = true
  try {
    const [statusData, summaryData] = await Promise.all([
      gql(PRIVACY_STATUS_QUERY, { patientId: props.patientId }),
      gql(CONSENT_SUMMARY_QUERY, { patientId: props.patientId }),
    ])
    privacyStatus.value = statusData.patientPrivacyStatus
    consentSummary.value = summaryData.patientConsentSummary ?? []
  } catch (e) {
    console.error('Failed to load privacy data', e)
  } finally {
    loading.value = false
  }
}

// ── Save Consent ──────────────────────────────────────────────────────────────
async function submitConsent() {
  if (!consentFormData.value) return
  saving.value = true
  try {
    // Acknowledge privacy notice
    if (consentFormData.value.noticeAcknowledged && consentFormData.value.privacyNoticeId) {
      await privacyStore.acknowledgePrivacyNotice({
        patientId: props.patientId,
        privacyNoticeId: consentFormData.value.privacyNoticeId,
      })
    }
    // Grant consent for selected purposes (only new ones, not already-granted)
    const newPurposeIds = (consentFormData.value.selectedPurposeIds ?? [])
      .filter(id => !grantedPurposeIds.value.includes(id))
    if (newPurposeIds.length) {
      await privacyStore.grantConsent({
        patientId: props.patientId,
        purposeIds: newPurposeIds,
        givenBy: consentFormData.value.givenBy,
        guardianName: consentFormData.value.guardianName,
        guardianRelationship: consentFormData.value.guardianRelationship,
      })
    }
    await loadData()
  } catch (e) {
    console.error('Record consent error', e)
  } finally {
    saving.value = false
  }
}

// ── Withdraw ──────────────────────────────────────────────────────────────────
function confirmWithdraw(item) {
  withdrawTarget.value = item
  withdrawReason.value = ''
  showWithdrawModal.value = true
}

async function executeWithdraw() {
  if (!withdrawTarget.value) return
  withdrawing.value = true
  try {
    await gql(WITHDRAW_MUTATION, {
      input: {
        patientId: props.patientId,
        purposeId: withdrawTarget.value.purposeId,
        reason: withdrawReason.value || null,
      },
    })
    showWithdrawModal.value = false
    await loadData()
  } catch (e) {
    console.error('Withdraw consent error', e)
  } finally {
    withdrawing.value = false
  }
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatDate(iso) {
  if (!iso) return ''
  return new Date(iso).toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
    hour: '2-digit', minute: '2-digit',
  })
}

defineExpose({ reload: loadData, needsConsent: editing, editing, canSave, saving, submitConsent })
</script>
