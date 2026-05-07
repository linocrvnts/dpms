import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

const PATIENTS_QUERY = `
  query Patients($filter: PatientFilter) {
    patients(filter: $filter) {
      total page pageSize
      items {
        id firstName middleName lastName suffix nickname
        dateOfBirth gender civilStatus religion nationality
        address phone email
        school company occupation officePhone
        emergencyContactName emergencyContactRelationship emergencyContactPhone
        referredByName referredByPhone
        photoUrl photoThumbnailUrl
        status createdAt updatedAt
      }
    }
  }
`

const CREATE_MUTATION = `
  mutation CreatePatient($input: CreatePatientInput!) {
    createPatient(input: $input) {
      id firstName middleName lastName nickname
      dateOfBirth gender civilStatus religion nationality
      address phone email
      school company occupation officePhone
      emergencyContactName emergencyContactRelationship emergencyContactPhone
      referredByName referredByPhone
      status createdAt updatedAt
    }
  }
`

const UPDATE_MUTATION = `
  mutation UpdatePatient($id: UUID!, $input: UpdatePatientInput!) {
    updatePatient(id: $id, input: $input) {
      id firstName middleName lastName nickname
      dateOfBirth gender civilStatus religion nationality
      address phone email
      school company occupation officePhone
      emergencyContactName emergencyContactRelationship emergencyContactPhone
      referredByName referredByPhone
      status createdAt updatedAt
    }
  }
`

const ARCHIVE_MUTATION = `
  mutation ArchivePatient($id: UUID!) {
    archivePatient(id: $id)
  }
`

const DUPLICATE_CHECK_QUERY = `
  query CheckDuplicatePatients($input: DuplicateCheckInput!) {
    checkDuplicatePatients(input: $input) {
      id firstName lastName dateOfBirth phone status
    }
  }
`

export const usePatientsStore = defineStore('patients', () => {
  const patients  = ref([])
  const total     = ref(0)
  const page      = ref(1)
  const pageSize  = ref(20)
  const loading   = ref(false)
  const error     = ref('')

  async function fetchPatients(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      // Strip false-y completion filters so the backend treats them as "no filter"
      const clean = { page: page.value, pageSize: pageSize.value, ...filter }
      if (!clean.missingMedicalHistory) delete clean.missingMedicalHistory
      if (!clean.missingConsent)        delete clean.missingConsent

      const data = await gql(PATIENTS_QUERY, { filter: clean })
      patients.value = data.patients.items
      total.value    = data.patients.total
      page.value     = data.patients.page
      pageSize.value = data.patients.pageSize
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  async function createPatient(input) {
    const data = await gql(CREATE_MUTATION, { input })
    await fetchPatients()
    return data.createPatient
  }

  async function updatePatient(id, input) {
    const data = await gql(UPDATE_MUTATION, { id, input })
    const idx = patients.value.findIndex(p => p.id === id)
    if (idx !== -1) patients.value[idx] = data.updatePatient
    return data.updatePatient
  }

  async function archivePatient(id) {
    await gql(ARCHIVE_MUTATION, { id })
    await fetchPatients()
  }

  /**
   * Check for potential duplicate patients before creation.
   * Returns an array of candidates (max 5). Empty array = no duplicates.
   */
  async function checkDuplicates({ firstName, lastName, dateOfBirth, phone }) {
    try {
      const data = await gql(DUPLICATE_CHECK_QUERY, {
        input: {
          firstName:   firstName?.trim() || '',
          lastName:    lastName?.trim() || '',
          dateOfBirth: dateOfBirth || null,
          phone:       phone || null,
        },
      })
      return data.checkDuplicatePatients ?? []
    } catch {
      // Non-fatal — if the check fails, allow creation to proceed
      return []
    }
  }

  return { patients, total, page, pageSize, loading, error, fetchPatients, createPatient, updatePatient, archivePatient, checkDuplicates }
})
