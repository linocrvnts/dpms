import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const PLAN_FIELDS = `
  id patientId treatmentId toothNumbers
  estimatedSessions completedSessions status
  paymentMode agreedPriceCents sessionPriceCents
  downPaymentCents finalPriceCents
  downPaymentInvoiceId balanceInvoiceId
  notes patientName treatmentName
  createdAt updatedAt
`

const PLANS_QUERY = `
  query TreatmentPlans($filter: TreatmentPlanFilter) {
    treatmentPlans(filter: $filter) {
      items { ${PLAN_FIELDS} }
      total page pageSize
    }
  }
`

const PLAN_QUERY = `
  query TreatmentPlan($id: UUID!) {
    treatmentPlan(id: $id) { ${PLAN_FIELDS} }
  }
`

const CREATE_MUTATION = `
  mutation CreateTreatmentPlan($input: CreateTreatmentPlanInput!) {
    createTreatmentPlan(input: $input) { ${PLAN_FIELDS} }
  }
`

const UPDATE_MUTATION = `
  mutation UpdateTreatmentPlan($id: UUID!, $input: UpdateTreatmentPlanInput!) {
    updateTreatmentPlan(id: $id, input: $input) { ${PLAN_FIELDS} }
  }
`

const COMPLETE_MUTATION = `
  mutation CompleteTreatmentPlan($id: UUID!, $finalPriceCents: Int64) {
    completeTreatmentPlan(id: $id, finalPriceCents: $finalPriceCents) { ${PLAN_FIELDS} }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useTreatmentPlansStore = defineStore('treatmentPlans', () => {
  const plans   = ref([])
  const total   = ref(0)
  const page    = ref(1)
  const pageSize = ref(20)
  const loading = ref(false)
  const error   = ref('')

  async function fetchPlans(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(PLANS_QUERY, { filter })
      plans.value    = data.treatmentPlans.items
      total.value    = data.treatmentPlans.total
      page.value     = data.treatmentPlans.page
      pageSize.value = data.treatmentPlans.pageSize
    } catch (err) {
      error.value = err.message ?? 'Failed to load treatment plans.'
    } finally {
      loading.value = false
    }
  }

  async function fetchPlan(id) {
    const data = await gql(PLAN_QUERY, { id })
    return data.treatmentPlan
  }

  async function createPlan(input) {
    const data = await gql(CREATE_MUTATION, { input })
    plans.value.unshift(data.createTreatmentPlan)
    return data.createTreatmentPlan
  }

  async function updatePlan(id, input) {
    const data = await gql(UPDATE_MUTATION, { id, input })
    const idx = plans.value.findIndex(p => p.id === id)
    if (idx !== -1) plans.value[idx] = data.updateTreatmentPlan
    return data.updateTreatmentPlan
  }

  async function completePlan(id, finalPriceCents = null) {
    const data = await gql(COMPLETE_MUTATION, { id, finalPriceCents })
    const idx = plans.value.findIndex(p => p.id === id)
    if (idx !== -1) plans.value[idx] = data.completeTreatmentPlan
    return data.completeTreatmentPlan
  }

  return {
    plans, total, page, pageSize, loading, error,
    fetchPlans, fetchPlan, createPlan, updatePlan, completePlan,
  }
})
