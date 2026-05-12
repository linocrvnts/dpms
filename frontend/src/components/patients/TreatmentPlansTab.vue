<template>
  <div>
    <!-- Success alert -->
    <div v-if="successMsg" class="alert alert-success alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-check"></i></div>
      <div>{{ successMsg }}</div>
      <a class="btn-close" @click="successMsg = ''" aria-label="close"></a>
    </div>

    <!-- Error alert -->
    <div v-if="errorMsg" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ errorMsg }}</div>
      <a class="btn-close" @click="errorMsg = ''" aria-label="close"></a>
    </div>

    <div class="card">
      <div class="card-header">
        <h3 class="card-title">Treatment Plans</h3>
        <div class="card-options">
          <button class="btn btn-primary btn-sm" @click="openCreate">
            <i class="icon ti ti-plus me-1"></i> New Plan
          </button>
        </div>
      </div>

      <!-- Loading -->
      <div v-if="loading" class="card-body text-center text-secondary py-5">
        <div class="spinner-border spinner-border-sm me-2" role="status"></div>
        Loading treatment plans…
      </div>

      <!-- Empty -->
      <div v-else-if="plans.length === 0" class="card-body text-center text-secondary py-5">
        <i class="icon ti ti-clipboard-list" style="font-size:3rem;opacity:.3;"></i>
        <div class="mt-2">No treatment plans yet. Create one for multi-session treatments.</div>
      </div>

      <!-- Plans list -->
      <div v-else class="list-group list-group-flush">
        <div v-for="plan in plans" :key="plan.id"
             class="list-group-item cursor-pointer"
             role="button" tabindex="0"
             @click="openEdit(plan)"
             @keydown.enter.prevent="openEdit(plan)"
             @keydown.space.prevent="openEdit(plan)">
          <div class="row align-items-center">
            <div class="col-auto">
              <span :class="`avatar bg-${plan.status === 'completed' ? 'green' : 'blue'}-lt`">
                <i :class="`ti ti-${plan.status === 'completed' ? 'circle-check' : 'refresh'}`"></i>
              </span>
            </div>
            <div class="col">
              <div class="d-flex align-items-center gap-2">
                <strong>{{ plan.treatmentName }}</strong>
                <span v-if="plan.status === 'completed'" class="badge bg-green-lt">Completed</span>
                <span v-else class="badge bg-blue-lt">In Progress</span>
              </div>
              <div class="text-secondary small mt-1">
                <span v-if="formatTeeth(plan.toothNumbers) !== '—'">
                  Tooth {{ formatTeeth(plan.toothNumbers) }} ·
                </span>
                Session {{ plan.completedSessions }}
                <template v-if="plan.estimatedSessions"> / ~{{ plan.estimatedSessions }}</template>
                · {{ paymentModeLabel(plan.paymentMode) }}
                <span v-if="plan.downPaymentInvoiceId" class="ms-1">
                  · <span class="badge bg-cyan-lt">Invoice generated</span>
                </span>
              </div>
            </div>
            <div class="col-auto text-end">
              <div class="fw-medium">{{ pricingSummary(plan) }}</div>
              <div class="text-secondary small">{{ formatDate(plan.createdAt) }}</div>
            </div>
            <div class="col-auto" @click.stop>
              <div class="dropdown">
                <a href="#" class="btn btn-ghost-secondary btn-icon btn-sm"
                   data-bs-toggle="dropdown" aria-expanded="false">
                  <i class="icon ti ti-dots-vertical"></i>
                </a>
                <div class="dropdown-menu dropdown-menu-end">
                  <a href="#" class="dropdown-item" @click.prevent="openEdit(plan)">
                    <i class="ti ti-edit dropdown-item-icon"></i> Edit
                  </a>
                  <a v-if="plan.status === 'in_progress'" href="#" class="dropdown-item"
                     @click.prevent="openComplete(plan)">
                    <i class="ti ti-circle-check dropdown-item-icon"></i> Mark Complete
                  </a>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Create / Edit modal -->
    <AppModal
      id="modal-treatment-plan"
      :title="editingPlan ? 'Edit Treatment Plan' : 'New Treatment Plan'"
      v-model="showModal"
      size="lg"
    >
      <div v-if="modalError" class="alert alert-danger mb-3" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ modalError }}</div>
      </div>

      <form id="plan-form" @submit.prevent="savePlan">
        <div class="row g-3">
          <!-- Treatment (only on create) -->
          <div v-if="!editingPlan" class="col-md-8">
            <label class="form-label required" for="plan-treatment">Treatment</label>
            <select class="form-select" id="plan-treatment" v-model="planForm.treatmentId">
              <option value="">Select treatment…</option>
              <option v-for="t in multiSessionTreatments" :key="t.id" :value="t.id">
                {{ t.name }} ({{ t.category }})
              </option>
            </select>
            <small class="form-hint">Only multi-session treatments are shown.</small>
          </div>
          <div v-else class="col-md-8">
            <label class="form-label">Treatment</label>
            <input type="text" class="form-control" disabled :value="editingPlan.treatmentName" />
          </div>

          <!-- Tooth numbers -->
          <div class="col-md-4">
            <label class="form-label" for="plan-teeth">Tooth number/s</label>
            <input type="text" class="form-control" id="plan-teeth"
                   v-model="planForm.toothNumbersRaw" placeholder="e.g. 46, 47" />
          </div>

          <!-- Estimated sessions -->
          <div class="col-md-4">
            <label class="form-label" for="plan-sessions">Estimated sessions</label>
            <input type="number" class="form-control" id="plan-sessions"
                   v-model.number="planForm.estimatedSessions" min="1"
                   placeholder="Open-ended" />
            <small class="form-hint">Leave blank if unknown.</small>
          </div>

          <!-- Payment mode -->
          <div class="col-md-8">
            <label class="form-label required" for="plan-payment-mode">Payment mode</label>
            <select class="form-select" id="plan-payment-mode" v-model="planForm.paymentMode">
              <option value="">Select…</option>
              <option value="per_session">Per session (fixed charge each visit)</option>
              <option value="half_down">Half down, balance on completion</option>
              <option value="deposit_balance">Deposit + deferred final price</option>
            </select>
          </div>

          <!-- Per session: session price -->
          <div v-if="planForm.paymentMode === 'per_session'" class="col-md-6">
            <label class="form-label required" for="plan-session-price">Session price (₱)</label>
            <div class="input-group">
              <span class="input-group-text">₱</span>
              <input type="number" class="form-control" id="plan-session-price"
                     v-model.number="planForm.sessionPriceDisplay" min="0" step="0.01" />
            </div>
          </div>

          <!-- Half down: agreed price -->
          <div v-if="planForm.paymentMode === 'half_down'" class="col-md-6">
            <label class="form-label required" for="plan-agreed-price">Agreed total price (₱)</label>
            <div class="input-group">
              <span class="input-group-text">₱</span>
              <input type="number" class="form-control" id="plan-agreed-price"
                     v-model.number="planForm.agreedPriceDisplay" min="0" step="0.01" />
            </div>
          </div>
          <div v-if="planForm.paymentMode === 'half_down'" class="col-md-6">
            <label class="form-label">Down payment (auto-calculated)</label>
            <div class="input-group">
              <span class="input-group-text">₱</span>
              <input type="text" class="form-control bg-light" readonly
                     :value="formatNumber(planForm.agreedPriceDisplay / 2)" />
            </div>
            <small class="form-hint">50% of agreed price.</small>
          </div>

          <!-- Deposit balance: down payment -->
          <div v-if="planForm.paymentMode === 'deposit_balance'" class="col-md-6">
            <label class="form-label required" for="plan-deposit">Deposit amount (₱)</label>
            <div class="input-group">
              <span class="input-group-text">₱</span>
              <input type="number" class="form-control" id="plan-deposit"
                     v-model.number="planForm.downPaymentDisplay" min="0" step="0.01" />
            </div>
            <small class="form-hint">Final price will be set when treatment is completed.</small>
          </div>

          <!-- Final price (only on edit, deposit_balance, completed) -->
          <div v-if="editingPlan && planForm.paymentMode === 'deposit_balance' && editingPlan.status === 'completed'" class="col-md-6">
            <label class="form-label">Final price (₱)</label>
            <div class="input-group">
              <span class="input-group-text">₱</span>
              <input type="number" class="form-control" id="plan-final-price"
                     v-model.number="planForm.finalPriceDisplay" min="0" step="0.01" />
            </div>
          </div>

          <!-- Notes -->
          <div class="col-12">
            <label class="form-label" for="plan-notes">Notes</label>
            <textarea class="form-control" id="plan-notes" rows="2"
                      v-model="planForm.notes" placeholder="Optional notes…"></textarea>
          </div>
        </div>
      </form>

      <template #footer-actions>
        <button type="submit" form="plan-form" class="btn btn-primary" :disabled="saving">
          <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
          {{ editingPlan ? 'Save Changes' : 'Create Plan' }}
        </button>
      </template>
    </AppModal>

    <!-- Complete modal -->
    <AppModal
      id="modal-complete-plan"
      title="Complete Treatment Plan"
      v-model="showCompleteModal"
    >
      <div v-if="completingPlan" class="mb-3">
        <p>
          Mark <strong>{{ completingPlan.treatmentName }}</strong>
          <span v-if="formatTeeth(completingPlan.toothNumbers) !== '—'">
            (tooth {{ formatTeeth(completingPlan.toothNumbers) }})
          </span>
          as completed?
        </p>
        <p class="text-secondary small">
          Sessions completed: {{ completingPlan.completedSessions }}
          <template v-if="completingPlan.estimatedSessions"> / ~{{ completingPlan.estimatedSessions }}</template>
        </p>

        <!-- Final price for deposit_balance -->
        <div v-if="completingPlan.paymentMode === 'deposit_balance'" class="mt-3">
          <label class="form-label required" for="complete-final-price">Final price (₱)</label>
          <div class="input-group">
            <span class="input-group-text">₱</span>
            <input type="number" class="form-control" id="complete-final-price"
                   v-model.number="completeFinalPriceDisplay" min="0" step="0.01" />
          </div>
          <small class="form-hint">
            Deposit paid: {{ formatMoney(completingPlan.downPaymentCents) }}.
            Balance will be: {{ formatMoney(Math.round(completeFinalPriceDisplay * 100) - (completingPlan.downPaymentCents ?? 0)) }}
          </small>
        </div>
      </div>

      <template #footer-actions>
        <button type="button" class="btn btn-success" :disabled="saving" @click="confirmComplete">
          <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
          <i v-else class="icon ti ti-circle-check me-1"></i>
          Mark Complete
        </button>
      </template>
    </AppModal>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, watch } from 'vue'
import AppModal from '@/components/ui/AppModal.vue'
import { useTreatmentPlansStore } from '@/stores/treatmentPlans'
import { useTreatmentsStore } from '@/stores/treatments'

const props = defineProps({
  patientId: { type: String, required: true },
})

const plansStore = useTreatmentPlansStore()
const treatmentsStore = useTreatmentsStore()

const loading    = ref(false)
const plans      = ref([])
const successMsg = ref('')
const errorMsg   = ref('')
const saving     = ref(false)

// Multi-session treatments for the dropdown
const multiSessionTreatments = computed(() =>
  treatmentsStore.treatments.filter(t => t.isMultiSession && t.isActive)
)

// ── Load ──────────────────────────────────────────────────────────────────────
async function loadPlans() {
  loading.value = true
  try {
    await plansStore.fetchPlans({ patientId: props.patientId, pageSize: 100 })
    plans.value = plansStore.plans
  } catch (e) {
    errorMsg.value = e.message ?? 'Failed to load treatment plans.'
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  loadPlans()
  if (!treatmentsStore.treatments.length) treatmentsStore.fetchTreatments()
})

// ── Create / Edit modal ───────────────────────────────────────────────────────
const showModal    = ref(false)
const editingPlan  = ref(null)
const modalError   = ref('')

const planForm = reactive({
  treatmentId:          '',
  toothNumbersRaw:     '',
  estimatedSessions:   null,
  paymentMode:         '',
  sessionPriceDisplay: 0,
  agreedPriceDisplay:  0,
  downPaymentDisplay:  0,
  finalPriceDisplay:   0,
  notes:               '',
})

function openCreate() {
  editingPlan.value = null
  modalError.value  = ''
  Object.assign(planForm, {
    treatmentId: '', toothNumbersRaw: '', estimatedSessions: null,
    paymentMode: '', sessionPriceDisplay: 0, agreedPriceDisplay: 0,
    downPaymentDisplay: 0, finalPriceDisplay: 0, notes: '',
  })
  showModal.value = true
}

function openEdit(plan) {
  editingPlan.value = plan
  modalError.value  = ''
  Object.assign(planForm, {
    treatmentId:          plan.treatmentId,
    toothNumbersRaw:     formatTeeth(plan.toothNumbers),
    estimatedSessions:   plan.estimatedSessions ?? null,
    paymentMode:         plan.paymentMode,
    sessionPriceDisplay: (plan.sessionPriceCents ?? 0) / 100,
    agreedPriceDisplay:  (plan.agreedPriceCents ?? 0) / 100,
    downPaymentDisplay:  (plan.downPaymentCents ?? 0) / 100,
    finalPriceDisplay:   (plan.finalPriceCents ?? 0) / 100,
    notes:               plan.notes ?? '',
  })
  showModal.value = true
}

// Pre-fill defaults when treatment is selected
watch(() => planForm.treatmentId, (id) => {
  if (!id || editingPlan.value) return
  const t = treatmentsStore.treatments.find(t => t.id === id)
  if (t) {
    if (t.defaultSessions) planForm.estimatedSessions = t.defaultSessions
    if (t.defaultPaymentMode) planForm.paymentMode = t.defaultPaymentMode
    // Pre-fill price from catalogue
    if (t.basePriceCents) {
      planForm.agreedPriceDisplay  = t.basePriceCents / 100
      planForm.sessionPriceDisplay = t.basePriceCents / 100
    }
  }
})

async function savePlan() {
  modalError.value = ''

  if (!editingPlan.value && !planForm.treatmentId) {
    modalError.value = 'Please select a treatment.'; return
  }
  if (!planForm.paymentMode) {
    modalError.value = 'Please select a payment mode.'; return
  }
  if (planForm.paymentMode === 'per_session' && !planForm.sessionPriceDisplay) {
    modalError.value = 'Session price is required.'; return
  }
  if (planForm.paymentMode === 'half_down' && !planForm.agreedPriceDisplay) {
    modalError.value = 'Agreed price is required.'; return
  }
  if (planForm.paymentMode === 'deposit_balance' && !planForm.downPaymentDisplay) {
    modalError.value = 'Deposit amount is required.'; return
  }

  saving.value = true
  try {
    if (!editingPlan.value) {
      // Create
      const toothNumbers = planForm.toothNumbersRaw.trim()
        ? JSON.stringify(planForm.toothNumbersRaw.split(',').map(s => s.trim()).filter(Boolean))
        : '[]'

      await plansStore.createPlan({
        patientId:         props.patientId,
        treatmentId:       planForm.treatmentId,
        toothNumbers,
        estimatedSessions: planForm.estimatedSessions || null,
        paymentMode:       planForm.paymentMode,
        agreedPriceCents:  planForm.paymentMode === 'half_down'
          ? Math.round(planForm.agreedPriceDisplay * 100) : null,
        sessionPriceCents: planForm.paymentMode === 'per_session'
          ? Math.round(planForm.sessionPriceDisplay * 100) : null,
        downPaymentCents:  planForm.paymentMode === 'deposit_balance'
          ? Math.round(planForm.downPaymentDisplay * 100) : null,
        notes: planForm.notes.trim() || null,
      })
      successMsg.value = 'Treatment plan created.'
    } else {
      // Update
      await plansStore.updatePlan(editingPlan.value.id, {
        estimatedSessions: planForm.estimatedSessions || null,
        paymentMode:       planForm.paymentMode || null,
        agreedPriceCents:  planForm.paymentMode === 'half_down'
          ? Math.round(planForm.agreedPriceDisplay * 100) : null,
        sessionPriceCents: planForm.paymentMode === 'per_session'
          ? Math.round(planForm.sessionPriceDisplay * 100) : null,
        downPaymentCents:  planForm.paymentMode === 'deposit_balance'
          ? Math.round(planForm.downPaymentDisplay * 100) : null,
        finalPriceCents:   planForm.paymentMode === 'deposit_balance' && planForm.finalPriceDisplay
          ? Math.round(planForm.finalPriceDisplay * 100) : null,
        notes: planForm.notes.trim() || null,
      })
      successMsg.value = 'Treatment plan updated.'
    }
    showModal.value = false
    await loadPlans()
  } catch (e) {
    modalError.value = e.message ?? 'Failed to save plan.'
  } finally {
    saving.value = false
  }
}

// ── Complete modal ────────────────────────────────────────────────────────────
const showCompleteModal        = ref(false)
const completingPlan           = ref(null)
const completeFinalPriceDisplay = ref(0)

function openComplete(plan) {
  completingPlan.value           = plan
  completeFinalPriceDisplay.value = 0
  showCompleteModal.value        = true
}

async function confirmComplete() {
  if (!completingPlan.value) return

  if (completingPlan.value.paymentMode === 'deposit_balance' && !completeFinalPriceDisplay.value) {
    errorMsg.value = 'Final price is required for deposit + balance plans.'
    showCompleteModal.value = false
    return
  }

  saving.value = true
  try {
    const finalPriceCents = completingPlan.value.paymentMode === 'deposit_balance'
      ? Math.round(completeFinalPriceDisplay.value * 100)
      : null

    await plansStore.completePlan(completingPlan.value.id, finalPriceCents)
    successMsg.value = 'Treatment plan marked as completed.'
    showCompleteModal.value = false
    await loadPlans()
  } catch (e) {
    errorMsg.value = e.message ?? 'Failed to complete plan.'
    showCompleteModal.value = false
  } finally {
    saving.value = false
  }
}

// ── Helpers ───────────────────────────────────────────────────────────────────
function formatTeeth(json) {
  try {
    const a = JSON.parse(json || '[]')
    return a.length ? a.join(', ') : '—'
  } catch { return '—' }
}

function formatDate(d) {
  if (!d) return '—'
  return new Date(d).toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' })
}

function formatMoney(cents) {
  if (cents == null) return '₱0.00'
  return '₱' + (cents / 100).toLocaleString('en-PH', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
}

function formatNumber(val) {
  return (Number(val) || 0).toLocaleString('en-PH', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
}

function paymentModeLabel(mode) {
  const labels = {
    per_session: 'Per session',
    half_down: 'Half down',
    deposit_balance: 'Deposit + balance',
  }
  return labels[mode] ?? mode
}

function pricingSummary(plan) {
  if (plan.paymentMode === 'per_session') {
    return formatMoney(plan.sessionPriceCents) + '/session'
  }
  if (plan.paymentMode === 'half_down') {
    return formatMoney(plan.agreedPriceCents) + ' total'
  }
  if (plan.paymentMode === 'deposit_balance') {
    if (plan.finalPriceCents) return formatMoney(plan.finalPriceCents) + ' final'
    return formatMoney(plan.downPaymentCents) + ' deposit'
  }
  return '—'
}
</script>
