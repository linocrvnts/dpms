<template>
  <AppModal
    v-model="visible"
    id="commission-rule-modal"
    :title="rule ? 'Edit Commission Rule' : 'New Commission Rule'"
    size="lg"
  >
    <div v-if="formError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ formError }}</div>
      <a class="btn-close" @click="formError = ''" aria-label="close"></a>
    </div>

    <!-- Conflict warning -->
    <div v-if="conflicts.length" class="alert alert-warning mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
      <div>
        <strong>Conflict detected:</strong> An active rule already exists for this treatment + role.
        <ul class="mb-0 mt-1">
          <li v-for="c in conflicts" :key="c.id">
            {{ c.treatmentName || 'Pattern rule' }} — {{ roleLabel(c.clinicalRole) }}
            ({{ c.formula === 'denture' ? 'Denture formula' : rateDisplayShort(c) }})
          </li>
        </ul>
      </div>
    </div>

    <div class="row g-3">
      <!-- ── Rule Target ─────────────────────────────────────────────────── -->
      <div class="col-12">
        <label class="form-label required">Rule target</label>
        <div class="btn-group w-100" role="group">
          <input type="radio" class="btn-check" id="target-treatment" value="treatment"
                 v-model="form.targetMode" />
          <label class="btn btn-outline-primary" for="target-treatment">
            <i class="icon ti ti-stethoscope me-1"></i>Specific Treatment
          </label>
          <input type="radio" class="btn-check" id="target-pattern" value="pattern"
                 v-model="form.targetMode" />
          <label class="btn btn-outline-primary" for="target-pattern">
            <i class="icon ti ti-regex me-1"></i>Advanced: Pattern Match
          </label>
        </div>
        <span class="form-hint">
          {{ form.targetMode === 'treatment'
            ? 'Select a treatment from the catalogue. Recommended for most rules.'
            : 'Use a SQL LIKE pattern to match multiple treatments. For advanced use only.' }}
        </span>
      </div>

      <!-- Treatment selection (primary mode) -->
      <div v-if="form.targetMode === 'treatment'" class="col-12">
        <label class="form-label required">Treatment</label>
        <select class="form-select" v-model="form.treatmentId"
                :class="{ 'is-invalid': ve.treatmentId }"
                @change="onTreatmentSelected">
          <option value="">Select a treatment…</option>
          <optgroup v-for="cat in treatmentCategories" :key="cat" :label="cat">
            <option v-for="t in treatmentsByCategory(cat)" :key="t.id" :value="t.id">
              {{ t.name }} (₱{{ (t.basePriceCents / 100).toFixed(2) }})
            </option>
          </optgroup>
        </select>
        <div v-if="ve.treatmentId" class="invalid-feedback">{{ ve.treatmentId }}</div>
      </div>

      <!-- Pattern match (advanced mode) -->
      <template v-if="form.targetMode === 'pattern'">
        <div class="col-md-6">
          <label class="form-label">Procedure match pattern</label>
          <input type="text" class="form-control" v-model="form.procedureMatch"
                 :class="{ 'is-invalid': ve.procedureMatch }"
                 placeholder="e.g. %Denture% or Oral Prophylaxis" />
          <div v-if="ve.procedureMatch" class="invalid-feedback">{{ ve.procedureMatch }}</div>
          <span class="form-hint">SQL LIKE pattern. Use % as wildcard.</span>
        </div>
        <div class="col-md-6">
          <label class="form-label">Category</label>
          <select class="form-select" v-model="form.category">
            <option value="">No category (match by pattern only)</option>
            <option v-for="cat in treatmentCategories" :key="cat" :value="cat">{{ cat }}</option>
          </select>
          <span class="form-hint">Lowest priority match. Use when no pattern is set.</span>
        </div>
      </template>

      <!-- ── Staff Role ──────────────────────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label required">Staff Role</label>
        <select class="form-select" v-model="form.clinicalRole"
                :class="{ 'is-invalid': ve.clinicalRole }"
                @change="onRoleOrTreatmentChange">
          <option value="">Select role…</option>
          <option value="primary">Primary Dentist</option>
          <option value="assisting">Assisting Dentist</option>
          <option value="assistant">Assistant</option>
          <option value="assistant_2">2nd Assistant</option>
          <option value="receptionist">Receptionist</option>
        </select>
        <div v-if="ve.clinicalRole" class="invalid-feedback">{{ ve.clinicalRole }}</div>
      </div>

      <!-- ── Formula ─────────────────────────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label">Formula</label>
        <select class="form-select" v-model="form.formula">
          <option :value="null">Standard</option>
          <option value="denture">Denture</option>
        </select>
      </div>

      <!-- ── Denture formula display (replaces rate fields) ──────────────── -->
      <div v-if="form.formula === 'denture'" class="col-12">
        <div class="alert alert-info" role="alert">
          <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
          <div>
            <strong>Denture formula:</strong> (Lab Fee + ₱1,000) × 30%
            <br />
            <small class="text-secondary">Rate type and value are determined by the formula. No manual entry needed.</small>
          </div>
        </div>
      </div>

      <!-- ── Rate fields (hidden when denture formula) ───────────────────── -->
      <template v-if="form.formula !== 'denture'">
        <!-- Rate Type -->
        <div class="col-md-6">
          <label class="form-label required">Rate Type</label>
          <select class="form-select" v-model="form.rateType"
                  :class="{ 'is-invalid': ve.rateType }">
            <option value="">Select type…</option>
            <option value="percent">Percent (%)</option>
            <option value="fixed">Fixed (₱)</option>
          </select>
          <div v-if="ve.rateType" class="invalid-feedback">{{ ve.rateType }}</div>
        </div>

        <!-- Rate Value -->
        <div class="col-md-6">
          <label class="form-label required">
            {{ form.rateType === 'percent' ? 'Rate (%)' : 'Rate (₱)' }}
          </label>
          <div class="input-group">
            <span class="input-group-text">{{ form.rateType === 'percent' ? '%' : '₱' }}</span>
            <input type="number" class="form-control"
                   v-model.number="form.rateValueDisplay"
                   :step="form.rateType === 'percent' ? 1 : 0.01"
                   min="0"
                   :placeholder="form.rateType === 'percent' ? 'e.g. 30' : 'e.g. 150.00'"
                   :class="{ 'is-invalid': ve.rateValue }" />
          </div>
          <div v-if="ve.rateValue" class="invalid-feedback d-block">{{ ve.rateValue }}</div>
          <span v-if="form.rateType === 'percent'" class="form-hint">
            Enter as whole percent (e.g. 30 for 30%)
          </span>
        </div>
      </template>

      <!-- ── Per Unit Type ───────────────────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label required">Per Unit Type</label>
        <select class="form-select" v-model="form.perUnitType"
                :class="{ 'is-invalid': ve.perUnitType }">
          <option value="procedure">Procedure</option>
          <option value="surface">Surface</option>
          <option value="canal">Canal</option>
          <option value="tooth">Tooth</option>
          <option value="arch">Arch</option>
          <option value="unit">Unit</option>
        </select>
        <div v-if="ve.perUnitType" class="invalid-feedback">{{ ve.perUnitType }}</div>
      </div>

      <!-- ── Threshold ───────────────────────────────────────────────────── -->
      <div class="col-md-6">
        <label class="form-label">Threshold (₱)</label>
        <div class="input-group">
          <span class="input-group-text">₱</span>
          <input type="number" class="form-control"
                 v-model.number="form.thresholdDisplay"
                 min="0" step="0.01" placeholder="No threshold" />
        </div>
        <span class="form-hint">Commission only earned if total exceeds this amount.</span>
      </div>

      <!-- Threshold Scope (required when threshold is set) -->
      <div v-if="form.thresholdDisplay" class="col-md-6">
        <label class="form-label required">Threshold scope</label>
        <select class="form-select" v-model="form.thresholdScope"
                :class="{ 'is-invalid': ve.thresholdScope }">
          <option value="">Select scope…</option>
          <option value="line">Line (single procedure)</option>
          <option value="record">Record (sum of all lines in record)</option>
        </select>
        <div v-if="ve.thresholdScope" class="invalid-feedback">{{ ve.thresholdScope }}</div>
        <span class="form-hint">
          "Record" means the threshold applies to the total of all qualifying procedures in the treatment record.
        </span>
      </div>

      <!-- Active status (edit only) -->
      <div v-if="rule" class="col-md-6">
        <label class="form-label">Status</label>
        <select class="form-select" v-model="form.isActive">
          <option :value="true">Active</option>
          <option :value="false">Inactive</option>
        </select>
      </div>

      <!-- Notes -->
      <div class="col-12">
        <label class="form-label">Notes</label>
        <textarea class="form-control" v-model="form.notes" rows="2"
                  placeholder="Optional description or context for this rule"></textarea>
      </div>

      <!-- ── Preview Panel ───────────────────────────────────────────────── -->
      <div class="col-12">
        <div class="card card-sm bg-light">
          <div class="card-body">
            <h4 class="card-title mb-2">
              <i class="icon ti ti-eye me-1"></i>Preview
            </h4>
            <div v-if="!previewAvailable" class="text-secondary small">
              Select a treatment and configure the rate to see a preview.
            </div>
            <template v-else>
              <div class="row g-2">
                <div class="col-md-4">
                  <div class="text-secondary small">Matches</div>
                  <div class="fw-medium">{{ previewTreatmentName }}</div>
                </div>
                <div class="col-md-4">
                  <div class="text-secondary small">Formula</div>
                  <div class="fw-medium">{{ previewFormula }}</div>
                </div>
                <div class="col-md-4">
                  <div class="text-secondary small">Sample commission</div>
                  <div class="fw-bold text-primary">{{ previewAmount }}</div>
                  <div class="text-secondary small">{{ previewBasis }}</div>
                </div>
              </div>
            </template>
          </div>
        </div>
      </div>
    </div>

    <template #footer-actions>
      <button class="btn btn-primary" :disabled="saving || conflicts.length > 0" @click="save">
        <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        {{ rule ? 'Save Changes' : 'Create Rule' }}
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, watch, computed, onMounted } from 'vue'
import { useCommissionsStore } from '@/stores/commissions'
import { useTreatmentsStore } from '@/stores/treatments'
import AppModal from '@/components/ui/AppModal.vue'

const props = defineProps({
  rule: { type: Object, default: null },
})

const emit = defineEmits(['saved'])
const visible = defineModel({ type: Boolean, default: false })

const store = useCommissionsStore()
const treatmentsStore = useTreatmentsStore()
const saving = ref(false)
const formError = ref('')
const conflicts = ref([])

// ── Treatment catalogue ───────────────────────────────────────────────────────
const treatmentCategories = computed(() => {
  const cats = [...new Set(treatmentsStore.treatments.map(t => t.category))].sort()
  return cats
})

function treatmentsByCategory(cat) {
  return treatmentsStore.treatments
    .filter(t => t.category === cat)
    .sort((a, b) => a.name.localeCompare(b.name))
}

function findTreatment(id) {
  return treatmentsStore.treatments.find(t => t.id === id)
}

// ── Form state ────────────────────────────────────────────────────────────────
const EMPTY_FORM = () => ({
  targetMode: 'treatment',
  treatmentId: '',
  clinicalRole: '',
  rateType: '',
  rateValueDisplay: null,
  perUnitType: 'procedure',
  procedureMatch: '',
  category: '',
  formula: null,
  thresholdDisplay: null,
  thresholdScope: '',
  isActive: true,
  notes: '',
})

const form = reactive(EMPTY_FORM())
const ve = reactive({
  treatmentId: '', clinicalRole: '', rateType: '', rateValue: '',
  perUnitType: '', procedureMatch: '', thresholdScope: '',
})

// ── Reset form when modal opens ───────────────────────────────────────────────
watch(visible, (val) => {
  if (!val) return
  formError.value = ''
  conflicts.value = []
  Object.keys(ve).forEach(k => { ve[k] = '' })

  if (props.rule) {
    // Edit mode — populate from existing rule
    form.targetMode = props.rule.treatmentId ? 'treatment' : 'pattern'
    form.treatmentId = props.rule.treatmentId || ''
    form.clinicalRole = props.rule.clinicalRole || ''
    form.rateType = props.rule.rateType || ''
    form.perUnitType = props.rule.perUnitType || 'procedure'
    form.procedureMatch = props.rule.procedureMatch || ''
    form.category = props.rule.category || ''
    form.formula = props.rule.formula || null
    form.thresholdScope = props.rule.thresholdScope || ''
    form.isActive = props.rule.isActive ?? true
    form.notes = props.rule.notes || ''

    // Convert stored values to display values
    if (props.rule.formula !== 'denture') {
      if (props.rule.rateType === 'percent') {
        form.rateValueDisplay = props.rule.rateValue / 100 // basis points → percent
      } else {
        form.rateValueDisplay = props.rule.rateValue / 100 // centavos → pesos
      }
    } else {
      form.rateValueDisplay = null
    }
    form.thresholdDisplay = props.rule.thresholdCents
      ? props.rule.thresholdCents / 100
      : null
  } else {
    Object.assign(form, EMPTY_FORM())
  }
})

// ── Load treatments on mount ──────────────────────────────────────────────────
onMounted(() => {
  if (!treatmentsStore.treatments.length) {
    treatmentsStore.fetchTreatments()
  }
})

// ── Treatment selection handler ───────────────────────────────────────────────
function onTreatmentSelected() {
  const t = findTreatment(form.treatmentId)
  if (t) {
    form.category = t.category
  }
  onRoleOrTreatmentChange()
}

// ── Conflict checking ─────────────────────────────────────────────────────────
async function onRoleOrTreatmentChange() {
  if (form.targetMode === 'treatment' && form.treatmentId && form.clinicalRole) {
    const excludeId = props.rule?.id || null
    conflicts.value = await store.checkConflicts(form.treatmentId, form.clinicalRole, excludeId)
  } else {
    conflicts.value = []
  }
}

// ── Preview computation ───────────────────────────────────────────────────────
const previewAvailable = computed(() => {
  if (form.formula === 'denture') return true
  if (form.targetMode === 'treatment' && form.treatmentId && form.rateType && form.rateValueDisplay != null) return true
  if (form.targetMode === 'pattern' && form.procedureMatch && form.rateType && form.rateValueDisplay != null) return true
  return false
})

const previewTreatmentName = computed(() => {
  if (form.targetMode === 'treatment' && form.treatmentId) {
    const t = findTreatment(form.treatmentId)
    return t ? t.name : '—'
  }
  return form.procedureMatch || form.category || 'Pattern match'
})

const previewFormula = computed(() => {
  if (form.formula === 'denture') return '(Lab Fee + ₱1,000) × 30%'
  if (form.rateType === 'percent') return `${form.rateValueDisplay}% of procedure fee`
  if (form.rateType === 'fixed') return `₱${(form.rateValueDisplay || 0).toFixed(2)} per ${form.perUnitType}`
  return '—'
})

const previewAmount = computed(() => {
  if (form.formula === 'denture') {
    // Sample: lab fee ₱5,000 → (5000 + 1000) × 30% = ₱1,800
    const sampleLabFee = 500000 // ₱5,000 in centavos
    const amount = ((sampleLabFee + 100000) * 3000) / 10000
    return fmtCents(amount)
  }

  let basePriceCents = 0
  if (form.targetMode === 'treatment' && form.treatmentId) {
    const t = findTreatment(form.treatmentId)
    basePriceCents = t?.basePriceCents || 0
  } else {
    basePriceCents = 100000 // Default ₱1,000 for pattern rules
  }

  if (form.rateType === 'percent' && form.rateValueDisplay != null) {
    const basisPoints = Math.round(form.rateValueDisplay * 100)
    const amount = (basePriceCents * basisPoints) / 10000
    return fmtCents(amount)
  }
  if (form.rateType === 'fixed' && form.rateValueDisplay != null) {
    const centavos = Math.round(form.rateValueDisplay * 100)
    const quantity = 1 // Default 1 unit for preview
    return fmtCents(centavos * quantity)
  }
  return '—'
})

const previewBasis = computed(() => {
  if (form.formula === 'denture') return 'Based on sample lab fee of ₱5,000'
  if (form.targetMode === 'treatment' && form.treatmentId) {
    const t = findTreatment(form.treatmentId)
    if (t) return `Based on base price ₱${(t.basePriceCents / 100).toFixed(2)}, qty 1`
  }
  if (form.targetMode === 'pattern') return 'Based on sample ₱1,000 procedure, qty 1'
  return ''
})

function fmtCents(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

// ── Display helpers ───────────────────────────────────────────────────────────
function roleLabel(role) {
  const map = {
    primary: 'Primary Dentist', assisting: 'Assisting Dentist',
    assistant: 'Assistant', assistant_2: '2nd Assistant', receptionist: 'Receptionist',
  }
  return map[role] || role
}

function rateDisplayShort(rule) {
  if (rule.rateType === 'percent') return `${(rule.rateValue / 100).toFixed(0)}%`
  return fmtCents(rule.rateValue)
}

// ── Validation ────────────────────────────────────────────────────────────────
function validate() {
  let valid = true

  // Treatment or pattern required
  if (form.targetMode === 'treatment') {
    ve.treatmentId = form.treatmentId ? '' : 'Please select a treatment.'
    if (ve.treatmentId) valid = false
    ve.procedureMatch = ''
  } else {
    ve.treatmentId = ''
    ve.procedureMatch = (form.procedureMatch.trim() || form.category)
      ? '' : 'Either a procedure match pattern or category is required.'
    if (ve.procedureMatch) valid = false
  }

  ve.clinicalRole = form.clinicalRole ? '' : 'Staff role is required.'
  if (ve.clinicalRole) valid = false

  if (form.formula !== 'denture') {
    ve.rateType = form.rateType ? '' : 'Rate type is required.'
    if (ve.rateType) valid = false

    if (form.rateValueDisplay == null || form.rateValueDisplay === '') {
      ve.rateValue = 'Rate value is required.'
      valid = false
    } else if (form.rateValueDisplay < 0) {
      ve.rateValue = 'Rate value must be non-negative.'
      valid = false
    } else if (form.rateType === 'percent' && form.rateValueDisplay > 100) {
      ve.rateValue = 'Percent cannot exceed 100%.'
      valid = false
    } else {
      ve.rateValue = ''
    }
  } else {
    ve.rateType = ''
    ve.rateValue = ''
  }

  ve.perUnitType = form.perUnitType ? '' : 'Per unit type is required.'
  if (ve.perUnitType) valid = false

  // Threshold scope required when threshold is set
  if (form.thresholdDisplay) {
    ve.thresholdScope = form.thresholdScope ? '' : 'Threshold scope is required when a threshold is set.'
    if (ve.thresholdScope) valid = false
  } else {
    ve.thresholdScope = ''
  }

  return valid
}

// ── Save ──────────────────────────────────────────────────────────────────────
async function save() {
  if (!validate()) return
  saving.value = true
  formError.value = ''

  // Convert display values to stored values
  let rateType = form.rateType
  let rateValue
  if (form.formula === 'denture') {
    rateType = 'percent'
    rateValue = 3000 // 30% in basis points
  } else if (form.rateType === 'percent') {
    rateValue = Math.round(form.rateValueDisplay * 100) // percent → basis points
  } else {
    rateValue = Math.round(form.rateValueDisplay * 100) // pesos → centavos
  }

  const thresholdCents = form.thresholdDisplay
    ? Math.round(form.thresholdDisplay * 100)
    : null

  // Determine treatment_id, category, procedure_match based on target mode
  let treatmentId = null
  let category = null
  let procedureMatch = null

  if (form.targetMode === 'treatment') {
    treatmentId = form.treatmentId || null
    // Auto-populate category from treatment
    const t = findTreatment(form.treatmentId)
    category = t?.category || null
    procedureMatch = null
  } else {
    treatmentId = null
    procedureMatch = form.procedureMatch.trim() || null
    category = form.category.trim() || null
  }

  const input = {
    treatmentId,
    category,
    procedureMatch,
    clinicalRole: form.clinicalRole,
    rateType,
    rateValue,
    perUnitType: form.perUnitType || 'procedure',
    formula: form.formula || null,
    thresholdCents,
    thresholdScope: thresholdCents ? (form.thresholdScope || null) : null,
    notes: form.notes.trim() || null,
  }

  try {
    if (props.rule) {
      await store.updateRule(props.rule.id, { ...input, isActive: form.isActive })
    } else {
      await store.createRule(input)
    }
    visible.value = false
    emit('saved')
  } catch (e) {
    formError.value = e.message || store.error || 'Failed to save commission rule.'
  } finally {
    saving.value = false
  }
}
</script>
