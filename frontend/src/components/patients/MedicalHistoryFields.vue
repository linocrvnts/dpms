<template>
  <div class="row g-4">

    <!-- ── Physician ──────────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Physician</div>
      <div class="row g-3">
        <div class="col-md-6">
          <label class="form-label" for="mh-physician-name">Physician</label>
          <input type="text" class="form-control" id="mh-physician-name"
                 v-model="mh.physicianName" placeholder="Full name" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="mh-physician-specialty">Specialty</label>
          <input type="text" class="form-control" id="mh-physician-specialty"
                 v-model="mh.physicianSpecialty" placeholder="e.g. General Practitioner" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="mh-physician-address">Address</label>
          <input type="text" class="form-control" id="mh-physician-address"
                 v-model="mh.physicianAddress" placeholder="Clinic address" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="mh-physician-contact">Contact</label>
          <input type="tel" class="form-control" id="mh-physician-contact"
                 v-model="mh.physicianContact" :placeholder="phonePlaceholder" />
        </div>
      </div>
    </div>

    <!-- ── General health ────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">General health</div>
      <div class="row g-3">

        <!-- 1. Good health -->
        <div class="col-md-6">
          <div class="form-label">1. Are you in good health? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="inGoodHealth" :value="true" v-model="mh.inGoodHealth" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="inGoodHealth" :value="false" v-model="mh.inGoodHealth" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.inGoodHealth === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
          <div v-if="mh.inGoodHealth === false" class="mt-2">
            <label class="form-label" for="mh-health-condition">If no, what is the condition being treated?</label>
            <input type="text" class="form-control" id="mh-health-condition"
                   v-model="mh.healthCondition" placeholder="Describe condition" />
          </div>
        </div>

        <!-- 2. Under medical treatment -->
        <div class="col-md-6">
          <div class="form-label">2. Are you under medical treatment now? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="underMedicalTreatment" :value="true" v-model="mh.underMedicalTreatment" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="underMedicalTreatment" :value="false" v-model="mh.underMedicalTreatment" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.underMedicalTreatment === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
          <div v-if="mh.underMedicalTreatment" class="mt-2">
            <label class="form-label" for="mh-treatment-condition">If so, what is the condition being treated?</label>
            <input type="text" class="form-control" id="mh-treatment-condition"
                   v-model="mh.treatmentCondition" placeholder="Describe condition" />
          </div>
        </div>

        <!-- 3. Serious illness -->
        <div class="col-md-6">
          <div class="form-label">3. Have you ever had a serious illness or surgical operation? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="hasSeriousIllness" :value="true" v-model="mh.hasSeriousIllness" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="hasSeriousIllness" :value="false" v-model="mh.hasSeriousIllness" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.hasSeriousIllness === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
          <div v-if="mh.hasSeriousIllness" class="mt-2">
            <label class="form-label" for="mh-illness-details">If so, what illness or operation?</label>
            <input type="text" class="form-control" id="mh-illness-details"
                   v-model="mh.illnessDetails" placeholder="Describe illness or operation" />
          </div>
        </div>

        <!-- 4. Hospitalized -->
        <div class="col-md-6">
          <div class="form-label">4. Have you ever been hospitalized? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="hasBeenHospitalized" :value="true" v-model="mh.hasBeenHospitalized" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="hasBeenHospitalized" :value="false" v-model="mh.hasBeenHospitalized" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.hasBeenHospitalized === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
          <div v-if="mh.hasBeenHospitalized" class="mt-2">
            <label class="form-label" for="mh-hospitalization-details">If so, when and why?</label>
            <input type="text" class="form-control" id="mh-hospitalization-details"
                   v-model="mh.hospitalizationDetails" placeholder="When and reason" />
          </div>
        </div>

        <!-- 5. Medications — full width (textarea needs space) -->
        <div class="col-12">
          <div class="form-label">5. Are you taking any prescription / non-prescription medication? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="takingMedications" :value="true" v-model="mh.takingMedications" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="takingMedications" :value="false" v-model="mh.takingMedications" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.takingMedications === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
          <div v-if="mh.takingMedications" class="mt-2">
            <label class="form-label" for="mh-medications-list">If so, please specify</label>
            <textarea class="form-control" id="mh-medications-list" rows="2"
                      v-model="mh.medicationsList" placeholder="List medications"></textarea>
          </div>
        </div>

        <!-- 6 & 7 side by side -->
        <div class="col-md-6">
          <div class="form-label">6. Do you use tobacco products? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="usesTobacco" :value="true" v-model="mh.usesTobacco" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="usesTobacco" :value="false" v-model="mh.usesTobacco" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.usesTobacco === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
        </div>
        <div class="col-md-6">
          <div class="form-label">7. Do you use alcohol, cocaine, or other dangerous drugs? <span class="text-danger">*</span></div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="usesDrugsAlcohol" :value="true" v-model="mh.usesDrugsAlcohol" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="usesDrugsAlcohol" :value="false" v-model="mh.usesDrugsAlcohol" />
              <span class="form-check-label">No</span>
            </label>
          </div>
          <div v-if="mh.usesDrugsAlcohol === null && submitAttempted" class="text-danger small mt-1">This question is required.</div>
        </div>

      </div>
    </div>

    <!-- ── Allergies ──────────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">8. Are you allergic to any of the following?</div>
      <div class="row g-2">
        <div class="col-md-4" v-for="allergy in ALLERGIES" :key="allergy.key">
          <label class="form-check">
            <input type="checkbox" class="form-check-input"
                   :checked="mh[allergy.key] === true"
                   @change="mh[allergy.key] = $event.target.checked ? true : null" />
            <span class="form-check-label">{{ allergy.label }}</span>
          </label>
        </div>
        <div class="col-12 mt-2">
          <label class="form-label" for="mh-allergies-other">Other allergies</label>
          <input type="text" class="form-control" id="mh-allergies-other"
                 v-model="mh.allergiesOther" placeholder="Specify other allergies" />
        </div>
      </div>
    </div>

    <!-- ── Vitals ─────────────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Vitals</div>
      <div class="row g-3">
        <div class="col-md-4">
          <label class="form-label" for="mh-bleeding-time">9. Bleeding time</label>
          <input type="text" class="form-control" id="mh-bleeding-time"
                 v-model="mh.bleedingTime" placeholder="e.g. 2–4 minutes" />
        </div>
        <div class="col-md-4">
          <label class="form-label" for="mh-blood-type">11. Blood type</label>
          <select class="form-select" id="mh-blood-type" v-model="mh.bloodType">
            <option value="">Select…</option>
            <option>A+</option><option>A-</option>
            <option>B+</option><option>B-</option>
            <option>AB+</option><option>AB-</option>
            <option>O+</option><option>O-</option>
          </select>
        </div>
        <div class="col-md-4">
          <label class="form-label" for="mh-blood-pressure">12. Blood pressure</label>
          <input type="text" class="form-control" id="mh-blood-pressure"
                 v-model="mh.bloodPressure" placeholder="e.g. 120/80" />
        </div>
      </div>
    </div>

    <!-- ── Women only ─────────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">10. For women only</div>
      <div class="row g-3">
        <div class="col-md-4">
          <div class="form-label">Are you pregnant?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="isPregnant" :value="true" v-model="mh.isPregnant" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="isPregnant" :value="false" v-model="mh.isPregnant" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>
        <div class="col-md-4">
          <div class="form-label">Are you nursing?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="isNursing" :value="true" v-model="mh.isNursing" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="isNursing" :value="false" v-model="mh.isNursing" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>
        <div class="col-md-4">
          <div class="form-label">Are you taking birth control pills?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="onBirthControl" :value="true" v-model="mh.onBirthControl" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="onBirthControl" :value="false" v-model="mh.onBirthControl" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>
      </div>
    </div>

    <!-- ── Conditions checklist ───────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">13. Do you have or have you had any of the following?</div>
      <div class="row g-2">
        <div class="col-md-4 col-sm-6" v-for="c in CONDITIONS" :key="c.key">
          <label class="form-check">
            <input type="checkbox" class="form-check-input"
                   :value="c.key" v-model="mh.conditions" />
            <span class="form-check-label">{{ c.label }}</span>
          </label>
        </div>
        <div class="col-12 mt-2">
          <label class="form-label" for="mh-conditions-other">Other conditions</label>
          <input type="text" class="form-control" id="mh-conditions-other"
                 v-model="mh.conditionsOther" placeholder="Specify other conditions" />
        </div>
      </div>
    </div>

    <!-- ── Signature ─────────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Patient signature <span class="text-danger">*</span></div>
      <div class="text-secondary small mb-3">
        I certify that I have answered every question above truthfully and to the best of my knowledge.
      </div>

      <!-- Already signed (loaded from server) -->
      <template v-if="mh.signatureData && !sigPadActive">
        <div class="border rounded p-2" style="width:400px;max-width:100%;aspect-ratio:2.5/1;display:flex;align-items:center;justify-content:center;">
          <img :src="mh.signatureData" alt="Patient signature"
               style="max-width:100%;max-height:100%;object-fit:contain;" />
        </div>
        <div class="mt-2">
          <button type="button" class="btn btn-sm btn-ghost-secondary" @click="sigPadActive = true">
            <i class="icon ti ti-pencil me-1"></i>Re-sign
          </button>
        </div>
      </template>

      <!-- Signature pad -->
      <template v-else>
        <div class="signature mb-2" style="width:400px;max-width:100%;"
             :class="{ 'border border-danger rounded': !hasSig && submitAttempted }">
          <canvas ref="sigCanvasRef"
                  id="mh-sig-canvas"
                  class="signature-canvas"
                  style="width:400px;max-width:100%;aspect-ratio:2.5/1;"></canvas>
        </div>
        <div class="d-flex gap-2 align-items-center">
          <button type="button" class="btn btn-sm btn-ghost-secondary" @click="clearSig">
            <i class="icon ti ti-eraser me-1"></i>Clear
          </button>
          <span v-if="hasSig" class="badge bg-success-lt ms-1">
            <i class="icon ti ti-check me-1"></i>Signed
          </span>
        </div>
        <div v-if="!hasSig && submitAttempted" class="text-danger small mt-1">
          Patient signature is required.
        </div>
      </template>
    </div>

  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, nextTick, watch } from 'vue'
import SignaturePad from 'signature_pad'
import AppDatePicker from '@/components/ui/AppDatePicker.vue'

const props = defineProps({
  mh:               { type: Object, required: true },
  phonePlaceholder: { type: String, default: '+63 900 000 0000' },
})

const submitAttempted = ref(false)

// ── Signature pad ─────────────────────────────────────────────────────────────
const sigCanvasRef = ref(null)
const sigPad       = ref(null)
const hasSig       = ref(false)
const sigPadActive = ref(false)

onMounted(async () => {
  if (!props.mh.signatureData) sigPadActive.value = true
  await nextTick()
  initSigPad()
  window.addEventListener('resize', onResize)
})

onUnmounted(() => {
  sigPad.value?.off()
  window.removeEventListener('resize', onResize)
  clearTimeout(resizeTimer)
})

watch(sigPadActive, async (active) => {
  if (active) {
    await nextTick()
    initSigPad()
  }
})

function initSigPad() {
  const canvas = sigCanvasRef.value
  if (!canvas) return
  resizeCanvas(canvas)
  const pad = new SignaturePad(canvas, {
    penColor: '#1a1a2e', minWidth: 0.5, maxWidth: 2.5, velocityFilterWeight: 0.7,
  })
  pad.addEventListener('afterUpdateStroke', () => {
    hasSig.value = !pad.isEmpty()
    props.mh.signatureData = pad.toDataURL('image/png')
  })
  sigPad.value = pad
  hasSig.value = false
}

function resizeCanvas(canvas) {
  const dpr  = window.devicePixelRatio || 1
  const rect = canvas.getBoundingClientRect()
  const pad  = sigPad.value
  const data = pad?.toData()
  canvas.width  = Math.round(rect.width  * dpr)
  canvas.height = Math.round(rect.height * dpr)
  canvas.getContext('2d').scale(dpr, dpr)
  if (pad) { pad.clear(); if (data?.length) pad.fromData(data) }
}

let resizeTimer = null
function onResize() {
  clearTimeout(resizeTimer)
  resizeTimer = setTimeout(() => {
    const canvas = sigCanvasRef.value
    if (canvas && sigPad.value) resizeCanvas(canvas)
  }, 150)
}

function clearSig() {
  sigPad.value?.clear()
  hasSig.value = false
  props.mh.signatureData = null
}

// ── Validation ────────────────────────────────────────────────────────────────
const questionsAnswered = computed(() =>
  props.mh.inGoodHealth !== null &&
  props.mh.underMedicalTreatment !== null &&
  props.mh.hasSeriousIllness !== null &&
  props.mh.hasBeenHospitalized !== null &&
  props.mh.takingMedications !== null &&
  props.mh.usesTobacco !== null &&
  props.mh.usesDrugsAlcohol !== null
)

const signatureOk = computed(() =>
  !!(hasSig.value || (props.mh.signatureData && !sigPadActive.value))
)

const isValid = computed(() => questionsAnswered.value && signatureOk.value)

function validate() {
  submitAttempted.value = true
  return isValid.value
}

defineExpose({ isValid, validate })

const ALLERGIES = [
  { key: 'allergicLocalAnesthetic', label: 'Local anesthetic (e.g. Lidocaine)' },
  { key: 'allergicPenicillin',      label: 'Penicillin' },
  { key: 'allergicAntibiotics',     label: 'Antibiotics' },
  { key: 'allergicSulfaDrugs',      label: 'Sulfa drugs' },
  { key: 'allergicAspirin',         label: 'Aspirin' },
  { key: 'allergicLatex',           label: 'Latex' },
]

const CONDITIONS = [
  { key: 'high_blood_pressure',          label: 'High blood pressure' },
  { key: 'low_blood_pressure',           label: 'Low blood pressure' },
  { key: 'epilepsy_convulsions',         label: 'Epilepsy / convulsions' },
  { key: 'aids_hiv',                     label: 'AIDS or HIV infection' },
  { key: 'sexually_transmitted_disease', label: 'Sexually transmitted disease' },
  { key: 'stomach_troubles_ulcers',      label: 'Stomach troubles / ulcers' },
  { key: 'fainting_seizure',             label: 'Fainting seizure' },
  { key: 'rapid_weight_loss',            label: 'Rapid weight loss' },
  { key: 'radiation_therapy',            label: 'Radiation therapy' },
  { key: 'joint_replacement_implant',    label: 'Joint replacement / implant' },
  { key: 'heart_surgery',                label: 'Heart surgery' },
  { key: 'heart_attack',                 label: 'Heart attack' },
  { key: 'thyroid_problem',              label: 'Thyroid problem' },
  { key: 'heart_disease',                label: 'Heart disease' },
  { key: 'heart_murmur',                 label: 'Heart murmur' },
  { key: 'hepatitis_liver_disease',      label: 'Hepatitis / liver disease' },
  { key: 'rheumatic_fever',              label: 'Rheumatic fever' },
  { key: 'hay_fever_allergies',          label: 'Hay fever / allergies' },
  { key: 'hepatitis_jaundice',           label: 'Hepatitis / jaundice' },
  { key: 'tuberculosis',                 label: 'Tuberculosis' },
  { key: 'swollen_ankles',               label: 'Swollen ankles' },
  { key: 'kidney_disease',               label: 'Kidney disease' },
  { key: 'diabetes',                     label: 'Diabetes' },
  { key: 'chest_pain',                   label: 'Chest pain' },
  { key: 'stroke',                       label: 'Stroke' },
  { key: 'cancer_tumors',                label: 'Cancer / tumors' },
  { key: 'anemia',                       label: 'Anemia' },
  { key: 'angina',                       label: 'Angina' },
  { key: 'head_injuries',                label: 'Head injuries' },
  { key: 'respiratory_problems',         label: 'Respiratory problems' },
  { key: 'asthma',                       label: 'Asthma' },
  { key: 'emphysema',                    label: 'Emphysema' },
  { key: 'bleeding_problems',            label: 'Bleeding problems' },
  { key: 'blood_diseases',               label: 'Blood diseases' },
  { key: 'arthritis_rheumatism',         label: 'Arthritis / rheumatism' },
]
</script>
