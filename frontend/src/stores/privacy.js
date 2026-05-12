import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL (public — no auth required) ───────────────────────────────────────

const PUBLIC_PRIVACY_NOTICE_QUERY = `
  query {
    publicPrivacyNotice {
      id version title body changeSummary isActive publishedAt createdAt
    }
  }
`

const PUBLIC_PROCESSING_PURPOSES_QUERY = `
  query {
    publicProcessingPurposes {
      id code name description dataCategories lawfulBasis
      consentRequired withdrawalAllowed retentionDays sharingRecipients
      isActive sortOrder
    }
  }
`

// ── GraphQL (authenticated — consent mutations) ──────────────────────────────

const ACKNOWLEDGE_PRIVACY_NOTICE = `
  mutation AcknowledgePrivacyNotice($input: AcknowledgePrivacyNoticeInput!) {
    acknowledgePrivacyNotice(input: $input) {
      id privacyNoticeId privacyNoticeVersion patientId acknowledgedAt
    }
  }
`

const GRANT_DATA_PROCESSING_CONSENT = `
  mutation GrantDataProcessingConsent($input: GrantConsentInput!) {
    grantDataProcessingConsent(input: $input) {
      id patientId purposeId purposeCode purposeName status consentedAt
    }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const usePrivacyStore = defineStore('privacy', () => {
  const notice   = ref(null)
  const purposes = ref([])
  const loading  = ref(false)
  const error    = ref('')

  async function fetchPublicPrivacyNotice() {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(PUBLIC_PRIVACY_NOTICE_QUERY)
      notice.value = data.publicPrivacyNotice
    } catch (err) {
      error.value = err.message ?? 'Failed to load privacy notice.'
    } finally {
      loading.value = false
    }
  }

  async function fetchPublicProcessingPurposes() {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(PUBLIC_PROCESSING_PURPOSES_QUERY)
      purposes.value = data.publicProcessingPurposes
    } catch (err) {
      error.value = err.message ?? 'Failed to load processing purposes.'
    } finally {
      loading.value = false
    }
  }

  async function fetchAll() {
    loading.value = true
    error.value   = ''
    try {
      const [noticeData, purposesData] = await Promise.all([
        gql(PUBLIC_PRIVACY_NOTICE_QUERY),
        gql(PUBLIC_PROCESSING_PURPOSES_QUERY),
      ])
      notice.value   = noticeData.publicPrivacyNotice
      purposes.value = purposesData.publicProcessingPurposes
    } catch (err) {
      error.value = err.message ?? 'Failed to load privacy information.'
    } finally {
      loading.value = false
    }
  }

  /**
   * Record a patient's acknowledgement of the active privacy notice.
   * Called after patient creation (needs patient ID).
   */
  async function acknowledgePrivacyNotice({ patientId, privacyNoticeId }) {
    const data = await gql(ACKNOWLEDGE_PRIVACY_NOTICE, {
      input: { patientId, privacyNoticeId },
    })
    return data.acknowledgePrivacyNotice
  }

  /**
   * Grant data processing consent for one or more purposes.
   * Called after patient creation (needs patient ID).
   */
  async function grantConsent({ patientId, purposeIds, givenBy, guardianName, guardianRelationship }) {
    const input = { patientId, purposeIds }
    if (givenBy) input.givenBy = givenBy
    if (guardianName) input.guardianName = guardianName
    if (guardianRelationship) input.guardianRelationship = guardianRelationship
    const data = await gql(GRANT_DATA_PROCESSING_CONSENT, { input })
    return data.grantDataProcessingConsent
  }

  return {
    notice, purposes, loading, error,
    fetchPublicPrivacyNotice, fetchPublicProcessingPurposes, fetchAll,
    acknowledgePrivacyNotice, grantConsent,
  }
})
