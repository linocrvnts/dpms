import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const TREATMENTS_QUERY = `
  query {
    treatments(activeOnly: false) {
      id name category description
      durationMinutes basePriceCents insuranceCoverage isActive
      isMultiSession defaultSessions defaultPaymentMode
    }
  }
`

const CREATE_MUTATION = `
  mutation CreateTreatment($input: CreateTreatmentInput!) {
    createTreatment(input: $input) {
      id name category description
      durationMinutes basePriceCents insuranceCoverage isActive
      isMultiSession defaultSessions defaultPaymentMode
    }
  }
`

const UPDATE_MUTATION = `
  mutation UpdateTreatment($id: UUID!, $input: UpdateTreatmentInput!) {
    updateTreatment(id: $id, input: $input) {
      id name category description
      durationMinutes basePriceCents insuranceCoverage isActive
      isMultiSession defaultSessions defaultPaymentMode
    }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useTreatmentsStore = defineStore('treatments', () => {
  const treatments = ref([])
  const loading    = ref(false)
  const error      = ref('')

  async function fetchTreatments() {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(TREATMENTS_QUERY)
      treatments.value = data.treatments
    } catch (err) {
      error.value = err.message ?? 'Failed to load treatments.'
    } finally {
      loading.value = false
    }
  }

  async function createTreatment(input) {
    const data = await gql(CREATE_MUTATION, { input })
    treatments.value.push(data.createTreatment)
    return data.createTreatment
  }

  async function updateTreatment(id, input) {
    const data = await gql(UPDATE_MUTATION, { id, input })
    const idx = treatments.value.findIndex(t => t.id === id)
    if (idx !== -1) treatments.value[idx] = data.updateTreatment
    return data.updateTreatment
  }

  return { treatments, loading, error, fetchTreatments, createTreatment, updateTreatment }
})
