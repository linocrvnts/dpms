<template>
  <AppModal
    v-model="visible"
    id="commission-breakdown-modal"
    title="Commission Breakdown"
    size="lg"
  >
    <div v-if="staffName" class="mb-3">
      <span class="text-secondary">Staff:</span>
      <strong class="ms-1">{{ staffName }}</strong>
    </div>

    <div v-if="commissionsStore.loading" class="text-center text-secondary py-5">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading commissions…
    </div>

    <div v-else-if="commissionsStore.error" class="alert alert-danger" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ commissionsStore.error }}</div>
    </div>

    <div v-else-if="commissionsStore.breakdown.length === 0" class="text-center text-secondary py-4">
      No commission entries for this period.
    </div>

    <div v-else class="table-responsive">
      <table class="table table-sm table-vcenter">
        <thead>
          <tr>
            <th>Procedure</th>
            <th class="text-end">Amount Charged</th>
            <th class="text-end">Commission</th>
            <th>Status</th>
            <th>Earned Date</th>
            <th v-if="isAdmin"></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="entry in commissionsStore.breakdown" :key="entry.id">
            <td>{{ procedureName(entry) }}</td>
            <td class="text-end">{{ fmt(amountCharged(entry)) }}</td>
            <td class="text-end">{{ fmt(entry.finalAmountCents) }}</td>
            <td>
              <span :class="statusBadgeClass(entry.status)">{{ entry.status }}</span>
            </td>
            <td>{{ formatDate(entry.earnedAt) }}</td>
            <td v-if="isAdmin" @click.stop>
              <button
                v-if="entry.status === 'earned'"
                class="btn btn-sm btn-ghost-secondary"
                @click="openOverride(entry)"
              >
                Override
              </button>
            </td>
          </tr>
        </tbody>
        <tfoot>
          <tr class="fw-bold">
            <td colspan="2">Total</td>
            <td class="text-end">{{ fmt(totalCommission) }}</td>
            <td :colspan="isAdmin ? 3 : 2"></td>
          </tr>
        </tfoot>
      </table>
    </div>

    <!-- Override modal -->
    <CommissionOverrideModal
      v-model="showOverrideModal"
      :entry="selectedEntry"
      @saved="onOverrideSaved"
    />

    <template #footer-actions>
      <!-- No primary action needed -->
    </template>
  </AppModal>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { useCommissionsStore } from '@/stores/commissions'
import { useAuthStore } from '@/stores/auth'
import AppModal from '@/components/ui/AppModal.vue'
import CommissionOverrideModal from './CommissionOverrideModal.vue'

const props = defineProps({
  userId:    { type: String, default: null },
  dateFrom:  { type: String, default: null },
  dateTo:    { type: String, default: null },
  staffName: { type: String, default: '' },
})

const visible = defineModel({ type: Boolean, default: false })

const commissionsStore = useCommissionsStore()
const authStore = useAuthStore()

const isAdmin = computed(() => authStore.user?.role === 'admin')

// Fetch breakdown when modal opens
watch(visible, (val) => {
  if (val && props.userId && props.dateFrom && props.dateTo) {
    commissionsStore.fetchBreakdown(props.userId, props.dateFrom, props.dateTo)
  }
})

// Total commission
const totalCommission = computed(() =>
  commissionsStore.breakdown.reduce((sum, e) => sum + (e.finalAmountCents ?? 0), 0)
)

// Extract procedure name from rule_snapshot or computation_details
function procedureName(entry) {
  const details = entry.computationDetails
  if (details?.procedure_name) return details.procedure_name
  const snapshot = entry.ruleSnapshot
  if (snapshot?.procedure_match) return snapshot.procedure_match
  if (snapshot?.category) return snapshot.category
  return entry.clinicalRole
}

// Extract amount charged from computation_details
function amountCharged(entry) {
  const details = entry.computationDetails
  if (details?.line_amount_cents != null) return details.line_amount_cents
  return null
}

// Status badge classes
function statusBadgeClass(status) {
  const map = {
    earned:     'badge bg-green-lt',
    overridden: 'badge bg-orange-lt',
    voided:     'badge bg-red-lt',
  }
  return map[status] ?? 'badge bg-secondary-lt'
}

// Override modal
const showOverrideModal = ref(false)
const selectedEntry = ref(null)

function openOverride(entry) {
  selectedEntry.value = entry
  showOverrideModal.value = true
}

function onOverrideSaved() {
  // Refresh breakdown data
  if (props.userId && props.dateFrom && props.dateTo) {
    commissionsStore.fetchBreakdown(props.userId, props.dateFrom, props.dateTo)
  }
}

// Formatters
function fmt(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

function formatDate(d) {
  if (!d) return '—'
  return new Date(d).toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}
</script>
