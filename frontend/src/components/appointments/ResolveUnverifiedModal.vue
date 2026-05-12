<template>
  <AppModal
    id="modal-resolve-unverified"
    title="Resolve Unverified Patient"
    v-model="visible"
    size="lg"
  >
    <!-- Error -->
    <div v-if="error" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ error }}</div>
      <a class="btn-close" @click="error = ''" aria-label="close"></a>
    </div>

    <!-- Unverified patient info -->
    <div v-if="appointment" class="card card-body bg-muted-lt mb-3">
      <div class="row g-2">
        <div class="col-auto">
          <span class="avatar bg-orange-lt">
            <i class="ti ti-user"></i>
          </span>
        </div>
        <div class="col">
          <div class="fw-medium">{{ appointment.unverifiedName }}</div>
          <div v-if="appointment.unverifiedPhone" class="text-secondary small">
            {{ formatPhone(appointment.unverifiedPhone) }}
          </div>
        </div>
        <div class="col-auto">
          <span class="badge bg-orange-lt">Unverified</span>
        </div>
      </div>
    </div>

    <!-- Patient search -->
    <div class="mb-3">
      <label class="form-label" for="resolve-search">Search patient to link</label>
      <RemoteSearchSelect
        v-model="selectedPatientId"
        :search-fn="patientSearchFn"
        :fetch-fn="patientFetchFn"
        :label-fn="p => `${p.firstName} ${p.lastName}`"
        value-field="id"
        placeholder="Search patients…"
        input-id="resolve-search"
        @select="onPatientSelected"
      />
    </div>

    <!-- Link button -->
    <div v-if="selectedPatientId" class="d-flex justify-content-end mb-3">
      <button
        type="button"
        class="btn btn-primary"
        :disabled="linking"
        @click="linkSelected"
      >
        <span v-if="linking" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-link me-1"></i>Link Patient
      </button>
    </div>

    <template #footer-actions>
      <button
        type="button"
        class="btn btn-outline-primary"
        @click="createNewPatient"
      >
        <i class="icon ti ti-user-plus me-1"></i>Create New Patient
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useAppointmentsStore } from '@/stores/appointments'
import AppModal from '@/components/ui/AppModal.vue'
import RemoteSearchSelect from '@/components/ui/RemoteSearchSelect.vue'
import { gql } from '@/lib/gqlClient'
import { formatPhone } from '@/lib/formatPhone'

const props = defineProps({
  appointment: { type: Object, default: null },
  show:        { type: Boolean, default: false },
})

const emit = defineEmits(['close', 'resolved'])

const router = useRouter()
const store  = useAppointmentsStore()

const visible           = ref(false)
const selectedPatientId = ref(null)
const selectedPatient   = ref(null)
const linking           = ref(false)
const error             = ref('')

// ── Patient search/fetch for RemoteSearchSelect ─────────────────────────────
const PATIENT_SEARCH_QUERY = `
  query PatientSearch($filter: PatientFilter) {
    patients(filter: $filter) {
      total page pageSize
      items { id firstName lastName phone }
    }
  }
`

const PATIENT_FETCH_QUERY = `
  query PatientFetch($id: UUID!) {
    patient(id: $id) { id firstName lastName phone }
  }
`

async function patientSearchFn(query, page, pageSize) {
  const data = await gql(PATIENT_SEARCH_QUERY, {
    filter: { search: query, page, pageSize },
  })
  return data.patients
}

async function patientFetchFn(id) {
  const data = await gql(PATIENT_FETCH_QUERY, { id })
  return data.patient ?? null
}

// ── Sync visible with show prop ─────────────────────────────────────────────
watch(() => props.show, (val) => {
  visible.value = val
  if (val) {
    selectedPatientId.value = null
    selectedPatient.value   = null
    error.value             = ''
    linking.value           = false
  }
})

watch(visible, (val) => {
  if (!val) emit('close')
})

// ── Selection + linking ─────────────────────────────────────────────────────
function onPatientSelected(patient) {
  selectedPatient.value = patient
}

async function linkSelected() {
  if (!props.appointment || !selectedPatientId.value) return
  linking.value = true
  error.value   = ''
  try {
    await store.resolveUnverifiedAppointment(props.appointment.id, {
      patientId: selectedPatientId.value,
    })
    emit('resolved')
    visible.value = false
  } catch (e) {
    error.value = e.message
  } finally {
    linking.value = false
  }
}

// ── Create new patient ──────────────────────────────────────────────────────
function createNewPatient() {
  const query = {}
  if (props.appointment?.id) {
    query.resolveAppointmentId = props.appointment.id
  }
  if (props.appointment?.unverifiedName) {
    query.prefillFirstName = props.appointment.unverifiedName
  }
  if (props.appointment?.unverifiedPhone) {
    query.prefillPhone = props.appointment.unverifiedPhone
  }
  visible.value = false
  router.push({ name: 'patient-new', query })
}
</script>
