import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const APPOINTMENTS_QUERY = `
  query Appointments($filter: AppointmentFilter) {
    appointments(filter: $filter) {
      total page pageSize
      items {
        id branchId patientId dentistId treatmentId
        date startTime durationMinutes status notes
        patientName dentistName treatmentName branchName
        unverifiedName unverifiedPhone patientResolutionStatus
        createdAt updatedAt
      }
    }
  }
`

const CREATE_MUTATION = `
  mutation CreateAppointment($input: CreateAppointmentInput!) {
    createAppointment(input: $input) {
      id branchId patientId dentistId treatmentId
      date startTime durationMinutes status notes
      patientName dentistName treatmentName branchName
      unverifiedName unverifiedPhone patientResolutionStatus
      createdAt updatedAt
    }
  }
`

const UPDATE_MUTATION = `
  mutation UpdateAppointment($id: UUID!, $input: UpdateAppointmentInput!) {
    updateAppointment(id: $id, input: $input) {
      id branchId patientId dentistId treatmentId
      date startTime durationMinutes status notes
      patientName dentistName treatmentName branchName
      unverifiedName unverifiedPhone patientResolutionStatus
      createdAt updatedAt
    }
  }
`

const CANCEL_MUTATION = `
  mutation CancelAppointment($id: UUID!) {
    cancelAppointment(id: $id)
  }
`

const RESOLVE_MUTATION = `
  mutation ResolveUnverifiedAppointment($id: UUID!, $input: ResolveUnverifiedInput!) {
    resolveUnverifiedAppointment(id: $id, input: $input) {
      id branchId patientId dentistId treatmentId
      date startTime durationMinutes status notes
      patientName dentistName treatmentName branchName
      unverifiedName unverifiedPhone patientResolutionStatus
      createdAt updatedAt
    }
  }
`

const AVAILABLE_SLOTS_QUERY = `
  query AvailableSlots($input: AvailableSlotsInput!) {
    availableSlots(input: $input) {
      startTime endTime state
      overlaps { appointmentId patientName dentistName startTime endTime }
    }
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useAppointmentsStore = defineStore('appointments', () => {
  const appointments = ref([])
  const total        = ref(0)
  const page         = ref(1)
  const pageSize     = ref(20)
  const loading      = ref(false)
  const error        = ref('')

  async function fetchAppointments(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(APPOINTMENTS_QUERY, {
        filter: { page: page.value, pageSize: pageSize.value, ...filter },
      })
      appointments.value = data.appointments.items
      total.value        = data.appointments.total
      page.value         = data.appointments.page
      pageSize.value     = data.appointments.pageSize
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  async function createAppointment(input) {
    const data = await gql(CREATE_MUTATION, { input })
    await fetchAppointments()
    return data.createAppointment
  }

  async function updateAppointment(id, input) {
    const data = await gql(UPDATE_MUTATION, { id, input })
    const idx = appointments.value.findIndex(a => a.id === id)
    if (idx !== -1) appointments.value[idx] = data.updateAppointment
    return data.updateAppointment
  }

  async function cancelAppointment(id) {
    await gql(CANCEL_MUTATION, { id })
    const idx = appointments.value.findIndex(a => a.id === id)
    if (idx !== -1) appointments.value[idx].status = 'CANCELLED'
  }

  async function resolveUnverifiedAppointment(id, input) {
    const data = await gql(RESOLVE_MUTATION, { id, input })
    const idx = appointments.value.findIndex(a => a.id === id)
    if (idx !== -1) appointments.value[idx] = data.resolveUnverifiedAppointment
    return data.resolveUnverifiedAppointment
  }

  async function fetchAvailableSlots(input) {
    const data = await gql(AVAILABLE_SLOTS_QUERY, { input })
    return data.availableSlots ?? []
  }

  return {
    appointments, total, page, pageSize, loading, error,
    fetchAppointments, createAppointment, updateAppointment, cancelAppointment,
    resolveUnverifiedAppointment, fetchAvailableSlots,
  }
})
