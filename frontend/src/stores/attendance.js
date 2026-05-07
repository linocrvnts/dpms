import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const ATTENDANCE_LOGS_QUERY = `
  query AttendanceLogs($filter: AttendanceFilter) {
    attendanceLogs(filter: $filter) {
      id userId date status notes staffName createdAt
    }
  }
`

const DAILY_RATES_QUERY = `
  query StaffDailyRates($userId: UUID) {
    staffDailyRates(userId: $userId) {
      id userId dailyRateCents effectiveFrom effectiveTo notes staffName createdAt
    }
  }
`

const SET_ATTENDANCE_MUTATION = `
  mutation SetAttendance($input: SetAttendanceInput!) {
    setAttendance(input: $input) {
      id userId date status notes staffName
    }
  }
`

const BATCH_SET_ATTENDANCE_MUTATION = `
  mutation BatchSetAttendance($date: NaiveDate!, $entries: [BatchAttendanceEntry!]!) {
    batchSetAttendance(date: $date, entries: $entries) {
      id userId date status notes staffName
    }
  }
`

const SET_DAILY_RATE_MUTATION = `
  mutation SetStaffDailyRate($input: SetStaffDailyRateInput!) {
    setStaffDailyRate(input: $input) {
      id userId dailyRateCents effectiveFrom effectiveTo notes staffName createdAt
    }
  }
`

const DELETE_ATTENDANCE_MUTATION = `
  mutation DeleteAttendance($userId: UUID!, $date: NaiveDate!) {
    deleteAttendance(userId: $userId, date: $date)
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useAttendanceStore = defineStore('attendance', () => {
  const logs      = ref([])
  const rates     = ref([])
  const loading   = ref(false)
  const error     = ref('')

  async function fetchLogs(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(ATTENDANCE_LOGS_QUERY, { filter })
      logs.value = data.attendanceLogs
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  async function fetchRates(userId = null) {
    try {
      const data = await gql(DAILY_RATES_QUERY, { userId })
      rates.value = data.staffDailyRates
    } catch (e) {
      error.value = e.message
    }
  }

  async function setAttendance(input) {
    const data = await gql(SET_ATTENDANCE_MUTATION, { input })
    return data.setAttendance
  }

  async function batchSetAttendance(date, entries) {
    const data = await gql(BATCH_SET_ATTENDANCE_MUTATION, { date, entries })
    return data.batchSetAttendance
  }

  async function setDailyRate(input) {
    const data = await gql(SET_DAILY_RATE_MUTATION, { input })
    await fetchRates()
    return data.setStaffDailyRate
  }

  async function deleteAttendance(userId, date) {
    await gql(DELETE_ATTENDANCE_MUTATION, { userId, date })
  }

  return {
    logs, rates, loading, error,
    fetchLogs, fetchRates,
    setAttendance, batchSetAttendance, deleteAttendance, setDailyRate,
  }
})
