import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const ENTRIES_QUERY = `
  query CashRegisterEntries($filter: CashRegisterFilter) {
    cashRegisterEntries(filter: $filter) {
      total page pageSize
      items {
        id branchId entryType category
        amountCents description referenceType referenceId source movementNature
        date recordedBy recordedByName voidedAt createdAt
      }
    }
  }
`

const SUMMARY_QUERY = `
  query CashRegisterSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!, $branchId: UUID) {
    cashRegisterSummary(dateFrom: $dateFrom, dateTo: $dateTo, branchId: $branchId) {
      dateFrom dateTo
      totalCashInCents totalExpensesCents totalInternalTransfersCents
      totalCashOutCents netCashCents
      pettyCashBalanceCents
    }
  }
`

const PETTY_CASH_QUERY = `
  query PettyCashFund($branchId: UUID) {
    pettyCashFund(branchId: $branchId) {
      id branchId balanceCents replenishmentAmountCents lastReconciledAt updatedAt
    }
  }
`

const RECORD_CASH_OUT_MUTATION = `
  mutation RecordCashOut($input: RecordCashOutInput!) {
    recordCashOut(input: $input) {
      id entryType category amountCents description source date recordedByName createdAt
    }
  }
`

const RECORD_CASH_IN_MUTATION = `
  mutation RecordCashIn($input: RecordCashInInput!) {
    recordCashIn(input: $input) {
      id entryType category amountCents description source date recordedByName createdAt
    }
  }
`

const RECONCILE_MUTATION = `
  mutation ReconcilePettyCash($input: ReconcilePettyCashInput!) {
    reconcilePettyCash(input: $input) {
      id branchId balanceCents replenishmentAmountCents lastReconciledAt updatedAt
    }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useCashRegisterStore = defineStore('cashRegister', () => {
  const entries      = ref([])
  const total        = ref(0)
  const page         = ref(1)
  const pageSize     = ref(50)
  const summary      = ref(null)
  const pettyCash    = ref(null)
  const loading      = ref(false)
  const error        = ref('')

  // ── Entries ─────────────────────────────────────────────────────────────────
  async function fetchEntries(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(ENTRIES_QUERY, {
        filter: { page: page.value, pageSize: pageSize.value, ...filter },
      })
      entries.value  = data.cashRegisterEntries.items
      total.value    = data.cashRegisterEntries.total
      page.value     = data.cashRegisterEntries.page
      pageSize.value = data.cashRegisterEntries.pageSize
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  // ── Summary ──────────────────────────────────────────────────────────────────
  async function fetchSummary(dateFrom, dateTo, branchId = null) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(SUMMARY_QUERY, { dateFrom, dateTo, branchId })
      summary.value = data.cashRegisterSummary
    } catch (e) {
      error.value = e.message
      summary.value = null
    } finally {
      loading.value = false
    }
  }

  // ── Petty cash ───────────────────────────────────────────────────────────────
  async function fetchPettyCash(branchId = null) {
    try {
      const data = await gql(PETTY_CASH_QUERY, { branchId })
      pettyCash.value = data.pettyCashFund
    } catch (e) {
      error.value = e.message
    }
  }

  // ── Mutations ────────────────────────────────────────────────────────────────
  async function recordCashOut(input) {
    const data = await gql(RECORD_CASH_OUT_MUTATION, { input })
    return data.recordCashOut
  }

  async function recordCashIn(input) {
    const data = await gql(RECORD_CASH_IN_MUTATION, { input })
    return data.recordCashIn
  }

  async function reconcilePettyCash(input) {
    const data = await gql(RECONCILE_MUTATION, { input })
    pettyCash.value = data.reconcilePettyCash
    return data.reconcilePettyCash
  }

  return {
    entries, total, page, pageSize,
    summary, pettyCash, loading, error,
    fetchEntries, fetchSummary, fetchPettyCash,
    recordCashOut, recordCashIn, reconcilePettyCash,
  }
})
