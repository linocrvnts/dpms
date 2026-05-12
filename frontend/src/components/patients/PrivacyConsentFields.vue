<template>
  <div>
    <!-- Loading -->
    <div v-if="localLoading" class="text-center text-secondary py-4">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading privacy notice…
    </div>

    <!-- Error -->
    <div v-else-if="localError" class="alert alert-danger" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
      <div>{{ localError }}</div>
    </div>

    <template v-else>
      <!-- No privacy data configured -->
      <div v-if="!notice && !consentPurposes.length && !nonConsentPurposes.length" class="text-center text-secondary py-4">
        <i class="ti ti-shield-check" style="font-size:2rem;opacity:.3;"></i>
        <div class="mt-2">No privacy notice or processing purposes configured yet.</div>
        <div class="small">An administrator can set these up in Settings &gt; Privacy.</div>
      </div>

      <template v-else>
        <!-- Privacy notice acknowledgement -->
        <div v-if="notice" class="mb-4">
          <div class="subheader mb-2">Privacy Notice</div>
          <div class="text-secondary small mb-3">
            In compliance with RA 10173 (Data Privacy Act of 2012), please read and acknowledge the following privacy notice.
          </div>

          <div class="border rounded p-3 mb-3" style="max-height: 240px; overflow-y: auto;">
            <div v-html="renderNoticeBody(notice.body)"></div>
          </div>

          <label class="form-check">
            <input
              type="checkbox"
              class="form-check-input"
              v-model="noticeAcknowledged"
              :disabled="noticeLocked"
            />
            <span class="form-check-label">
              I have read and understood the Privacy Notice (v{{ notice.version }}).
              <span v-if="noticeLocked" class="text-success small ms-1">
                <i class="icon ti ti-check me-1"></i>Already acknowledged
              </span>
            </span>
          </label>
        </div>

        <!-- Data processing consent per purpose -->
        <!-- Only shown when there are un-granted purposes to collect.
             Already-granted purposes are locked (RA 10173: consent remains valid
             until explicitly withdrawn — re-acknowledgement of an updated notice
             does not require re-granting existing consent). -->
        <div v-if="ungrantedConsentPurposes.length" class="mb-4">
          <div class="subheader mb-2">Data Processing Consent</div>
          <div class="text-secondary small mb-3">
            The following purposes require your explicit consent. You may choose which to allow.
          </div>

          <div class="border rounded divide-y">
            <label
              v-for="p in consentPurposes"
              :key="p.id"
              class="d-flex align-items-start gap-3 p-3"
              :class="{ 'cursor-pointer': !isPurposeLocked(p.id) }"
            >
              <input
                type="checkbox"
                class="form-check-input mt-1 flex-shrink-0"
                :checked="selectedPurposes.includes(p.id)"
                :disabled="isPurposeLocked(p.id)"
                @change="togglePurpose(p.id)"
              />
              <div>
                <div class="fw-semibold">
                  {{ p.name }}
                  <span v-if="isPurposeLocked(p.id)" class="badge bg-success-lt ms-2">Granted</span>
                </div>
                <div class="text-secondary small">{{ p.description }}</div>
                <div class="mt-1">
                  <span v-if="p.withdrawalAllowed" class="badge bg-green-lt me-1">Withdrawal allowed</span>
                  <span v-if="p.retentionDays" class="badge bg-blue-lt">Retained {{ formatRetention(p.retentionDays) }}</span>
                </div>
              </div>
            </label>
          </div>
        </div>

        <!-- All consent purposes already granted — show informational summary only -->
        <div v-else-if="consentPurposes.length" class="mb-4">
          <div class="subheader mb-2">Data Processing Consent</div>
          <div class="alert alert-info" role="alert">
            <div class="alert-icon"><i class="icon ti ti-shield-check"></i></div>
            <div>
              All consent purposes have already been granted. To withdraw consent for a specific purpose,
              use the <strong>Withdraw</strong> button in the consent summary after saving.
            </div>
          </div>
        </div>

        <!-- Non-consent purposes (informational) -->
        <div v-if="nonConsentPurposes.length" class="mb-3">
          <div class="subheader mb-2">Processing Without Separate Consent</div>
          <div class="text-secondary small mb-3">
            The following processing is necessary for service delivery and does not require separate consent.
          </div>

          <div class="border rounded divide-y">
            <div v-for="p in nonConsentPurposes" :key="p.id" class="d-flex align-items-start gap-3 p-3">
              <i class="ti ti-lock text-secondary mt-1 flex-shrink-0"></i>
              <div>
                <div class="fw-semibold">{{ p.name }}</div>
                <div class="text-secondary small">{{ p.description }}</div>
                <div class="mt-1">
                  <span class="badge bg-blue-lt">{{ formatLawfulBasis(p.lawfulBasis) }}</span>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- Guardian fields (shown for minors) -->
        <div v-if="isMinor" class="mt-4">
          <div class="subheader mb-2">Guardian Consent</div>
          <div class="alert alert-info mb-3" role="alert">
            <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
            <div>Patient is under {{ minorConsentAge }} years old. A parent or guardian must provide consent.</div>
          </div>
          <div class="row g-3">
            <div class="col-md-6">
              <label class="form-label required">Guardian name</label>
              <input type="text" class="form-control" v-model="guardianName" placeholder="Full name" />
            </div>
            <div class="col-md-6">
              <label class="form-label required">Relationship to patient</label>
              <input type="text" class="form-control" v-model="guardianRelationship" placeholder="e.g. Mother, Father, Legal Guardian" />
            </div>
          </div>
        </div>
      </template>
    </template>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { usePrivacyStore } from '@/stores/privacy'

const props = defineProps({
  /** Patient date of birth (ISO string or null) — used for minor detection */
  dateOfBirth: { type: String, default: null },
  /** Initial consent data to restore from draft */
  initialConsentData: { type: Object, default: null },
  /** Purpose IDs that are already granted and should be locked (immutable) */
  lockedPurposeIds: { type: Array, default: () => [] },
  /** Whether the privacy notice has already been acknowledged (locks the checkbox) */
  noticeLocked: { type: Boolean, default: false },
})

const emit = defineEmits(['update:valid', 'update:consentData'])

const store = usePrivacyStore()
const { notice, purposes } = storeToRefs(store)

const localLoading = ref(true)
const localError   = ref('')

const noticeAcknowledged = ref(false)
const selectedPurposes   = ref([])
const guardianName       = ref('')
const guardianRelationship = ref('')

// Restore from initial data (draft restoration).
// Clone arrays so local mutations don't leak back into parent computeds
// (e.g., a cached grantedPurposeIds computed whose array is passed here).
if (props.initialConsentData) {
  noticeAcknowledged.value = props.initialConsentData.noticeAcknowledged ?? false
  selectedPurposes.value   = [...(props.initialConsentData.selectedPurposeIds ?? [])]
  guardianName.value       = props.initialConsentData.guardianName ?? ''
  guardianRelationship.value = props.initialConsentData.guardianRelationship ?? ''
}

// Default minor consent age (matches backend default)
const minorConsentAge = 18

const isMinor = computed(() => {
  if (!props.dateOfBirth) return false
  const dob = new Date(props.dateOfBirth)
  const today = new Date()
  let age = today.getFullYear() - dob.getFullYear()
  const m = today.getMonth() - dob.getMonth()
  if (m < 0 || (m === 0 && today.getDate() < dob.getDate())) age--
  return age < minorConsentAge
})

const consentPurposes = computed(() =>
  purposes.value.filter(p => p.consentRequired && p.isActive)
)

// Purposes that still need consent — excludes already-locked (granted) ones.
// Used to decide whether to show the checkbox list or the "all granted" notice.
const ungrantedConsentPurposes = computed(() =>
  consentPurposes.value.filter(p => !isPurposeLocked(p.id))
)

const nonConsentPurposes = computed(() =>
  purposes.value.filter(p => !p.consentRequired && p.isActive)
)

const isValid = computed(() => {
  // Must acknowledge privacy notice
  if (notice.value && !noticeAcknowledged.value) return false
  // If minor, guardian info required
  if (isMinor.value && (!guardianName.value.trim() || !guardianRelationship.value.trim())) return false
  return true
})

// Emit validity and consent data whenever state changes
watch([noticeAcknowledged, selectedPurposes, guardianName, guardianRelationship, isValid], () => {
  emit('update:valid', isValid.value)
  emit('update:consentData', {
    noticeAcknowledged: noticeAcknowledged.value,
    privacyNoticeId: notice.value?.id ?? null,
    selectedPurposeIds: [...selectedPurposes.value],
    givenBy: isMinor.value ? 'guardian' : 'patient',
    guardianName: guardianName.value || null,
    guardianRelationship: guardianRelationship.value || null,
  })
}, { deep: true })

function isPurposeLocked(id) {
  return props.lockedPurposeIds.includes(id)
}

function togglePurpose(id) {
  if (isPurposeLocked(id)) return
  const idx = selectedPurposes.value.indexOf(id)
  if (idx >= 0) {
    selectedPurposes.value.splice(idx, 1)
  } else {
    selectedPurposes.value.push(id)
  }
}

function formatRetention(days) {
  if (days >= 365) {
    const years = Math.round(days / 365)
    return `${years} year${years > 1 ? 's' : ''}`
  }
  return `${days} days`
}

function formatLawfulBasis(basis) {
  const map = {
    CONSENT: 'Consent',
    CONTRACT: 'Contract',
    LEGAL_OBLIGATION: 'Legal Obligation',
    VITAL_INTEREST: 'Vital Interest',
    PUBLIC_AUTHORITY: 'Public Authority',
    LEGITIMATE_INTEREST: 'Legitimate Interest',
  }
  return map[basis] || basis
}

function renderNoticeBody(body) {
  if (!body) return ''
  const paragraphs = body.split('\n\n')
  const last = paragraphs.length - 1
  return paragraphs
    .map((paragraph, i) => {
      const mt = i === 0 ? '' : ' mt-4'
      const mb = i === last ? ' mb-0' : ' mb-2'
      if (/^\d+\.\s+[A-Z]/.test(paragraph)) {
        const [first, ...rest] = paragraph.split('\n')
        if (i === last) {
          return `<h5 class="${mt} mb-2">${first}</h5><p class="mb-0">${rest.join('<br>')}</p>`
        }
        return `<h5 class="${mt} mb-2">${first}</h5><p class="mb-2">${rest.join('<br>')}</p>`
      }
      if (/^[A-Z\s]{5,}$/.test(paragraph.split('\n')[0])) {
        return `<h5 class="${mt}${mb}">${paragraph}</h5>`
      }
      return `<p class="${i === 0 ? '' : 'mt-2'}${mb}">${paragraph.replace(/\n/g, '<br>')}</p>`
    })
    .join('')
}

onMounted(async () => {
  localLoading.value = true
  localError.value   = ''
  await store.fetchAll()
  if (store.error) {
    localError.value = store.error
  }
  localLoading.value = false
  // Emit initial state
  emit('update:valid', isValid.value)
})

// Expose for parent component
defineExpose({ isValid })
</script>

<style scoped>
.divide-y > * + * {
  border-top: 1px solid var(--tblr-border-color);
}
</style>
