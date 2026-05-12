<template>
  <div class="card-header">
    <h3 class="card-title">Commission Rules</h3>
    <div class="card-actions">
      <button class="btn btn-primary btn-sm" @click="openCreate">
        <i class="icon ti ti-plus me-1"></i>Add Rule
      </button>
    </div>
  </div>

  <!-- Filter bar -->
  <div class="card-body py-3">
    <div class="d-flex flex-wrap gap-2 align-items-center">
      <select class="form-select w-auto" v-model="filterActive" @change="loadRules">
        <option :value="true">Active</option>
        <option :value="false">Inactive</option>
        <option :value="null">All statuses</option>
      </select>
      <select class="form-select w-auto" v-model="filterRole" @change="loadRules">
        <option value="">All roles</option>
        <option value="primary">Primary Dentist</option>
        <option value="assisting">Assisting Dentist</option>
        <option value="assistant">Assistant</option>
        <option value="assistant_2">2nd Assistant</option>
        <option value="receptionist">Receptionist</option>
      </select>
      <div class="ms-auto d-flex align-items-center gap-2 text-secondary">
        <button class="btn btn-ghost-secondary btn-sm" @click="expandAll">
          <i class="icon ti ti-arrows-maximize me-1"></i>Expand All
        </button>
        <button class="btn btn-ghost-secondary btn-sm" @click="collapseAll">
          <i class="icon ti ti-arrows-minimize me-1"></i>Collapse All
        </button>
        <span class="mx-1">|</span>
        Search:
        <div class="input-group input-group-flat w-auto">
          <span class="input-group-text"><i class="icon ti ti-search"></i></span>
          <input type="text" class="form-control" v-model="searchQuery"
                 placeholder="Filter by procedure…" style="width: 200px" />
        </div>
      </div>
    </div>
  </div>

  <!-- Coverage Report -->
  <CommissionCoveragePanel :rules="store.rules" />

  <!-- Loading -->
  <div v-if="store.rulesLoading" class="card-body text-center text-secondary py-5">
    <div class="spinner-border spinner-border-sm me-2" role="status"></div>
    Loading commission rules…
  </div>

  <!-- Error -->
  <div v-else-if="store.error" class="card-body">
    <div class="alert alert-danger" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ store.error }}</div>
    </div>
  </div>

  <!-- Empty -->
  <div v-else-if="filteredRules.length === 0" class="card-body text-center text-secondary py-5">
    <i class="icon ti ti-percentage" style="font-size:3rem;opacity:.3;"></i>
    <div class="mt-2">No commission rules found. Add your first rule to get started.</div>
  </div>

  <!-- Grouped table -->
  <template v-else>
    <div class="table-responsive">
      <table class="table table-vcenter table-hover table-nowrap card-table">
        <thead>
          <tr>
            <th>Procedure / Match</th>
            <th>Role</th>
            <th>Rate</th>
            <th>Per Unit</th>
            <th>Threshold</th>
            <th>Status</th>
            <th></th>
          </tr>
        </thead>
        <template v-for="group in groupedRules" :key="group.category">
          <!-- Category header row -->
          <tbody>
            <tr class="bg-light cursor-pointer" @click="toggleGroup(group.category)"
                role="button" tabindex="0"
                @keydown.enter.prevent="toggleGroup(group.category)"
                @keydown.space.prevent="toggleGroup(group.category)">
              <td colspan="7" class="py-2">
                <div class="d-flex align-items-center gap-2">
                  <i class="icon ti" :class="expandedGroups.has(group.category) ? 'ti-chevron-down' : 'ti-chevron-right'"></i>
                  <span class="fw-bold">{{ group.category }}</span>
                  <span class="badge bg-secondary-lt ms-1">{{ group.procedures.reduce((n, p) => n + p.rules.length, 0) }} rules</span>
                </div>
              </td>
            </tr>
          </tbody>
          <!-- Procedure sub-groups within category -->
          <tbody v-if="expandedGroups.has(group.category)">
            <template v-for="proc in group.procedures" :key="proc.label">
              <!-- Procedure sub-header (only if multiple procedures in category) -->
              <tr v-if="group.procedures.length > 1" class="border-0">
                <td colspan="7" class="py-1 ps-4 border-0">
                  <small class="text-secondary fw-medium">{{ proc.label }}</small>
                </td>
              </tr>
              <!-- Rule rows -->
              <tr v-for="rule in proc.rules" :key="rule.id"
                  class="cursor-pointer" tabindex="0" role="button"
                  :aria-label="`Edit rule ${ruleLabel(rule)}`"
                  @click="openEdit(rule)"
                  @keydown.enter.prevent="openEdit(rule)"
                  @keydown.space.prevent="openEdit(rule)">
                <td :class="group.procedures.length > 1 ? 'ps-5' : 'ps-4'">
                  <div class="fw-medium">{{ ruleLabel(rule) }}</div>
                  <div v-if="rule.notes" class="text-secondary small text-truncate" style="max-width: 250px">
                    {{ rule.notes }}
                  </div>
                </td>
                <td><span class="badge bg-blue-lt">{{ roleLabel(rule.clinicalRole) }}</span></td>
                <td>{{ rateDisplay(rule) }}</td>
                <td>{{ unitLabel(rule.perUnitType) }}</td>
                <td>{{ rule.thresholdCents ? fmt(rule.thresholdCents) : '—' }}</td>
                <td>
                  <span :class="rule.isActive ? 'badge bg-green-lt' : 'badge bg-secondary-lt'">
                    {{ rule.isActive ? 'Active' : 'Inactive' }}
                  </span>
                </td>
                <td @click.stop>
                  <TableDropdown>
                    <a href="#" class="dropdown-item" @click.prevent="openEdit(rule)">
                      <i class="ti ti-edit dropdown-item-icon"></i>Edit
                    </a>
                    <a v-if="rule.isActive" href="#" class="dropdown-item text-danger"
                       @click.prevent="confirmDeactivate(rule)">
                      <i class="ti ti-power dropdown-item-icon"></i>Deactivate
                    </a>
                  </TableDropdown>
                </td>
              </tr>
            </template>
          </tbody>
        </template>
      </table>
    </div>

    <!-- Rule count footer -->
    <div class="card-footer text-secondary small">
      Showing {{ filteredRules.length }} rules in {{ groupedRules.length }} categories
    </div>
  </template>

  <!-- Create/Edit Modal -->
  <CommissionRuleModal
    v-model="showRuleModal"
    :rule="editingRule"
    @saved="onRuleSaved"
  />

  <!-- Deactivate confirmation -->
  <AppModal v-model="showDeactivateConfirm" id="deactivate-rule-confirm" title="Deactivate Commission Rule">
    <p>Are you sure you want to deactivate this rule?</p>
    <div v-if="deactivatingRule" class="alert alert-info" role="alert">
      <div class="alert-icon"><i class="icon ti ti-info-circle"></i></div>
      <div>
        <strong>{{ ruleLabel(deactivatingRule) }}</strong> — {{ roleLabel(deactivatingRule.clinicalRole) }}
        <br />
        Deactivated rules will no longer be used for new commission calculations, but existing ledger entries are unaffected.
      </div>
    </div>
    <template #footer-actions>
      <button class="btn btn-danger" :disabled="deactivating" @click="doDeactivate">
        <span v-if="deactivating" class="spinner-border spinner-border-sm me-2" role="status"></span>
        Deactivate
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, computed, onMounted, watch } from 'vue'
import { useCommissionsStore } from '@/stores/commissions'
import AppModal from '@/components/ui/AppModal.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import CommissionRuleModal from './CommissionRuleModal.vue'
import CommissionCoveragePanel from './CommissionCoveragePanel.vue'

const store = useCommissionsStore()

// ── Filters ───────────────────────────────────────────────────────────────────
const filterActive = ref(true)
const filterRole = ref('')
const searchQuery = ref('')

const filteredRules = computed(() => {
  if (!searchQuery.value.trim()) return store.rules
  const q = searchQuery.value.toLowerCase()
  return store.rules.filter(r =>
    (r.procedureMatch || '').toLowerCase().includes(q) ||
    (r.category || '').toLowerCase().includes(q) ||
    (r.notes || '').toLowerCase().includes(q)
  )
})

function loadRules() {
  store.fetchRules(filterActive.value, filterRole.value || null)
}

// ── Grouping logic ────────────────────────────────────────────────────────────

/**
 * Derive a display category from a rule.
 * Uses the explicit category field first (populated from treatment catalogue),
 * then falls back to inferring from procedure_match for legacy rules.
 */
function deriveCategory(rule) {
  if (rule.category) return rule.category

  const pm = (rule.procedureMatch || '').toLowerCase()

  if (pm.includes('braces') || pm.includes('self-ligating') || pm.includes('damon')
      || pm.includes('rebracket') || pm.includes('removal')) return 'Orthodontics'
  if (pm.includes('denture')) return 'Crowns & Dentures'
  if (pm.includes('pfm') || pm.includes('ceramage') || pm.includes('ti-lite')
      || pm.includes('e-max') || pm.includes('zirconia') || pm.includes('crown')
      || pm.includes('bridge')) return 'Crowns & Dentures'
  if (pm.includes('root canal') || pm.includes('post and core')) return 'Endodontics'
  if (pm.includes('extraction') || pm.includes('odontectomy') || pm.includes('frenectomy')
      || pm.includes('lip reposition') || pm.includes('gingivectomy')) return 'Oral Surgery'
  if (pm.includes('retainer') || pm.includes('hawley') || pm.includes('invisible')
      || pm.includes('lingual') || pm.includes('splint') || pm.includes('tmj')
      || pm.includes('appliance')) return 'Retainers & Appliances'
  if (pm.includes('restoration') || pm.includes('onlay') || pm.includes('inlay')
      || pm.includes('veneer')) return 'Restorations'
  if (pm.includes('whitening') || pm.includes('fluoride')) return 'Cosmetic & Preventive'
  if (pm.includes('referral') || pm.includes('implant')) return 'Referrals'
  if (pm.includes('x-ray')) return 'Diagnostics'
  if (pm.includes('oral prophylaxis') || pm.includes('consultation')
      || pm.includes('dental cert')) return 'General Services'

  return 'Other'
}

/** Category display order */
const CATEGORY_ORDER = [
  'General Services',
  'Restorations',
  'Orthodontics',
  'Retainers & Appliances',
  'Endodontics',
  'Oral Surgery',
  'Crowns & Dentures',
  'Cosmetic & Preventive',
  'Diagnostics',
  'Referrals',
  'Other',
]

/**
 * Derive a procedure grouping key from a rule.
 * Uses treatmentName first, then strips wildcards from procedure_match.
 */
function deriveProcedureKey(rule) {
  if (rule.treatmentName) return rule.treatmentName
  const pm = rule.procedureMatch || rule.category || 'Other'
  // Normalize: strip leading/trailing %, collapse whitespace
  return pm.replace(/%/g, '').replace(/\s+/g, ' ').trim()
}

/** Role sort order so dentist/assistant/receptionist appear in logical order */
const ROLE_ORDER = { primary: 0, assisting: 1, assistant: 2, assistant_2: 3, receptionist: 4 }

const groupedRules = computed(() => {
  const rules = filteredRules.value
  if (!rules.length) return []

  // Group by category
  const categoryMap = new Map()
  for (const rule of rules) {
    const cat = deriveCategory(rule)
    if (!categoryMap.has(cat)) categoryMap.set(cat, [])
    categoryMap.get(cat).push(rule)
  }

  // Build sorted category groups
  const result = []
  for (const cat of CATEGORY_ORDER) {
    if (!categoryMap.has(cat)) continue
    const catRules = categoryMap.get(cat)

    // Sub-group by procedure key
    const procMap = new Map()
    for (const rule of catRules) {
      const key = deriveProcedureKey(rule)
      if (!procMap.has(key)) procMap.set(key, [])
      procMap.get(key).push(rule)
    }

    // Sort procedures alphabetically, then rules within by role order
    const procedures = []
    const sortedKeys = [...procMap.keys()].sort((a, b) => a.localeCompare(b))
    for (const key of sortedKeys) {
      const procRules = procMap.get(key)
      procRules.sort((a, b) => (ROLE_ORDER[a.clinicalRole] ?? 9) - (ROLE_ORDER[b.clinicalRole] ?? 9))
      procedures.push({ label: key, rules: procRules })
    }

    result.push({ category: cat, procedures })
  }

  // Handle any categories not in CATEGORY_ORDER
  for (const [cat, catRules] of categoryMap) {
    if (CATEGORY_ORDER.includes(cat)) continue
    const procMap = new Map()
    for (const rule of catRules) {
      const key = deriveProcedureKey(rule)
      if (!procMap.has(key)) procMap.set(key, [])
      procMap.get(key).push(rule)
    }
    const procedures = []
    const sortedKeys = [...procMap.keys()].sort((a, b) => a.localeCompare(b))
    for (const key of sortedKeys) {
      const procRules = procMap.get(key)
      procRules.sort((a, b) => (ROLE_ORDER[a.clinicalRole] ?? 9) - (ROLE_ORDER[b.clinicalRole] ?? 9))
      procedures.push({ label: key, rules: procRules })
    }
    result.push({ category: cat, procedures })
  }

  return result
})

// ── Expand / Collapse ─────────────────────────────────────────────────────────
const expandedGroups = ref(new Set())

function toggleGroup(category) {
  if (expandedGroups.value.has(category)) {
    expandedGroups.value.delete(category)
  } else {
    expandedGroups.value.add(category)
  }
}

function expandAll() {
  for (const group of groupedRules.value) {
    expandedGroups.value.add(group.category)
  }
}

function collapseAll() {
  expandedGroups.value.clear()
}

// Auto-expand all groups when search is active
watch(searchQuery, (val) => {
  if (val.trim()) {
    expandAll()
  }
})

// ── Create / Edit ─────────────────────────────────────────────────────────────
const showRuleModal = ref(false)
const editingRule = ref(null)

function openCreate() {
  editingRule.value = null
  showRuleModal.value = true
}

function openEdit(rule) {
  editingRule.value = rule
  showRuleModal.value = true
}

function onRuleSaved() {
  loadRules()
}

// ── Deactivate ────────────────────────────────────────────────────────────────
const showDeactivateConfirm = ref(false)
const deactivatingRule = ref(null)
const deactivating = ref(false)

function confirmDeactivate(rule) {
  deactivatingRule.value = rule
  showDeactivateConfirm.value = true
}

async function doDeactivate() {
  if (!deactivatingRule.value) return
  deactivating.value = true
  try {
    await store.deactivateRule(deactivatingRule.value.id)
    showDeactivateConfirm.value = false
    deactivatingRule.value = null
  } catch {
    // Error shown via store.error
  } finally {
    deactivating.value = false
  }
}

// ── Display helpers ───────────────────────────────────────────────────────────
function ruleLabel(rule) {
  if (rule.treatmentName) return rule.treatmentName
  if (rule.procedureMatch) return rule.procedureMatch
  if (rule.category) return rule.category
  return 'All procedures'
}

function roleLabel(role) {
  const map = {
    primary: 'Primary Dentist',
    assisting: 'Assisting Dentist',
    assistant: 'Assistant',
    assistant_2: '2nd Assistant',
    receptionist: 'Receptionist',
  }
  return map[role] || role
}

function rateDisplay(rule) {
  if (rule.formula === 'denture') return 'Denture formula'
  if (rule.rateType === 'percent') return `${(rule.rateValue / 100).toFixed(0)}%`
  return fmt(rule.rateValue)
}

function unitLabel(type) {
  const map = {
    procedure: 'Procedure',
    surface: 'Surface',
    canal: 'Canal',
    tooth: 'Tooth',
    arch: 'Arch',
    unit: 'Unit',
  }
  return map[type] || type
}

function fmt(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

// ── Init ──────────────────────────────────────────────────────────────────────
onMounted(() => {
  loadRules()
  // Expand all groups by default on first load
  watch(() => groupedRules.value, (groups) => {
    if (groups.length && expandedGroups.value.size === 0) {
      expandAll()
    }
  }, { immediate: true })
})
</script>
