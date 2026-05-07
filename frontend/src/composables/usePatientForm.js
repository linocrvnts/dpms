/**
 * usePatientForm.js
 *
 * Shared composable for Add and Edit patient views.
 * Encapsulates all form state, phone inputs, load logic,
 * validation, and API calls so views stay thin.
 */
import { ref, reactive } from 'vue'
import { useRouter } from 'vue-router'
import { usePatientsStore } from '@/stores/patients'
import { usePhoneInput } from '@/composables/usePhoneInput'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const PATIENT_QUERY = `
  query Patient($id: UUID!) {
    patient(id: $id) {
      id firstName middleName lastName suffix nickname
      dateOfBirth gender civilStatus religion nationality
      address phone email
      emergencyContactName emergencyContactRelationship emergencyContactPhone
      school company occupation officePhone
      referredByName referredByPhone
      photoUrl photoThumbnailUrl
    }
    patientMedicalHistory(patientId: $id) {
      physicianName physicianSpecialty physicianAddress physicianContact
      inGoodHealth healthCondition
      underMedicalTreatment treatmentCondition
      hasSeriousIllness illnessDetails
      hasBeenHospitalized hospitalizationDetails
      takingMedications medicationsList
      usesTobacco usesDrugsAlcohol
      allergicLocalAnesthetic allergicPenicillin allergicAntibiotics
      allergicSulfaDrugs allergicAspirin allergicLatex allergiesOther
      bleedingTime bloodType bloodPressure
      isPregnant isNursing onBirthControl
      conditions conditionsOther
      signatureData
    }
    patientDentalHistory(patientId: $id) {
      previousDentist lastVisit
      consultationReason toothpasteBrand brushingFrequency
      receivedFluorides firstDentalVisit hadBadExperience
      difficultyBrushingChild familyMemberToothDecay
      dentalVisitFrequency snackingFrequency
      mealsSnacksConsistOf habits
      remarks
    }
    patientDentalChart(patientId: $id) {
      chartData notes
    }
    patientConsentSignatures(patientId: $id) {
      id
    }
  }
`

const UPSERT_MH_MUTATION = `
  mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
    upsertMedicalHistory(patientId: $patientId, input: $input) { patientId updatedAt }
  }
`

const UPSERT_DH_MUTATION = `
  mutation UpsertDentalHistory($patientId: UUID!, $input: UpsertDentalHistoryInput!) {
    upsertDentalHistory(patientId: $patientId, input: $input) { patientId updatedAt }
  }
`

const UPSERT_CHART_MUTATION = `
  mutation UpsertDentalChart($patientId: UUID!, $input: UpsertDentalChartInput!) {
    upsertDentalChart(patientId: $patientId, input: $input) { patientId updatedAt }
  }
`

const ACTIVE_CONSENT_QUERY = `
  query ActiveConsentTemplate($branchId: UUID) {
    activeConsentTemplate(branchId: $branchId) {
      id version title
      statements { id sortOrder body }
    }
  }
`

const SIGN_CONSENT_MUTATION = `
  mutation SignConsent($input: SignConsentInput!) {
    signConsent(input: $input) { id statementId signedAt }
  }
`

const PATIENT_CONSENT_QUERY = `
  query PatientConsentSignatures($patientId: UUID!) {
    patientConsentSignatures(patientId: $patientId) {
      id statementId templateId templateVersion statementBody
      initialsText signatureData signerRole signedAt
    }
  }
`

// ── Composable ────────────────────────────────────────────────────────────────

export function usePatientForm(patientId = null) {
  const router = useRouter()
  const store  = usePatientsStore()

  const isEditing      = !!patientId
  const loadingPatient = ref(isEditing)
  const saving         = ref(false)
  const savingMh       = ref(false)
  const saveError      = ref('')

  // Tab completion flags — populated after loadPatient()
  const tabCompletion = reactive({
    medical:  false,
    dental:   false,
    consent:  false,
    charting: false,
  })

  // ── Phone inputs ────────────────────────────────────────────────────────────
  const phoneInput       = usePhoneInput('')
  const officePhoneInput = usePhoneInput('')
  const ecPhoneInput     = usePhoneInput('')
  const refPhoneInput    = usePhoneInput('')

  // ── Patient form state ──────────────────────────────────────────────────────
  const form = reactive({
    firstName: '', middleName: '', lastName: '', suffix: '', nickname: '',
    dateOfBirth: '', gender: '', civilStatus: '', religion: '', nationality: '',
    address: '', email: '',
    emergencyContactName: '', emergencyContactRelationship: '',
    school: '', company: '', occupation: '',
    referredByName: '',
  })

  // Patient photo URL (presigned, resolved by backend)
  const photoUrl          = ref(null)
  const photoThumbnailUrl = ref(null)

  // Stable display name — survives resetState() so the header never flickers
  const patientName = ref('')

  // Validation errors
  const v = reactive({ firstName: '', lastName: '', dateOfBirth: '', gender: '' })

  // ── Medical history state ───────────────────────────────────────────────────
  const mh = reactive({
    physicianName: '', physicianSpecialty: '', physicianAddress: '', physicianContact: '',
    inGoodHealth: null, healthCondition: '',
    underMedicalTreatment: null, treatmentCondition: '',
    hasSeriousIllness: null, illnessDetails: '',
    hasBeenHospitalized: null, hospitalizationDetails: '',
    takingMedications: null, medicationsList: '',
    usesTobacco: null, usesDrugsAlcohol: null,
    allergicLocalAnesthetic: null, allergicPenicillin: null,
    allergicAntibiotics: null, allergicSulfaDrugs: null,
    allergicAspirin: null, allergicLatex: null, allergiesOther: '',
    bleedingTime: '', bloodType: '', bloodPressure: '',
    isPregnant: null, isNursing: null, onBirthControl: null,
    conditions: [],
    conditionsOther: '',
    signatureData: null,
  })

  // ── Dental chart state ─────────────────────────────────────────────────────
  // chart: parsed tooth data { "11": { O: "decay", ... }, ... }
  // chartNotes: clinical notes string
  const chart      = reactive({})
  const chartNotes = ref('')

  // Snapshot for dirty tracking — set after load and after successful save
  let chartSnapshot      = '{}'
  let chartNotesSnapshot = ''

  function snapshotChart() {
    chartSnapshot      = JSON.stringify(chart)
    chartNotesSnapshot = chartNotes.value
  }

  function isChartDirty() {
    return JSON.stringify(chart) !== chartSnapshot || chartNotes.value !== chartNotesSnapshot
  }
  const dh = reactive({
    previousDentist: '', lastVisit: '',
    consultationReason: '', toothpasteBrand: '', brushingFrequency: '',
    receivedFluorides: null, firstDentalVisit: null, hadBadExperience: null,
    difficultyBrushingChild: null, familyMemberToothDecay: null,
    dentalVisitFrequency: '', snackingFrequency: '',
    mealsSnacksConsistOf: '',
    habits: [],
    remarks: '',
  })

  // ── Load (edit mode) ────────────────────────────────────────────────────────
  function resetState() {
    Object.assign(form, {
      firstName: '', middleName: '', lastName: '', suffix: '', nickname: '',
      dateOfBirth: '', gender: '', civilStatus: '', religion: '', nationality: '',
      address: '', email: '',
      emergencyContactName: '', emergencyContactRelationship: '',
      school: '', company: '', occupation: '',
      referredByName: '',
    })
    phoneInput.setValue('')
    officePhoneInput.setValue('')
    ecPhoneInput.setValue('')
    refPhoneInput.setValue('')
    Object.assign(mh, {
      physicianName: '', physicianSpecialty: '', physicianAddress: '', physicianContact: '',
      inGoodHealth: null, healthCondition: '',
      underMedicalTreatment: null, treatmentCondition: '',
      hasSeriousIllness: null, illnessDetails: '',
      hasBeenHospitalized: null, hospitalizationDetails: '',
      takingMedications: null, medicationsList: '',
      usesTobacco: null, usesDrugsAlcohol: null,
      allergicLocalAnesthetic: null, allergicPenicillin: null,
      allergicAntibiotics: null, allergicSulfaDrugs: null,
      allergicAspirin: null, allergicLatex: null, allergiesOther: '',
      bleedingTime: '', bloodType: '', bloodPressure: '',
      isPregnant: null, isNursing: null, onBirthControl: null,
      conditions: [], conditionsOther: '',
      signatureData: null,
    })
    Object.assign(dh, {
      previousDentist: '', lastVisit: '',
      consultationReason: '', toothpasteBrand: '', brushingFrequency: '',
      receivedFluorides: null, firstDentalVisit: null, hadBadExperience: null,
      difficultyBrushingChild: null, familyMemberToothDecay: null,
      dentalVisitFrequency: '', snackingFrequency: '',
      mealsSnacksConsistOf: '', habits: [], remarks: '',
    })
    Object.keys(chart).forEach(k => delete chart[k])
    chartNotes.value = ''
  }

  async function loadPatient({ silent = false } = {}) {
    if (!isEditing) return
    resetState()
    if (!silent) loadingPatient.value = true
    try {
      const data = await gql(PATIENT_QUERY, { id: patientId })
      populatePatientData(data)
    } catch (e) {
      saveError.value = e.message
    } finally {
      loadingPatient.value = false
    }
  }

  function populatePatientData(data) {
      const p = data.patient
      Object.assign(form, {
        firstName:                    p.firstName ?? '',
        middleName:                   p.middleName ?? '',
        lastName:                     p.lastName ?? '',
        suffix:                       p.suffix ?? '',
        nickname:                     p.nickname ?? '',
        dateOfBirth:                  p.dateOfBirth ?? '',
        gender:                       p.gender ?? '',
        civilStatus:                  p.civilStatus ?? '',
        religion:                     p.religion ?? '',
        nationality:                  p.nationality ?? '',
        address:                      p.address ?? '',
        email:                        p.email ?? '',
        emergencyContactName:         p.emergencyContactName ?? '',
        emergencyContactRelationship: p.emergencyContactRelationship ?? '',
        school:                       p.school ?? '',
        company:                      p.company ?? '',
        occupation:                   p.occupation ?? '',
        referredByName:               p.referredByName ?? '',
      })
      photoUrl.value          = p.photoUrl ?? null
      photoThumbnailUrl.value = p.photoThumbnailUrl ?? null
      patientName.value       = [p.firstName, p.middleName, p.lastName].filter(Boolean).join(' ')
      phoneInput.setValue(p.phone ?? '')
      officePhoneInput.setValue(p.officePhone ?? '')
      ecPhoneInput.setValue(p.emergencyContactPhone ?? '')
      refPhoneInput.setValue(p.referredByPhone ?? '')

      const h = data.patientMedicalHistory
      if (h) {
        Object.assign(mh, {
          physicianName:           h.physicianName ?? '',
          physicianSpecialty:      h.physicianSpecialty ?? '',
          physicianAddress:        h.physicianAddress ?? '',
          physicianContact:        h.physicianContact ?? '',
          inGoodHealth:            h.inGoodHealth ?? null,
          healthCondition:         h.healthCondition ?? '',
          underMedicalTreatment:   h.underMedicalTreatment ?? null,
          treatmentCondition:      h.treatmentCondition ?? '',
          hasSeriousIllness:       h.hasSeriousIllness ?? null,
          illnessDetails:          h.illnessDetails ?? '',
          hasBeenHospitalized:     h.hasBeenHospitalized ?? null,
          hospitalizationDetails:  h.hospitalizationDetails ?? '',
          takingMedications:       h.takingMedications ?? null,
          medicationsList:         h.medicationsList ?? '',
          usesTobacco:             h.usesTobacco ?? null,
          usesDrugsAlcohol:        h.usesDrugsAlcohol ?? null,
          allergicLocalAnesthetic: h.allergicLocalAnesthetic ?? null,
          allergicPenicillin:      h.allergicPenicillin ?? null,
          allergicAntibiotics:     h.allergicAntibiotics ?? null,
          allergicSulfaDrugs:      h.allergicSulfaDrugs ?? null,
          allergicAspirin:         h.allergicAspirin ?? null,
          allergicLatex:           h.allergicLatex ?? null,
          allergiesOther:          h.allergiesOther ?? '',
          bleedingTime:            h.bleedingTime ?? '',
          bloodType:               h.bloodType ?? '',
          bloodPressure:           h.bloodPressure ?? '',
          isPregnant:              h.isPregnant ?? null,
          isNursing:               h.isNursing ?? null,
          onBirthControl:          h.onBirthControl ?? null,
          conditions:              h.conditions ?? [],
          conditionsOther:         h.conditionsOther ?? '',
          signatureData:           h.signatureData ?? null,
        })
      }

      const d = data.patientDentalHistory
      if (d) {
        Object.assign(dh, {
          previousDentist:          d.previousDentist ?? '',
          lastVisit:                d.lastVisit ?? '',
          consultationReason:       d.consultationReason ?? '',
          toothpasteBrand:          d.toothpasteBrand ?? '',
          brushingFrequency:        d.brushingFrequency ?? '',
          receivedFluorides:        d.receivedFluorides ?? null,
          firstDentalVisit:         d.firstDentalVisit ?? null,
          hadBadExperience:         d.hadBadExperience ?? null,
          difficultyBrushingChild:  d.difficultyBrushingChild ?? null,
          familyMemberToothDecay:   d.familyMemberToothDecay ?? null,
          dentalVisitFrequency:     d.dentalVisitFrequency ?? '',
          snackingFrequency:        d.snackingFrequency ?? '',
          mealsSnacksConsistOf:     d.mealsSnacksConsistOf ?? '',
          habits:                   d.habits ?? [],
          remarks:                  d.remarks ?? '',
        })
      }
      const c = data.patientDentalChart
      if (c) {
        try {
          const parsed = JSON.parse(c.chartData || '{}')
          Object.keys(chart).forEach(k => delete chart[k])
          Object.assign(chart, parsed)
        } catch {}
        chartNotes.value = c.notes || ''
      }
      snapshotChart()

      // ── Tab completion — a row existing = done ──────────────────────────────
      tabCompletion.medical  = !!data.patientMedicalHistory
      tabCompletion.dental   = !!data.patientDentalHistory
      tabCompletion.consent  = (data.patientConsentSignatures?.length ?? 0) > 0
      tabCompletion.charting = !!data.patientDentalChart
  }
  function validate() {
    v.firstName   = form.firstName.trim() ? '' : 'First name is required.'
    v.lastName    = form.lastName.trim()  ? '' : 'Last name is required.'
    v.dateOfBirth = form.dateOfBirth      ? '' : 'Date of birth is required.'
    v.gender      = form.gender           ? '' : 'Sex is required.'
    return !v.firstName && !v.lastName && !v.dateOfBirth && !v.gender
  }

  // ── Build inputs ────────────────────────────────────────────────────────────
  function buildPatientInput() {
    return {
      firstName:                    form.firstName.trim(),
      middleName:                   form.middleName.trim()   || null,
      lastName:                     form.lastName.trim(),
      suffix:                       form.suffix.trim()      || null,
      nickname:                     form.nickname.trim()     || null,
      dateOfBirth:                  form.dateOfBirth         || null,
      gender:                       form.gender              || null,
      civilStatus:                  form.civilStatus         || null,
      religion:                     form.religion.trim()     || null,
      nationality:                  form.nationality.trim()  || null,
      address:                      form.address.trim()      || null,
      phone:                        phoneInput.payload.value || null,
      email:                        form.email.trim()        || null,
      emergencyContactName:         form.emergencyContactName.trim()         || null,
      emergencyContactRelationship: form.emergencyContactRelationship.trim() || null,
      emergencyContactPhone:        ecPhoneInput.payload.value               || null,
      school:                       form.school.trim()       || null,
      company:                      form.company.trim()      || null,
      occupation:                   form.occupation.trim()   || null,
      officePhone:                  officePhoneInput.payload.value || null,
      referredByName:               form.referredByName.trim()  || null,
      referredByPhone:              refPhoneInput.payload.value || null,
    }
  }

  function buildMhInput() {
    return {
      physicianName:           mh.physicianName.trim()      || null,
      physicianSpecialty:      mh.physicianSpecialty.trim() || null,
      physicianAddress:        mh.physicianAddress.trim()   || null,
      physicianContact:        mh.physicianContact.trim()   || null,
      inGoodHealth:            mh.inGoodHealth,
      healthCondition:         mh.healthCondition.trim()    || null,
      underMedicalTreatment:   mh.underMedicalTreatment,
      treatmentCondition:      mh.treatmentCondition.trim() || null,
      hasSeriousIllness:       mh.hasSeriousIllness,
      illnessDetails:          mh.illnessDetails.trim()     || null,
      hasBeenHospitalized:     mh.hasBeenHospitalized,
      hospitalizationDetails:  mh.hospitalizationDetails.trim() || null,
      takingMedications:       mh.takingMedications,
      medicationsList:         mh.medicationsList.trim()    || null,
      usesTobacco:             mh.usesTobacco,
      usesDrugsAlcohol:        mh.usesDrugsAlcohol,
      allergicLocalAnesthetic: mh.allergicLocalAnesthetic,
      allergicPenicillin:      mh.allergicPenicillin,
      allergicAntibiotics:     mh.allergicAntibiotics,
      allergicSulfaDrugs:      mh.allergicSulfaDrugs,
      allergicAspirin:         mh.allergicAspirin,
      allergicLatex:           mh.allergicLatex,
      allergiesOther:          mh.allergiesOther.trim()     || null,
      bleedingTime:            mh.bleedingTime.trim()       || null,
      bloodType:               mh.bloodType.trim()          || null,
      bloodPressure:           mh.bloodPressure.trim()      || null,
      isPregnant:              mh.isPregnant,
      isNursing:               mh.isNursing,
      onBirthControl:          mh.onBirthControl,
      conditions:              mh.conditions.length ? mh.conditions : [],
      conditionsOther:         mh.conditionsOther.trim()    || null,
      signatureData:           mh.signatureData             || null,
    }
  }

  function buildDhInput() {
    return {
      previousDentist:         dh.previousDentist.trim()       || null,
      lastVisit:               dh.lastVisit                    || null,
      consultationReason:      dh.consultationReason.trim()    || null,
      toothpasteBrand:         dh.toothpasteBrand.trim()       || null,
      brushingFrequency:       dh.brushingFrequency.trim()     || null,
      receivedFluorides:       dh.receivedFluorides,
      firstDentalVisit:        dh.firstDentalVisit,
      hadBadExperience:        dh.hadBadExperience,
      difficultyBrushingChild: dh.difficultyBrushingChild,
      familyMemberToothDecay:  dh.familyMemberToothDecay,
      dentalVisitFrequency:    dh.dentalVisitFrequency         || null,
      snackingFrequency:       dh.snackingFrequency            || null,
      mealsSnacksConsistOf:    dh.mealsSnacksConsistOf.trim()  || null,
      habits:                  dh.habits.length ? dh.habits : [],
      remarks:                 dh.remarks.trim()               || null,
    }
  }

  // ── Save actions ────────────────────────────────────────────────────────────
  /**
   * Add mode — Step 1: validate only, no save.
   */
  function validateStep1() {
    return validate()
  }

  /**
   * Add mode — Final commit: save patient + optional MH + optional DH atomically.
   * Called from the last step the user completes (or skips to).
   * Returns the created patient id on success, null on failure.
   */
  async function commitWizard({ includeMh = false, includeDh = false } = {}) {
    savingMh.value  = true
    saveError.value = ''
    try {
      const patient = await store.createPatient(buildPatientInput())
      const pid = patient.id
      if (includeMh) {
        await gql(UPSERT_MH_MUTATION, { patientId: pid, input: buildMhInput() })
      }
      if (includeDh) {
        await gql(UPSERT_DH_MUTATION, { patientId: pid, input: buildDhInput() })
      }
      return pid
    } catch (e) {
      saveError.value = e.message
      window.scrollTo({ top: 0, behavior: 'smooth' })
      return null
    } finally {
      savingMh.value = false
    }
  }

  /**
   * Edit mode — Tab 1: save patient info only.
   */
  async function savePatientInfo() {
    if (!validate()) return false
    saving.value    = true
    saveError.value = ''
    try {
      await store.updatePatient(patientId, buildPatientInput())
      patientName.value = [form.firstName, form.middleName, form.lastName].map(s => s?.trim()).filter(Boolean).join(' ')
      return true
    } catch (e) {
      saveError.value = e.message
      return false
    } finally {
      saving.value = false
    }
  }

  /**
   * Edit mode — Tab 2: save medical history only.
   */
  async function saveMedicalHistory() {
    saving.value    = true
    saveError.value = ''
    try {
      await gql(UPSERT_MH_MUTATION, { patientId, input: buildMhInput() })
      return true
    } catch (e) {
      saveError.value = e.message
      return false
    } finally {
      saving.value = false
    }
  }

  /**
   * Edit mode — Tab 3: save dental history only.
   */
  async function saveDentalHistory() {
    saving.value    = true
    saveError.value = ''
    try {
      await gql(UPSERT_DH_MUTATION, { patientId, input: buildDhInput() })
      return true
    } catch (e) {
      saveError.value = e.message
      return false
    } finally {
      saving.value = false
    }
  }

  /**
   * Add/Edit mode — sign consent statements for a patient.
   * Returns true on success. Immutable — cannot be called twice for same statements.
   */
  async function signConsent(pid, templateId, signatures) {
    saving.value    = true
    saveError.value = ''
    try {
      await gql(SIGN_CONSENT_MUTATION, {
        input: { patientId: pid, templateId, signatures },
      })
      return true
    } catch (e) {
      saveError.value = e.message
      return false
    } finally {
      saving.value = false
    }
  }
  /**
   * Edit mode — Tab 5: save dental chart only.
   */
  async function saveDentalChart() {
    saving.value    = true
    saveError.value = ''
    try {
      await gql(UPSERT_CHART_MUTATION, {
        patientId: patientId,
        input: {
          chartData: JSON.stringify(chart),
          notes:     chartNotes.value || null,
        },
      })
      snapshotChart()
      return true
    } catch (e) {
      saveError.value = e.message
      return false
    } finally {
      saving.value = false
    }
  }

  /**
   * Edit mode — Lightweight refresh of photo URLs only.
   * Used after photo upload to avoid resetting the entire form.
   */
  async function reloadPhotoUrls() {
    if (!isEditing) return
    try {
      const data = await gql(
        `query PatientPhoto($id: UUID!) { patient(id: $id) { photoUrl photoThumbnailUrl } }`,
        { id: patientId },
      )
      photoUrl.value          = data.patient.photoUrl ?? null
      photoThumbnailUrl.value = data.patient.photoThumbnailUrl ?? null
    } catch {
      // Non-fatal — photo preview stays as-is
    }
  }

  return {
    // state
    form, mh, dh, chart, chartNotes, v,
    loadingPatient, saving, savingMh, saveError,
    tabCompletion, photoUrl, photoThumbnailUrl, patientName,
    // phone inputs (needed by template)
    phoneInput, officePhoneInput, ecPhoneInput, refPhoneInput,
    // actions
    loadPatient, reloadPhotoUrls, validate, validateStep1,
    commitWizard, savePatientInfo,
    saveMedicalHistory, saveDentalHistory, saveDentalChart, signConsent,
    // dirty tracking
    isChartDirty,
    // GraphQL helpers for consent (used directly by views)
    ACTIVE_CONSENT_QUERY, PATIENT_CONSENT_QUERY,
  }
}
