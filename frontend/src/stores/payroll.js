import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const DAILY_SUMMARIES_QUERY = `
  query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
    dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) {
      date
      totalCollectedCents
      cashCollectedCents gcashCollectedCents transferCollectedCents cardCollectedCents
      totalExpensesCents totalInternalTransfersCents netCashCents
    }
  }
`

const PAYROLL_SUMMARY_QUERY = `
  query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
    payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
      periodFrom periodTo
      totalBaseSalaryCents totalCommissionCents totalPayrollCents
      entries {
        userId staffName role
        daysWorked daysAbsent daysPaidLeave daysUnpaidLeave payableDays
        dailyRateCents baseSalaryCents commissionCents commissionCount totalPayCents
      }
    }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const usePayrollStore = defineStore('payroll', () => {
  const dailySummaries = ref([])
  const payroll        = ref(null)
  const loading        = ref(false)
  const error          = ref('')

  async function fetchDailySummaries(dateFrom, dateTo) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(DAILY_SUMMARIES_QUERY, { dateFrom, dateTo })
      dailySummaries.value = data.dailySummaries
    } catch (e) {
      error.value = e.message
      dailySummaries.value = []
    } finally {
      loading.value = false
    }
  }

  async function fetchPayroll(dateFrom, dateTo) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(PAYROLL_SUMMARY_QUERY, { dateFrom, dateTo })
      payroll.value = data.payrollSummary
    } catch (e) {
      error.value = e.message
      payroll.value = null
    } finally {
      loading.value = false
    }
  }

  return {
    dailySummaries, payroll, loading, error,
    fetchDailySummaries, fetchPayroll,
  }
})
