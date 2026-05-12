<template>
  <AppModal
    v-model="visible"
    id="commission-override-modal"
    title="Override Commission"
  >
    <div v-if="entry" class="space-y-3">
      <!-- Computed amount (read-only) -->
      <div class="mb-3">
        <label class="form-label">Computed Amount</label>
        <input
          type="text"
          class="form-control"
          :value="fmt(entry.computedAmountCents)"
          disabled
          readonly
        />
        <span class="form-hint">Original system-calculated commission</span>
      </div>

      <!-- Override amount -->
      <div class="mb-3">
        <label class="form-label required">Override Amount (₱)</label>
        <input
          type="number"
          class="form-control"
          :class="{ 'is-invalid': submitted && !overrideAmount }"
          v-model.number="overrideAmount"
          step="0.01"
          min="0"
          placeholder="Enter amount in pesos"
        />
        <div v-if="submitted && !overrideAmount" class="invalid-feedback">
          Override amount is required.
        </div>
      </div>

      <!-- Reason -->
      <div class="mb-3">
        <label class="form-label required">Reason</label>
        <textarea
          class="form-control"
          :class="{ 'is-invalid': submitted && !reason.trim() }"
          v-model="reason"
          rows="3"
          placeholder="Explain why this commission is being overridden"
        ></textarea>
        <div v-if="submitted && !reason.trim()" class="invalid-feedback">
          A reason is required for overrides.
        </div>
      </div>

      <!-- Error -->
      <div v-if="commissionsStore.error" class="alert alert-danger" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ commissionsStore.error }}</div>
      </div>
    </div>

    <template #footer-actions>
      <button
        class="btn btn-primary"
        :disabled="commissionsStore.loading"
        @click="save"
      >
        <span v-if="commissionsStore.loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
        Save Override
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, watch } from 'vue'
import { useCommissionsStore } from '@/stores/commissions'
import AppModal from '@/components/ui/AppModal.vue'

const props = defineProps({
  entry: { type: Object, default: null },
})

const emit = defineEmits(['saved'])
const visible = defineModel({ type: Boolean, default: false })

const commissionsStore = useCommissionsStore()

const overrideAmount = ref(null)
const reason = ref('')
const submitted = ref(false)

// Reset form when modal opens
watch(visible, (val) => {
  if (val) {
    submitted.value = false
    reason.value = ''
    // Pre-fill with current final amount in pesos
    overrideAmount.value = props.entry
      ? (props.entry.finalAmountCents / 100)
      : null
    commissionsStore.error = ''
  }
})

async function save() {
  submitted.value = true

  if (!overrideAmount.value || !reason.value.trim()) return
  if (!props.entry) return

  // Convert pesos to centavos
  const overrideAmountCents = Math.round(overrideAmount.value * 100)

  try {
    await commissionsStore.overrideCommission(
      props.entry.id,
      overrideAmountCents,
      reason.value.trim(),
    )
    visible.value = false
    emit('saved')
  } catch {
    // Error is already set in the store
  }
}

// Formatter
function fmt(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}
</script>
