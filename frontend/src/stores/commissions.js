import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const COMMISSION_BREAKDOWN_QUERY = `
  query CommissionBreakdown($userId: UUID!, $dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
    commissionBreakdown(userId: $userId, dateFrom: $dateFrom, dateTo: $dateTo) {
      id userId clinicalRole treatmentRecordId treatmentRecordLineId
      invoiceId ruleId ruleSnapshot
      computedAmountCents overrideAmountCents finalAmountCents
      computationDetails status earnedAt
      voidedAt voidedReason
      overriddenBy overriddenAt overrideReason
    }
  }
`

const MY_COMMISSIONS_QUERY = `
  query MyCommissions($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
    myCommissions(dateFrom: $dateFrom, dateTo: $dateTo) {
      id userId clinicalRole treatmentRecordId treatmentRecordLineId
      invoiceId ruleId ruleSnapshot
      computedAmountCents overrideAmountCents finalAmountCents
      computationDetails status earnedAt
      voidedAt voidedReason
      overriddenBy overriddenAt overrideReason
    }
  }
`

const OVERRIDE_COMMISSION_MUTATION = `
  mutation OverrideCommission($input: OverrideCommissionInput!) {
    overrideCommission(input: $input) {
      id status overrideAmountCents finalAmountCents overriddenAt overrideReason
    }
  }
`

// ── Commission Rules CRUD ─────────────────────────────────────────────────────

const COMMISSION_RULES_QUERY = `
  query CommissionRules($isActive: Boolean, $clinicalRole: String) {
    commissionRules(isActive: $isActive, clinicalRole: $clinicalRole) {
      id treatmentId treatmentName treatmentBasePriceCents
      category procedureMatch clinicalRole
      rateType rateValue perUnitType
      thresholdCents thresholdScope formula
      isActive notes createdAt updatedAt
    }
  }
`

const COMMISSION_RULE_CONFLICTS_QUERY = `
  query CommissionRuleConflicts($treatmentId: UUID, $clinicalRole: String!, $excludeRuleId: UUID) {
    commissionRuleConflicts(treatmentId: $treatmentId, clinicalRole: $clinicalRole, excludeRuleId: $excludeRuleId) {
      id treatmentName clinicalRole rateType rateValue perUnitType formula
    }
  }
`

const CREATE_COMMISSION_RULE_MUTATION = `
  mutation CreateCommissionRule($input: CreateCommissionRuleInput!) {
    createCommissionRule(input: $input) {
      id treatmentId treatmentName treatmentBasePriceCents
      category procedureMatch clinicalRole
      rateType rateValue perUnitType
      thresholdCents thresholdScope formula
      isActive notes createdAt updatedAt
    }
  }
`

const UPDATE_COMMISSION_RULE_MUTATION = `
  mutation UpdateCommissionRule($id: UUID!, $input: UpdateCommissionRuleInput!) {
    updateCommissionRule(id: $id, input: $input) {
      id treatmentId treatmentName treatmentBasePriceCents
      category procedureMatch clinicalRole
      rateType rateValue perUnitType
      thresholdCents thresholdScope formula
      isActive notes createdAt updatedAt
    }
  }
`

const DEACTIVATE_COMMISSION_RULE_MUTATION = `
  mutation DeactivateCommissionRule($id: UUID!) {
    deactivateCommissionRule(id: $id) {
      id isActive updatedAt
    }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useCommissionsStore = defineStore('commissions', () => {
  const breakdown    = ref([])
  const myCommissions = ref([])
  const rules        = ref([])
  const loading      = ref(false)
  const rulesLoading = ref(false)
  const error        = ref('')

  // ── Rules CRUD ──────────────────────────────────────────────────────────────

  async function fetchRules(isActive = null, clinicalRole = null) {
    rulesLoading.value = true
    error.value = ''
    try {
      const vars = {}
      if (isActive !== null) vars.isActive = isActive
      if (clinicalRole) vars.clinicalRole = clinicalRole
      const data = await gql(COMMISSION_RULES_QUERY, vars)
      rules.value = data.commissionRules
    } catch (e) {
      error.value = e.message
      rules.value = []
    } finally {
      rulesLoading.value = false
    }
  }

  async function createRule(input) {
    error.value = ''
    try {
      const data = await gql(CREATE_COMMISSION_RULE_MUTATION, { input })
      rules.value.unshift(data.createCommissionRule)
      return data.createCommissionRule
    } catch (e) {
      error.value = e.message
      throw e
    }
  }

  async function updateRule(id, input) {
    error.value = ''
    try {
      const data = await gql(UPDATE_COMMISSION_RULE_MUTATION, { id, input })
      const idx = rules.value.findIndex(r => r.id === id)
      if (idx !== -1) rules.value[idx] = data.updateCommissionRule
      return data.updateCommissionRule
    } catch (e) {
      error.value = e.message
      throw e
    }
  }

  async function deactivateRule(id) {
    error.value = ''
    try {
      const data = await gql(DEACTIVATE_COMMISSION_RULE_MUTATION, { id })
      const idx = rules.value.findIndex(r => r.id === id)
      if (idx !== -1) {
        rules.value[idx] = { ...rules.value[idx], ...data.deactivateCommissionRule }
      }
      return data.deactivateCommissionRule
    } catch (e) {
      error.value = e.message
      throw e
    }
  }

  async function checkConflicts(treatmentId, clinicalRole, excludeRuleId = null) {
    if (!treatmentId || !clinicalRole) return []
    try {
      const data = await gql(COMMISSION_RULE_CONFLICTS_QUERY, {
        treatmentId, clinicalRole, excludeRuleId,
      })
      return data.commissionRuleConflicts || []
    } catch {
      return []
    }
  }

  // ── Breakdown & Override ────────────────────────────────────────────────────

  async function fetchBreakdown(userId, dateFrom, dateTo) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(COMMISSION_BREAKDOWN_QUERY, { userId, dateFrom, dateTo })
      breakdown.value = data.commissionBreakdown
    } catch (e) {
      error.value = e.message
      breakdown.value = []
    } finally {
      loading.value = false
    }
  }

  async function fetchMyCommissions(dateFrom, dateTo) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(MY_COMMISSIONS_QUERY, { dateFrom, dateTo })
      myCommissions.value = data.myCommissions
    } catch (e) {
      error.value = e.message
      myCommissions.value = []
    } finally {
      loading.value = false
    }
  }

  async function overrideCommission(commissionId, overrideAmountCents, reason) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(OVERRIDE_COMMISSION_MUTATION, {
        input: { commissionId, overrideAmountCents, reason },
      })
      return data.overrideCommission
    } catch (e) {
      error.value = e.message
      throw e
    } finally {
      loading.value = false
    }
  }

  return {
    breakdown, myCommissions, rules, loading, rulesLoading, error,
    fetchBreakdown, fetchMyCommissions, overrideCommission,
    fetchRules, createRule, updateRule, deactivateRule, checkConflicts,
  }
})
