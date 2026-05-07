<template>
  <PageHeader :title="patientFullName">
    <template #pretitle>
      <RouterLink :to="{ name: 'patients' }" class="text-decoration-none text-secondary">
        <i class="icon ti ti-arrow-left me-1"></i>Patients
      </RouterLink>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Loading -->
      <div v-if="loadingPatient" class="text-center text-secondary py-5">
        <div class="spinner-border" role="status"></div>
      </div>

      <!-- Duplicate banner -->
      <div v-if="!loadingPatient && dupCandidates.length > 0" class="alert alert-warning alert-dismissible mb-3" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
        <div>
          <strong>Possible duplicate record found.</strong>
          This patient has {{ dupCandidates.length }} pending duplicate candidate{{ dupCandidates.length > 1 ? 's' : '' }}.
          <RouterLink :to="{ name: 'patients', query: { tab: 'duplicates' } }" class="alert-link ms-1">
            Review
          </RouterLink>
        </div>
        <a class="btn-close" @click="dupCandidates = []" aria-label="close"></a>
      </div>

      <div v-if="!loadingPatient" class="row">

        <!-- ── Tab nav (desktop/tablet) ─────────────────────────────────── -->
        <div class="col-md-3 d-none d-md-block">
          <div class="card">
            <div class="card-body">
              <div class="list-group list-group-transparent">
                <a v-for="tab in tabs" :key="tab.id"
                   href="#"
                   class="list-group-item list-group-item-action d-flex align-items-center gap-2"
                   :class="{ active: activeTab === tab.id }"
                   @click.prevent="switchTab(tab.id)">
                  <i :class="`icon ti ti-${tab.icon}`"></i>
                  <span class="flex-fill">{{ tab.label }}</span>
                  <!-- Completion indicator — count badge for records/attachments tab, check/clock for others -->
                  <template v-if="tab.id === 'records'">
                    <span v-if="trRecords.length > 0"
                          class="badge badge-sm bg-primary-lt">{{ trRecords.length }}</span>
                  </template>
                  <template v-else-if="tab.id === 'plans'">
                    <span v-if="trPatientPlans.length > 0"
                          class="badge badge-sm bg-primary-lt">{{ trPatientPlans.length }}</span>
                  </template>
                  <template v-else-if="tab.id === 'attachments'">
                    <span v-if="attachmentCount > 0"
                          class="badge badge-sm bg-primary-lt">{{ attachmentCount }}</span>
                  </template>
                  <template v-else-if="tab.id === 'notes'">
                    <span v-if="noteCount > 0"
                          class="badge badge-sm bg-primary-lt">{{ noteCount }}</span>
                  </template>
                  <template v-else>
                    <i v-if="tabDone(tab.id)"
                       class="icon ti ti-circle-check text-success ms-auto"></i>
                    <i v-else-if="tab.id !== 'info'"
                       class="icon ti ti-clock text-warning ms-auto"></i>
                  </template>
                </a>
              </div>
            </div>
          </div>
        </div>

        <!-- ── Section selector (mobile only) ──────────────────────────── -->
        <div class="col-12 d-md-none mb-3">
          <label class="form-label" for="mobile-section-select">Section</label>
          <select
            id="mobile-section-select"
            class="form-select"
            :value="activeTab"
            @change="switchTab($event.target.value)"
          >
            <option v-for="tab in tabs" :key="tab.id" :value="tab.id">
              {{ tab.label }}
            </option>
          </select>
        </div>

        <!-- ── Tab content ──────────────────────────────────────────────── -->
        <div class="col-md-9" :key="activeTab">

          <!-- Tab loading indicator -->
          <div v-if="tabLoading" class="card">
            <div class="card-body text-center text-secondary py-5">
              <div class="spinner-border spinner-border-sm me-2" role="status"></div>
              Loading {{ currentTab?.label?.toLowerCase() }}…
            </div>
          </div>

          <!-- ── Patient information ──────────────────────────────────── -->
          <form v-else-if="activeTab === 'info'"
                id="edit-info-form" @submit.prevent="onSaveInfo" novalidate>
            <!-- Success -->
            <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-check"></i></div>
              <div>Changes saved.</div>
              <a class="btn-close" @click="saved = false" aria-label="close"></a>
            </div>
            <!-- Error -->
            <div v-if="saveError" class="alert alert-danger alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
              <div>{{ saveError }}</div>
              <a class="btn-close" @click="saveError = ''" aria-label="close"></a>
            </div>
            <PatientInfoFields
              :form="form" :v="v"
              :phone-input="phoneInput"
              :office-phone-input="officePhoneInput"
              :ec-phone-input="ecPhoneInput"
              :ref-phone-input="refPhoneInput"
              :phone-placeholder="phonePlaceholder"
              :email-placeholder="emailPlaceholder"
              :photo-url="photoUrl"
              :photo-thumbnail-url="photoThumbnailUrl"
              :is-photo-uploading="photoUploader.isUploading.value"
              :photo-upload-progress="photoUploader.progress.value"
              @update:photo-file="onPhotoFileChange"
              @remove-photo="onRemovePhoto"
            />
            <div class="d-flex justify-content-end mt-3">
              <button type="submit" class="btn btn-primary" :disabled="saving">
                <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                <i v-else class="icon ti ti-device-floppy me-1"></i>
                Save Changes
              </button>
            </div>
          </form>

          <!-- ── Medical history ──────────────────────────────────────── -->
          <form v-else-if="activeTab === 'medical'"
                id="edit-medical-form" @submit.prevent="onSaveMedical" novalidate>
            <!-- Success -->
            <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-check"></i></div>
              <div>Changes saved.</div>
              <a class="btn-close" @click="saved = false" aria-label="close"></a>
            </div>
            <!-- Error -->
            <div v-if="saveError" class="alert alert-danger alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
              <div>{{ saveError }}</div>
              <a class="btn-close" @click="saveError = ''" aria-label="close"></a>
            </div>
            <div class="card">
              <div class="card-header">
                <h3 class="card-title">Medical History</h3>
                <div class="card-options"><span class="text-warning small">Recommended</span></div>
              </div>
              <div class="card-body">
                <MedicalHistoryFields ref="medicalHistoryFieldsRef" :mh="mh" :phone-placeholder="phonePlaceholder" />
              </div>
              <div class="card-footer">
                <div class="btn-list justify-content-end">
                  <button type="submit" class="btn btn-primary"
                          :disabled="saving || !medicalHistoryFieldsRef?.isValid">
                    <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                    <i v-else class="icon ti ti-device-floppy me-1"></i>
                    Save Changes
                  </button>
                </div>
              </div>
            </div>
          </form>

          <!-- ── Dental history ────────────────────────────────────────── -->
          <form v-else-if="activeTab === 'dental'"
                id="edit-dental-form" @submit.prevent="onSaveDental" novalidate>
            <!-- Success -->
            <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-check"></i></div>
              <div>Changes saved.</div>
              <a class="btn-close" @click="saved = false" aria-label="close"></a>
            </div>
            <!-- Error -->
            <div v-if="saveError" class="alert alert-danger alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
              <div>{{ saveError }}</div>
              <a class="btn-close" @click="saveError = ''" aria-label="close"></a>
            </div>
            <div class="card">
              <div class="card-header">
                <h3 class="card-title">Dental History</h3>
              </div>
              <div class="card-body">
                <DentalHistoryFields :dh="dh" />
              </div>
              <div class="card-footer">
                <div class="btn-list justify-content-end">
                  <button type="submit" class="btn btn-primary" :disabled="saving">
                    <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                    <i v-else class="icon ti ti-device-floppy me-1"></i>
                    Save Changes
                  </button>
                </div>
              </div>
            </div>
          </form>

          <!-- ── Informed consent ──────────────────────────────────────── -->
          <div v-else-if="activeTab === 'consent'" class="card">
            <div class="card-header">
              <h3 class="card-title">Informed Consent</h3>
            </div>
            <div class="card-body">
              <InformedConsentFields
                ref="consentFieldsRef"
                :patient-id="route.params.id"
                :saving="saving"
                :trigger-reload="consentReloadKey"
                @sign="onConsentSign"
              />
            </div>
            <div v-if="consentFieldsRef && !consentFieldsRef.allSigned" class="card-footer">
              <div class="btn-list justify-content-end">
                <button type="button" class="btn btn-primary"
                        :disabled="saving || !consentFieldsRef?.canSubmit"
                        @click="consentFieldsRef?.submitConsent()">
                  <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-writing me-1"></i>
                  Submit Consent
                </button>
              </div>
            </div>
          </div>

          <!-- ── Charting ───────────────────────────────────────────────── -->
          <form v-else-if="activeTab === 'charting'"
                id="edit-charting-form" @submit.prevent="onSaveChart" novalidate>
            <!-- Success -->
            <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-check"></i></div>
              <div>Changes saved.</div>
              <a class="btn-close" @click="saved = false" aria-label="close"></a>
            </div>
            <!-- Error -->
            <div v-if="saveError" class="alert alert-danger alert-dismissible mb-4" role="alert">
              <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
              <div>{{ saveError }}</div>
              <a class="btn-close" @click="saveError = ''" aria-label="close"></a>
            </div>
            <div class="card">
              <div class="card-header">
                <h3 class="card-title">Dental Chart</h3>
              </div>
              <div class="card-body">
                <DentalChartFields :chart="chart" :notes="chartNotes" @update:notes="v => chartNotes = v" />
              </div>
              <div class="card-footer">
                <div class="btn-list justify-content-end">
                  <button type="submit" class="btn btn-primary" :disabled="saving">
                    <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                    <i v-else class="icon ti ti-device-floppy me-1"></i>
                    Save Changes
                  </button>
                </div>
              </div>
            </div>
          </form>

          <!-- ── Treatment Records ─────────────────────────────────────── -->
          <div v-else-if="activeTab === 'records'">
            <div class="card">
              <div class="card-header">
                <h3 class="card-title">Treatment Records</h3>
                <div class="card-options">
                  <button class="btn btn-primary btn-sm" @click="openTrCreate">
                    <i class="icon ti ti-plus me-1"></i>New Record
                  </button>
                </div>
              </div>
              <div v-if="trRecords.length === 0" class="card-body text-center text-secondary py-5">
                No treatment records yet.
              </div>
              <div v-else class="table-responsive">
                <table class="table table-vcenter table-hover table-nowrap card-table">
                  <thead>
                    <tr>
                      <th>Date</th>
                      <th>Procedures</th>
                      <th>Dentist/s</th>
                      <th class="text-end">Charged</th>
                      <th>Invoice</th>
                      <th class="w-1"></th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="r in trRecords" :key="r.id"
                        class="cursor-pointer" @click="openTrEdit(r)">
                      <td>{{ formatDate(r.date) }}</td>
                      <td>
                        <div v-for="(l, i) in r.lines" :key="i" class="small">
                          <span v-if="formatTeeth(l.toothNumbers) !== '—'" class="text-secondary me-1">{{ formatTeeth(l.toothNumbers) }}</span>
                          {{ l.procedureName ?? '—' }}
                        </div>
                      </td>
                      <td>
                        <div v-for="d in r.dentists" :key="d.dentistName" class="small">
                          {{ d.dentistName }}
                        </div>
                        <span v-if="!r.dentists?.length">—</span>
                      </td>
                      <td class="text-end">{{ formatMoney(r.totalChargedCents) }}</td>
                      <td>
                        <span v-if="r.invoiceId" class="badge bg-success-lt">Invoiced</span>
                        <span v-else class="badge bg-warning-lt">Not invoiced</span>
                      </td>
                      <td @click.stop>
                        <TableDropdown>
                          <a href="#" class="dropdown-item" @click.prevent="openTrEdit(r)">
                            <i class="icon ti ti-edit me-2"></i>Edit
                          </a>
                          <a v-if="!r.invoiceId" href="#" class="dropdown-item"
                             @click.prevent="generateInvoice(r)">
                            <i class="icon ti ti-file-invoice me-2"></i>Generate Invoice
                          </a>
                          <a v-else href="#" class="dropdown-item disabled"
                             @click.prevent>
                            <i class="icon ti ti-file-check me-2"></i>Invoice generated
                          </a>
                        </TableDropdown>
                      </td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </div>
          </div>

          <!-- ── Treatment Plans ──────────────────────────────────────── -->
          <TreatmentPlansTab v-else-if="activeTab === 'plans'" :patient-id="route.params.id" />

          <!-- ── Attachments ───────────────────────────────────────────── -->
          <PatientAttachments v-else-if="activeTab === 'attachments'" :patient-id="route.params.id" />

          <!-- ── Notes ─────────────────────────────────────────────────── -->
          <PatientNotes v-else-if="activeTab === 'notes'" :patient-id="route.params.id" />

          <!-- ── Coming soon tabs ─────────────────────────────────────── -->
          <div v-else class="card">
            <div class="card-body text-center text-secondary py-5">
              <i class="icon ti ti-settings" style="font-size:3rem;opacity:.3;"></i>
              <div class="mt-2">{{ currentTab?.label }} — coming soon.</div>
            </div>
          </div>

        </div>
      </div>
    </div>
  </div>

  <!-- ── Treatment Record Modal (unverified patient flow) ──────────────────────────── -->
  <TreatmentRecordModal
    v-model="showTrModal"
    :editing-id="trEditingId"
    :prefill="trPrefill"
    :locked-patient-id="trEditingId ? null : route.params.id"
    :patients="[]"
    :dentists="trDentists"
    :treatments="trTreatments"
    :patient-plans="trPatientPlans"
    @saved="onTrSaved"
  />
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { useRoute, RouterLink } from 'vue-router'
import PageHeader from '@/components/ui/PageHeader.vue'
import { usePatientDuplicatesStore } from '@/stores/patientDuplicates'
import PatientInfoFields from '@/components/patients/PatientInfoFields.vue'
import MedicalHistoryFields from '@/components/patients/MedicalHistoryFields.vue'
import DentalHistoryFields from '@/components/patients/DentalHistoryFields.vue'
import DentalChartFields from '@/components/patients/DentalChartFields.vue'
import InformedConsentFields from '@/components/patients/InformedConsentFields.vue'
import TreatmentRecordModal from '@/components/patients/TreatmentRecordModal.vue'
import TreatmentPlansTab from '@/components/patients/TreatmentPlansTab.vue'
import PatientAttachments from '@/components/patients/PatientAttachments.vue'
import PatientNotes from '@/components/patients/PatientNotes.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import { usePatientForm } from '@/composables/usePatientForm'
import { useFileUpload } from '@/composables/useFileUpload'
import { usePatientAssets } from '@/composables/usePatientAssets'
import { gql } from '@/lib/gqlClient'
import { useBillingStore } from '@/stores/billing'

const route = useRoute()
const dupStore = usePatientDuplicatesStore()

// ── Duplicate candidates (for banner) ─────────────────────────────────────────
const dupCandidates = ref([])

async function loadDupCandidates() {
  await dupStore.fetchCandidatesForPatient(route.params.id)
  dupCandidates.value = dupStore.patientCandidates
}

const phonePlaceholder = import.meta.env.VITE_PHONE_PLACEHOLDER || '+63 900 000 0000'
const emailPlaceholder = import.meta.env.VITE_EMAIL_PLACEHOLDER || 'you@example.com'

// ── Tabs ──────────────────────────────────────────────────────────────────────
const tabs = [
  { id: 'info',     label: 'Patient Information', icon: 'user'               },
  { id: 'medical',  label: 'Medical History',      icon: 'heart-rate-monitor' },
  { id: 'dental',   label: 'Dental History',       icon: 'dental'             },
  { id: 'consent',  label: 'Informed Consent',     icon: 'writing'            },
  { id: 'charting', label: 'Dental Chart',         icon: 'chart-dots'         },
  { id: 'records',  label: 'Treatment Records',    icon: 'clipboard-list'     },
  { id: 'plans',    label: 'Treatment Plans',      icon: 'list-check'         },
  { id: 'attachments', label: 'Attachments',       icon: 'paperclip'          },
  { id: 'notes',       label: 'Notes',             icon: 'notes'              },
]

const activeTab  = ref('info')
const saved      = ref(false)
const tabLoading = ref(false)

const currentTab = computed(() => tabs.find(t => t.id === activeTab.value))

function switchTab(id) {
  activeTab.value = id
  saved.value     = false
  saveError.value = ''
  // Reload only the data relevant to the target tab (not the full page)
  reloadTabData(id)
}

async function reloadTabData(id) {
  tabLoading.value = true
  try {
    if (id === 'records') {
      await loadTrRecords()
      if (!trDentists.value.length) loadTrRefs()
    } else if (id === 'plans') {
      // Plans tab manages its own loading internally
      tabLoading.value = false
    } else if (id === 'attachments') {
      // Attachments component manages its own loading internally
      tabLoading.value = false
      loadAttachmentCount()
    } else if (id === 'notes') {
      // Notes component manages its own loading internally
      tabLoading.value = false
      loadNoteCount()
    } else {
      // For form-based tabs, reload patient data
      await loadPatient({ silent: true })
    }
  } finally {
    tabLoading.value = false
  }
}

// Returns true if the tab's data is considered complete
function tabDone(id) {
  if (id === 'info')     return true  // always — patient exists
  if (id === 'medical')  return tabCompletion.medical
  if (id === 'dental')   return tabCompletion.dental
  if (id === 'consent')  return tabCompletion.consent
  if (id === 'charting') return tabCompletion.charting
  return false
}

// ── Form composable ───────────────────────────────────────────────────────────
const {
  form, mh, dh, chart, chartNotes, v,
  loadingPatient, saving, saveError,
  tabCompletion, photoUrl, photoThumbnailUrl, patientName,
  phoneInput, officePhoneInput, ecPhoneInput, refPhoneInput,
  loadPatient, reloadPhotoUrls, savePatientInfo, saveMedicalHistory, saveDentalHistory, saveDentalChart, signConsent,
} = usePatientForm(route.params.id)

// Seed from route query so the header never flickers on initial load
if (route.query.name) patientName.value = route.query.name

const patientFullName = computed(() => {
  if (patientName.value) return patientName.value
  if (loadingPatient.value) return '\u00A0'   // non-breaking space while loading
  return 'Edit Patient'
})

const { issuePatientAssetCookies } = usePatientAssets()

onMounted(() => {
  // Fire cookie issuance in the background — don't block the UI.
  // PatientPhotoUpload already handles 403 retry if cookies aren't ready yet.
  issuePatientAssetCookies()
  loadPatient()
  loadTrRecords()
  loadTrRefs()
  loadAttachmentCount()
  loadNoteCount()
  loadDupCandidates()
})

// ── Tab save handlers ─────────────────────────────────────────────────────────
async function onSaveInfo() {
  saved.value = false
  const ok = await savePatientInfo()
  if (ok) saved.value = true
}

// ── Patient photo upload ──────────────────────────────────────────────────────
const SET_PATIENT_PHOTO = `
  mutation SetPatientPhoto($patientId: UUID!, $key: String!) {
    setPatientPhoto(patientId: $patientId, key: $key)
  }
`

const REMOVE_PATIENT_PHOTO = `
  mutation RemovePatientPhoto($patientId: UUID!) {
    removePatientPhoto(patientId: $patientId)
  }
`

const photoUploader = useFileUpload()

async function onPhotoFileChange(file) {
  if (!file) return // Remove handled by component; no backend delete needed yet
  saving.value    = true
  saveError.value = ''
  try {
    await photoUploader.upload(file, 'patient-avatar', route.params.id)
    if (photoUploader.error.value) {
      saveError.value = photoUploader.error.value
      return
    }
    if (photoUploader.uploadedKey.value) {
      await gql(SET_PATIENT_PHOTO, { patientId: route.params.id, key: photoUploader.uploadedKey.value })
      photoUploader.reset()
      // Refresh only photo URLs — no full page reset
      await reloadPhotoUrls()
      saved.value = true
    }
  } catch (e) {
    saveError.value = e.message
  } finally {
    saving.value = false
  }
}

const removingPhoto = ref(false)

async function onRemovePhoto() {
  saving.value    = true
  saveError.value = ''
  removingPhoto.value = true
  try {
    await gql(REMOVE_PATIENT_PHOTO, { patientId: route.params.id })
    photoUrl.value          = null
    photoThumbnailUrl.value = null
    saved.value = true
  } catch (e) {
    saveError.value = e.message
    // Reload photo URLs to restore the preview if the delete failed
    await reloadPhotoUrls()
  } finally {
    saving.value = false
    removingPhoto.value = false
  }
}

async function onSaveMedical() {
  if (!medicalHistoryFieldsRef.value?.validate()) return
  saved.value = false
  const ok = await saveMedicalHistory()
  if (ok) { saved.value = true; tabCompletion.medical = true }
}

async function onSaveDental() {
  saved.value = false
  const ok = await saveDentalHistory()
  if (ok) { saved.value = true; tabCompletion.dental = true }
}

async function onSaveChart() {
  saved.value = false
  const ok = await saveDentalChart()
  if (ok) { saved.value = true; tabCompletion.charting = true }
}

const consentFieldsRef = ref(null)
const consentReloadKey = ref(0)
const medicalHistoryFieldsRef = ref(null)

async function onConsentSign({ templateId, signatures }) {
  saved.value = false
  const ok = await signConsent(route.params.id, templateId, signatures)
  if (ok) {
    saved.value = true
    tabCompletion.consent = true
    consentReloadKey.value++
  }
}

// ── Treatment Records (unverified patient flow) ──────────────────────────────────────────
const TR_QUERY = `
  query PatientTreatmentRecords($filter: TreatmentRecordFilter) {
    treatmentRecords(filter: $filter) {
      items {
        id patientId patientName appointmentId invoiceId
        date procedureNotes nextAppointmentDate
        totalChargedCents
        dentists { userId dentistName role }
        lines { id toothNumbers treatmentId procedureName amountChargedCents sortOrder }
      }
    }
  }
`
const REF_QUERY = `
  query TrEditRefs {
    staff(activeOnly: true) { id firstName lastName role }
    treatments(activeOnly: true) { id name category basePriceCents }
  }
`

const trRecords   = ref([])
const trLoading   = ref(false)
const trDentists  = ref([])

// ── Patient treatment plans (for linking in treatment record modal) ────────────
const trPatientPlans = ref([])

const PLANS_QUERY = `
  query PatientPlans($filter: TreatmentPlanFilter) {
    treatmentPlans(filter: $filter) {
      items {
        id patientId treatmentId toothNumbers
        estimatedSessions completedSessions status
        paymentMode sessionPriceCents treatmentName
      }
    }
  }
`

async function loadPatientPlans() {
  try {
    const data = await gql(PLANS_QUERY, { filter: { patientId: route.params.id, status: 'in_progress', pageSize: 100 } })
    trPatientPlans.value = data.treatmentPlans?.items ?? []
  } catch { trPatientPlans.value = [] }
}

// ── Attachment count (for sidebar badge) ──────────────────────────────────────
const attachmentCount = ref(0)

const ATTACHMENT_COUNT_QUERY = `
  query PatientAttachmentCount($filter: PatientAttachmentFilter!) {
    patientAttachments(filter: $filter) { id }
  }
`

async function loadAttachmentCount() {
  try {
    const data = await gql(ATTACHMENT_COUNT_QUERY, { filter: { patientId: route.params.id } })
    attachmentCount.value = data.patientAttachments?.length ?? 0
  } catch { attachmentCount.value = 0 }
}

// ── Notes count (for sidebar badge) ───────────────────────────────────────────
const noteCount = ref(0)

const NOTES_COUNT_QUERY = `
  query NotesCount($patientId: UUID!) {
    patientNotes(patientId: $patientId) { id }
  }
`

async function loadNoteCount() {
  try {
    const data = await gql(NOTES_COUNT_QUERY, { patientId: route.params.id })
    noteCount.value = data.patientNotes?.length ?? 0
  } catch { noteCount.value = 0 }
}
const trTreatments = ref([])
const showTrModal = ref(false)
const trEditingId = ref(null)
const trPrefill   = ref(null)

async function loadTrRecords() {
  trLoading.value = true
  try {
    const data = await gql(TR_QUERY, { filter: { patientId: route.params.id, pageSize: 100 } })
    trRecords.value = data.treatmentRecords.items ?? []
  } catch (e) {
    console.error('loadTrRecords error:', e.message)
    trRecords.value = []
  } finally {
    trLoading.value = false
  }
}

async function loadTrRefs() {
  try {
    const data = await gql(REF_QUERY)
    trDentists.value   = data.staff ?? []
    trTreatments.value = data.treatments ?? []
  } catch {}
  loadPatientPlans()
}

function openTrCreate() {
  trEditingId.value = null
  trPrefill.value   = null
  showTrModal.value = true
}

async function openTrEdit(r) {
  // Check if invoice has any payments
  let paidCents = 0
  if (r.invoiceId) {
    try {
      const data = await gql(`
        query InvoicePaid($id: UUID!) {
          invoice(id: $id) { paidCents }
        }
      `, { id: r.invoiceId })
      paidCents = data.invoice?.paidCents ?? 0
    } catch {}
  }

  trEditingId.value = r.id
  trPrefill.value = {
    _editing:            true,
    invoiceId:           r.invoiceId ?? null,
    paidCents,
    patientId:           r.patientId,
    patientName:         r.patientName ?? null,
    appointmentId:       r.appointmentId,
    date:                r.date,
    procedureNotes:      r.procedureNotes ?? '',
    nextAppointmentDate: r.nextAppointmentDate ?? '',
    dentists: r.dentists?.length
      ? r.dentists.map(d => ({ userId: d.userId ?? '', dentistName: d.dentistName, role: d.role }))
      : [{ userId: '', dentistName: '', role: 'primary' }],
    lines: r.lines?.length
      ? r.lines.map(l => ({
          toothNumbers:    l.toothNumbers,
          treatmentId:     l.treatmentId ?? '',
          procedureName:   l.procedureName ?? '',
          amountChargedCents: l.amountChargedCents,
        }))
      : null,
  }
  showTrModal.value = true
}

async function onTrSaved() {
  await loadTrRecords()
  loadPatientPlans()
}

async function generateInvoice(r) {
  try {
    const billingStore = useBillingStore()
    await billingStore.generateInvoice([r.id])
    await loadTrRecords()
  } catch (e) {
    console.error('generateInvoice error:', e.message)
  }
}

// Formatters for treatment records table
function formatDate(d) {
  if (!d) return '—'
  return new Date(d + 'T00:00:00').toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' })
}
function formatTeeth(json) {
  try { const a = JSON.parse(json || '[]'); return a.length ? a.join(', ') : '—' } catch { return '—' }
}
function formatMoney(cents) {
  if (cents == null) return '₱0.00'
  return '₱' + (cents / 100).toLocaleString('en-PH', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
}
</script>
