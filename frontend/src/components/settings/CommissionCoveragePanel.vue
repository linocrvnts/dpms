<template>
  <div class="card-body border-bottom py-3">
    <div class="d-flex align-items-center gap-2 cursor-pointer"
         role="button" tabindex="0"
         @click="expanded = !expanded"
         @keydown.enter.prevent="expanded = !expanded"
         @keydown.space.prevent="expanded = !expanded">
      <i class="icon ti" :class="expanded ? 'ti-chevron-down' : 'ti-chevron-right'"></i>
      <h4 class="mb-0">Coverage Report</h4>
      <span v-if="!loading" class="badge bg-blue-lt ms-1">
        {{ coveredCount }}/{{ totalTreatments }} treatments covered
      </span>
    </div>

    <template v-if="expanded">
      <div v-if="loading" class="text-center text-secondary py-3">
        <div class="spinner-border spinner-border-sm me-2" role="status"></div>
        Loading coverage data…
      </div>

      <template v-else>
        <!-- Summary KPIs -->
        <div class="row g-3 mt-3">
          <div class="col-6 col-md-3">
            <div class="card card-sm">
              <div class="card-body text-center">
                <div class="text-secondary small">Covered</div>
                <div class="h3 mb-0 text-success">{{ coveredCount }}</div>
              </div>
            </div>
          </div>
          <div class="col-6 col-md-3">
            <div class="card card-sm">
              <div class="card-body text-center">
                <div class="text-secondary small">Uncovered</div>
                <div class="h3 mb-0" :class="uncoveredCount > 0 ? 'text-warning' : 'text-secondary'">{{ uncoveredCount }}</div>
              </div>
            </div>
          </div>
          <div class="col-6 col-md-3">
            <div class="card card-sm">
              <div class="card-body text-center">
                <div class="text-secondary small">Pattern-Only</div>
                <div class="h3 mb-0 text-info">{{ patternOnlyCount }}</div>
              </div>
            </div>
          </div>
          <div class="col-6 col-md-3">
            <div class="card card-sm">
              <div class="card-body text-center">
                <div class="text-secondary small">Conflicts</div>
                <div class="h3 mb-0" :class="conflictCount > 0 ? 'text-danger' : 'text-secondary'">{{ conflictCount }}</div>
              </div>
            </div>
          </div>
        </div>

        <!-- Uncovered treatments -->
        <div v-if="uncoveredTreatments.length" class="mt-3">
          <h5 class="text-warning mb-2">
            <i class="icon ti ti-alert-triangle me-1"></i>Treatments Without Commission Rules
          </h5>
          <div class="table-responsive">
            <table class="table table-sm table-vcenter">
              <thead>
                <tr>
                  <th>Treatment</th>
                  <th>Category</th>
                  <th>Base Price</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="t in uncoveredTreatments" :key="t.id">
                  <td>{{ t.name }}</td>
                  <td><span class="badge bg-secondary-lt">{{ t.category }}</span></td>
                  <td>{{ fmt(t.basePriceCents) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <!-- Pattern-only rules -->
        <div v-if="patternOnlyRules.length" class="mt-3">
          <h5 class="text-info mb-2">
            <i class="icon ti ti-regex me-1"></i>Pattern-Only Rules (No Treatment Link)
          </h5>
          <div class="table-responsive">
            <table class="table table-sm table-vcenter">
              <thead>
                <tr>
                  <th>Pattern</th>
                  <th>Role</th>
                  <th>Rate</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="r in patternOnlyRules" :key="r.id">
                  <td><code>{{ r.procedureMatch || r.category }}</code></td>
                  <td><span class="badge bg-blue-lt">{{ roleLabel(r.clinicalRole) }}</span></td>
                  <td>{{ rateDisplay(r) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <!-- Conflicts (duplicate treatment_id + role) -->
        <div v-if="conflictGroups.length" class="mt-3">
          <h5 class="text-danger mb-2">
            <i class="icon ti ti-alert-circle me-1"></i>Duplicate / Conflicting Rules
          </h5>
          <div v-for="group in conflictGroups" :key="group.key" class="mb-2">
            <div class="fw-medium">{{ group.treatmentName }} — {{ roleLabel(group.clinicalRole) }}</div>
            <div class="text-secondary small">{{ group.count }} active rules (expected: 1)</div>
          </div>
        </div>

        <!-- All clear -->
        <div v-if="!uncoveredTreatments.length && !patternOnlyRules.length && !conflictGroups.length" class="mt-3 text-center text-success py-3">
          <i class="icon ti ti-circle-check" style="font-size:2rem;"></i>
          <div class="mt-1">All treatments are covered and no conflicts detected.</div>
        </div>
      </template>
    </template>
  </div>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { useTreatmentsStore } from '@/stores/treatments'
import { useCommissionsStore } from '@/stores/commissions'

const props = defineProps({
  rules: { type: Array, default: () => [] },
})

const treatmentsStore = useTreatmentsStore()
const commissionsStore = useCommissionsStore()

const expanded = ref(false)
const loading = computed(() => treatmentsStore.loading || commissionsStore.rulesLoading)

// ── Computed coverage data ────────────────────────────────────────────────────

const totalTreatments = computed(() => treatmentsStore.treatments.filter(t => t.isActive).length)

/** Set of treatment IDs that have at least one active commission rule */
const coveredTreatmentIds = computed(() => {
  const ids = new Set()
  for (const r of props.rules) {
    if (r.treatmentId && r.isActive) ids.add(r.treatmentId)
  }
  return ids
})

const coveredCount = computed(() => coveredTreatmentIds.value.size)
const uncoveredCount = computed(() => totalTreatments.value - coveredCount.value)

const uncoveredTreatments = computed(() =>
  treatmentsStore.treatments
    .filter(t => t.isActive && !coveredTreatmentIds.value.has(t.id))
    .sort((a, b) => a.category.localeCompare(b.category) || a.name.localeCompare(b.name))
)

/** Rules that have no treatment_id (pattern-only) */
const patternOnlyRules = computed(() =>
  props.rules.filter(r => !r.treatmentId && r.isActive)
)
const patternOnlyCount = computed(() => patternOnlyRules.value.length)

/** Groups of rules where same treatment_id + clinical_role has multiple active entries */
const conflictGroups = computed(() => {
  const map = new Map()
  for (const r of props.rules) {
    if (!r.treatmentId || !r.isActive) continue
    const key = `${r.treatmentId}:${r.clinicalRole}`
    if (!map.has(key)) {
      map.set(key, { key, treatmentName: r.treatmentName || '?', clinicalRole: r.clinicalRole, count: 0 })
    }
    map.get(key).count++
  }
  return [...map.values()].filter(g => g.count > 1)
})
const conflictCount = computed(() => conflictGroups.value.length)

// ── Load treatments if not already loaded ─────────────────────────────────────
watch(expanded, (val) => {
  if (val && !treatmentsStore.treatments.length) {
    treatmentsStore.fetchTreatments()
  }
})

// ── Display helpers ───────────────────────────────────────────────────────────
function roleLabel(role) {
  const map = {
    primary: 'Primary Dentist', assisting: 'Assisting Dentist',
    assistant: 'Assistant', assistant_2: '2nd Assistant', receptionist: 'Receptionist',
  }
  return map[role] || role
}

function rateDisplay(rule) {
  if (rule.formula === 'denture') return 'Denture formula'
  if (rule.rateType === 'percent') return `${(rule.rateValue / 100).toFixed(0)}%`
  return fmt(rule.rateValue)
}

function fmt(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}
</script>
