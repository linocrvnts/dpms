import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const CANDIDATES_QUERY = `
  query DuplicateCandidates($filter: DuplicateCandidateFilter) {
    patientDuplicateCandidates(filter: $filter) {
      total page pageSize
      items {
        id
        confidenceScore
        matchReason
        status
        reviewedBy
        reviewedAt
        createdAt
        sourcePatient { id firstName lastName dateOfBirth phone }
        matchedPatient { id firstName lastName dateOfBirth phone }
      }
    }
  }
`

const CANDIDATES_FOR_PATIENT_QUERY = `
  query DuplicateCandidatesForPatient($patientId: UUID!) {
    patientDuplicateCandidatesForPatient(patientId: $patientId) {
      id
      confidenceScore
      matchReason
      status
      createdAt
      sourcePatient { id firstName lastName dateOfBirth phone }
      matchedPatient { id firstName lastName dateOfBirth phone }
    }
  }
`

const MARK_NOT_DUPLICATE_MUTATION = `
  mutation MarkNotDuplicate($candidateId: UUID!, $reason: String) {
    markNotDuplicate(candidateId: $candidateId, reason: $reason)
  }
`

const MERGE_PATIENTS_MUTATION = `
  mutation MergePatients($input: MergePatientInput!) {
    mergePatients(input: $input)
  }
`

const IGNORE_CANDIDATE_MUTATION = `
  mutation IgnoreDuplicateCandidate($candidateId: UUID!) {
    ignoreDuplicateCandidate(candidateId: $candidateId)
  }
`

// ── Related record counts (individual queries) ───────────────────────────────

const PATIENT_DETAIL_QUERY = `
  query PatientDetail($id: UUID!) {
    patient(id: $id) {
      id firstName middleName lastName suffix nickname
      dateOfBirth gender civilStatus
      phone email address
      createdAt updatedAt
    }
  }
`

const MEDICAL_HISTORY_QUERY = `
  query MedicalHistory($patientId: UUID!) {
    medicalHistory(patientId: $patientId) {
      id updatedAt
    }
  }
`

const DENTAL_HISTORY_QUERY = `
  query DentalHistory($patientId: UUID!) {
    dentalHistory(patientId: $patientId) {
      id
    }
  }
`

const APPOINTMENTS_COUNT_QUERY = `
  query AppointmentsCount($filter: AppointmentFilter) {
    appointments(filter: $filter) { total }
  }
`

const TREATMENT_RECORDS_COUNT_QUERY = `
  query TreatmentRecordsCount($filter: TreatmentRecordFilter) {
    treatmentRecords(filter: $filter) { total }
  }
`

const ATTACHMENTS_QUERY = `
  query PatientAttachments($filter: PatientAttachmentFilter!) {
    patientAttachments(filter: $filter) { id }
  }
`

const NOTES_QUERY = `
  query PatientNotes($patientId: UUID!) {
    patientNotes(patientId: $patientId) { id }
  }
`

const INVOICES_COUNT_QUERY = `
  query InvoicesCount($filter: InvoiceFilter) {
    invoices(filter: $filter) { total }
  }
`

const CONSENT_SIGNATURES_QUERY = `
  query ConsentSignatures($patientId: UUID!) {
    consentSignatures(patientId: $patientId) { id }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const usePatientDuplicatesStore = defineStore('patientDuplicates', () => {
  const candidates = ref([])
  const total      = ref(0)
  const page       = ref(1)
  const pageSize   = ref(20)
  const loading    = ref(false)
  const error      = ref('')

  // Summary counts (derived from a pending-only fetch)
  const pendingTotal     = ref(0)
  const highConfidence   = ref(0)

  // Review state
  const reviewLoading = ref(false)
  const reviewError   = ref('')
  const submitting    = ref(false)

  // Patient-specific candidates (for PatientEditView banner)
  const patientCandidates = ref([])
  const patientCandidatesLoading = ref(false)

  // ── Fetch candidates ────────────────────────────────────────────────────────
  async function fetchCandidates(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(CANDIDATES_QUERY, {
        filter: { page: page.value, pageSize: pageSize.value, status: 'PENDING', ...filter },
      })
      candidates.value = data.patientDuplicateCandidates.items
      total.value      = data.patientDuplicateCandidates.total
      page.value       = data.patientDuplicateCandidates.page
      pageSize.value   = data.patientDuplicateCandidates.pageSize
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  // ── Fetch summary counts ────────────────────────────────────────────────────
  async function fetchSummary() {
    try {
      const [pendingData, highData] = await Promise.all([
        gql(CANDIDATES_QUERY, {
          filter: { status: 'PENDING', page: 1, pageSize: 1 },
        }),
        gql(CANDIDATES_QUERY, {
          filter: { status: 'PENDING', minConfidence: 90, page: 1, pageSize: 1 },
        }),
      ])
      pendingTotal.value   = pendingData.patientDuplicateCandidates.total
      highConfidence.value = highData.patientDuplicateCandidates.total
    } catch {
      // Non-fatal
    }
  }

  // ── Fetch candidates for a specific patient ─────────────────────────────────
  async function fetchCandidatesForPatient(patientId) {
    patientCandidatesLoading.value = true
    try {
      const data = await gql(CANDIDATES_FOR_PATIENT_QUERY, { patientId })
      patientCandidates.value = (data.patientDuplicateCandidatesForPatient ?? [])
        .filter(c => c.status === 'PENDING')
    } catch {
      patientCandidates.value = []
    } finally {
      patientCandidatesLoading.value = false
    }
  }

  // ── Fetch related record counts for a patient ───────────────────────────────
  async function fetchRelatedCounts(patientId) {
    const counts = {
      medicalHistory: false,
      dentalHistory: false,
      appointments: 0,
      treatmentRecords: 0,
      attachments: 0,
      notes: 0,
      invoices: 0,
      consentForms: 0,
    }

    const results = await Promise.allSettled([
      gql(MEDICAL_HISTORY_QUERY, { patientId }),
      gql(DENTAL_HISTORY_QUERY, { patientId }),
      gql(APPOINTMENTS_COUNT_QUERY, { filter: { patientId, pageSize: 1 } }),
      gql(TREATMENT_RECORDS_COUNT_QUERY, { filter: { patientId, pageSize: 1 } }),
      gql(ATTACHMENTS_QUERY, { filter: { patientId } }),
      gql(NOTES_QUERY, { patientId }),
      gql(INVOICES_COUNT_QUERY, { filter: { patientId, pageSize: 1 } }),
      gql(CONSENT_SIGNATURES_QUERY, { patientId }),
    ])

    if (results[0].status === 'fulfilled') counts.medicalHistory = !!results[0].value.medicalHistory
    if (results[1].status === 'fulfilled') counts.dentalHistory = !!results[1].value.dentalHistory
    if (results[2].status === 'fulfilled') counts.appointments = results[2].value.appointments?.total ?? 0
    if (results[3].status === 'fulfilled') counts.treatmentRecords = results[3].value.treatmentRecords?.total ?? 0
    if (results[4].status === 'fulfilled') counts.attachments = results[4].value.patientAttachments?.length ?? 0
    if (results[5].status === 'fulfilled') counts.notes = results[5].value.patientNotes?.length ?? 0
    if (results[6].status === 'fulfilled') counts.invoices = results[6].value.invoices?.total ?? 0
    if (results[7].status === 'fulfilled') counts.consentForms = results[7].value.consentSignatures?.length ?? 0

    return counts
  }

  // ── Fetch full patient detail ───────────────────────────────────────────────
  async function fetchPatientDetail(patientId) {
    const data = await gql(PATIENT_DETAIL_QUERY, { id: patientId })
    return data.patient
  }

  // ── Mark as not duplicate ───────────────────────────────────────────────────
  async function markNotDuplicate(candidateId, reason = null) {
    submitting.value = true
    try {
      await gql(MARK_NOT_DUPLICATE_MUTATION, { candidateId, reason })
      return true
    } finally {
      submitting.value = false
    }
  }

  // ── Merge patients ──────────────────────────────────────────────────────────
  async function mergePatients({ candidateId, targetPatientId, sourcePatientId, mergeReason }) {
    submitting.value = true
    try {
      await gql(MERGE_PATIENTS_MUTATION, {
        input: { candidateId, targetPatientId, sourcePatientId, mergeReason },
      })
      return true
    } finally {
      submitting.value = false
    }
  }

  // ── Ignore candidate ───────────────────────────────────────────────────────
  async function ignoreCandidate(candidateId) {
    submitting.value = true
    try {
      await gql(IGNORE_CANDIDATE_MUTATION, { candidateId })
      return true
    } finally {
      submitting.value = false
    }
  }

  return {
    candidates, total, page, pageSize, loading, error,
    pendingTotal, highConfidence,
    reviewLoading, reviewError, submitting,
    patientCandidates, patientCandidatesLoading,
    fetchCandidates, fetchSummary,
    fetchCandidatesForPatient,
    fetchRelatedCounts, fetchPatientDetail,
    markNotDuplicate, mergePatients, ignoreCandidate,
  }
})
