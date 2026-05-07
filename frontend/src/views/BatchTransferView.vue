<template>
  <div>

      <!-- Success alert -->
      <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-check"></i></div>
        <div>
          <h4 class="alert-heading">Transfer complete</h4>
          <div class="alert-description">{{ savedMessage }}</div>
        </div>
        <a class="btn-close" @click="saved = false" aria-label="close"></a>
      </div>

      <!-- Wizard steps indicator -->
      <div class="card mb-4">
        <div class="card-body py-3">
          <ul class="steps steps-counter my-3">
            <li v-if="step === 1" class="step-item active">Locations</li>
            <a v-else href="#" class="step-item" @click.prevent="step = 1">Locations</a>

            <li v-if="step <= 2" class="step-item" :class="step === 2 ? 'active' : ''">Select Items</li>
            <a v-else href="#" class="step-item" @click.prevent="step = 2">Select Items</a>

            <li class="step-item" :class="step === 3 ? 'active' : ''">Review &amp; Confirm</li>
          </ul>
        </div>
      </div>

      <!-- ── Step 1: Select Locations ─────────────────────────────────── -->
      <div v-if="step === 1" class="card">
        <div class="card-header"><h3 class="card-title">Select Locations</h3></div>
        <div class="card-body">
          <div class="row g-3 align-items-center">
            <div class="col-md-5">
              <label class="form-label required" for="bt-from">Transfer From</label>
              <select class="form-select" id="bt-from" v-model="fromLocation">
                <option value="">Select source…</option>
                <option value="warehouse">Warehouse</option>
                <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
              </select>
            </div>
            <div class="col-md-2 text-center d-none d-md-flex align-items-center justify-content-center mt-4">
              <i class="icon ti ti-arrow-right text-secondary fs-2"></i>
            </div>
            <div class="col-md-5">
              <label class="form-label required" for="bt-to">Transfer To</label>
              <select class="form-select" id="bt-to" v-model="toLocation">
                <option value="">Select destination…</option>
                <option value="warehouse">Warehouse</option>
                <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
              </select>
            </div>
          </div>
          <div v-if="fromLocation && toLocation && fromLocation === toLocation"
               class="alert alert-warning mt-3 mb-0" role="alert">
            <div class="alert-icon"><i class="icon ti ti-alert-triangle"></i></div>
            Source and destination must be different.
          </div>
        </div>
        <div class="card-footer">
          <div class="btn-list justify-content-end">
            <button class="btn btn-primary"
                    :disabled="!fromLocation || !toLocation || fromLocation === toLocation"
                    @click="goToStep2">
              Next: Select Items
              <i class="icon ti ti-arrow-right ms-1"></i>
            </button>
          </div>
        </div>
      </div>

      <!-- ── Step 2: Select Items ──────────────────────────────────────── -->
      <div v-else-if="step === 2" class="card">
        <div class="card-header">
          <h3 class="card-title">
            Items at {{ locationLabel(fromLocation) }}
          </h3>
          <div class="card-options">
            <span class="text-secondary small me-3">
              {{ selectedCount }} item{{ selectedCount !== 1 ? 's' : '' }} selected
              <template v-if="totalUnits > 0">· {{ totalUnits }} units</template>
            </span>
          </div>
        </div>

        <!-- Filter bar -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex gap-2 flex-wrap">
            <select class="form-select w-auto" v-model="filterCategory" aria-label="Filter by category">
              <option value="">All Categories</option>
              <option v-for="c in availableCategories" :key="c">{{ c }}</option>
            </select>
            <div class="ms-auto">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input type="text" class="form-control" placeholder="Search items…"
                       v-model="filterSearch" aria-label="Search items" />
              </div>
            </div>
          </div>
        </div>

        <div v-if="loadingItems" class="card-body text-center text-secondary py-4">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading items…
        </div>

        <div v-else-if="filteredSourceItems.length === 0"
             class="card-body text-center text-secondary py-5">
          <i class="icon ti ti-package fs-1 opacity-50 d-block mb-2"></i>
          <div>No items match your filters.</div>
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-nowrap card-table">
            <thead>
              <tr>
                <th>Item</th>
                <th>Category</th>
                <th>Available</th>
                <th>Transfer qty</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="item in filteredSourceItems" :key="item.id"
                  :class="[
                    quantities[item.id] > 0 ? 'table-active' : '',
                    item.stockQuantity === 0 ? 'opacity-50' : ''
                  ]">
                <td>
                  <div class="fw-medium">{{ item.name }}</div>
                  <div class="text-secondary small">{{ item.unit }}</div>
                </td>
                <td>{{ item.category }}</td>
                <td>
                  <a v-if="item.stockQuantity > 0" href="#"
                     class="text-reset text-decoration-none"
                     :class="item.stockStatus !== 'IN_STOCK' ? 'text-warning fw-medium' : ''"
                     title="Click to set maximum"
                     @click.prevent="quantities[item.id] = item.stockQuantity">
                    {{ item.stockQuantity }}
                  </a>
                  <span v-else class="text-secondary">0</span>
                </td>
                <td>
                  <div class="input-group" style="width:160px">
                    <input
                      type="number"
                      class="form-control"
                      :class="{ 'is-invalid': quantities[item.id] > item.stockQuantity }"
                      v-model.number="quantities[item.id]"
                      min="0"
                      :max="item.stockQuantity"
                      :disabled="item.stockQuantity === 0"
                      placeholder="0"
                    />
                    <span v-if="item.stockQuantity > 0" class="input-group-text">
                      <a href="#" class="link-secondary" tabindex="-1"
                         title="Set to maximum available"
                         @click.prevent="quantities[item.id] = item.stockQuantity">
                        Max
                      </a>
                    </span>
                  </div>
                  <div v-if="quantities[item.id] > item.stockQuantity"
                       class="invalid-feedback d-block">
                    Max {{ item.stockQuantity }}
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer">
          <div class="btn-list">
            <button class="btn btn-ghost-secondary" @click="step = 1">
              <i class="icon ti ti-arrow-left me-1"></i> Back
            </button>
            <button class="btn btn-primary ms-auto"
                    :disabled="selectedCount === 0 || hasErrors"
                    @click="step = 3">
              Review Transfer
              <i class="icon ti ti-arrow-right ms-1"></i>
            </button>
          </div>
        </div>
      </div>

      <!-- ── Step 3: Review & Confirm ──────────────────────────────────── -->
      <div v-else-if="step === 3">

        <!-- Error alert -->
        <div v-if="error" class="alert alert-danger alert-dismissible mb-4" role="alert">
          <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
          <div>{{ error }}</div>
          <a class="btn-close" @click="error = ''" aria-label="close"></a>
        </div>

        <div class="card">
          <div class="card-header">
            <h3 class="card-title">Review Transfer</h3>
          </div>

          <!-- Transfer summary header -->
          <div class="card-body border-bottom">
            <div class="row g-3 text-center">
              <div class="col-4">
                <div class="text-secondary small mb-1">From</div>
                <div class="fw-bold">{{ locationLabel(fromLocation) }}</div>
              </div>
              <div class="col-4 d-flex align-items-center justify-content-center">
                <i class="icon ti ti-arrow-right text-secondary fs-2"></i>
              </div>
              <div class="col-4">
                <div class="text-secondary small mb-1">To</div>
                <div class="fw-bold">{{ locationLabel(toLocation) }}</div>
              </div>
            </div>
          </div>

          <!-- Items breakdown -->
          <div class="table-responsive">
            <table class="table table-vcenter table-nowrap card-table">
              <thead>
                <tr>
                  <th>Item</th>
                  <th>Category</th>
                  <th>Unit</th>
                  <th class="text-end">Qty to transfer</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="item in selectedItems" :key="item.id">
                  <td class="fw-medium">{{ item.name }}</td>
                  <td>{{ item.category }}</td>
                  <td class="text-secondary">{{ item.unit }}</td>
                  <td class="text-end fw-bold">{{ quantities[item.id] }}</td>
                </tr>
              </tbody>
              <tfoot>
                <tr class="table-light">
                  <td colspan="3" class="fw-medium">Total</td>
                  <td class="text-end fw-bold">{{ totalUnits }} units across {{ selectedCount }} items</td>
                </tr>
              </tfoot>
            </table>
          </div>

          <!-- Notes + actions -->
          <div class="card-body border-top">
            <div class="row g-3 align-items-end">
              <div class="col-md-8">
                <label class="form-label" for="bt-notes">Notes <span class="text-secondary">(optional)</span></label>
                <input type="text" class="form-control" id="bt-notes"
                       v-model="notes"
                       placeholder="e.g. Monthly branch restock" />
              </div>
            </div>
          </div>

          <div class="card-footer">
            <div class="btn-list justify-content-end">
              <button class="btn btn-ghost-secondary" @click="step = 2" :disabled="saving">
                <i class="icon ti ti-arrow-left me-1"></i> Back
              </button>
              <button class="btn btn-primary" :disabled="saving" @click="executeTransfer">
                <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                <i v-else class="icon ti ti-check me-1"></i>
                Confirm Transfer
              </button>
            </div>
          </div>
        </div>
      </div>

  </div>
</template>

<script setup>
import { ref, reactive, computed, watch, onMounted } from 'vue'
import { gql } from '@/lib/gqlClient'
import { useBranchesStore } from '@/stores/branches'

const branchStore = useBranchesStore()
const branches    = computed(() => branchStore.branches)

onMounted(() => branchStore.fetchBranches(false))

// ── GraphQL ───────────────────────────────────────────────────
const INVENTORY_QUERY = `
  query Inventory($filter: InventoryFilter) {
    inventory(filter: $filter) {
      items {
        id name category unit stockQuantity minStockQuantity stockStatus branchId
      }
    }
  }
`

const BATCH_TRANSFER_MUTATION = `
  mutation BatchTransferStock($input: BatchTransferStockInput!) {
    batchTransferStock(input: $input) {
      id itemName fromLocationName toLocationName quantity
    }
  }
`// ── Wizard state ──────────────────────────────────────────────
const step = ref(1)

// Step 1
const fromLocation = ref('')
const toLocation   = ref('')

// Step 2
const sourceItems   = ref([])
const loadingItems  = ref(false)
const quantities    = reactive({})
const filterSearch   = ref('')
const filterCategory = ref('')

// Step 3
const notes  = ref('')
const saving = ref(false)
const error  = ref('')
const saved  = ref(false)
const savedMessage = ref('')

// ── Computed ──────────────────────────────────────────────────
const availableCategories = computed(() =>
  [...new Set(sourceItems.value.map(i => i.category))].sort()
)

const filteredSourceItems = computed(() =>
  sourceItems.value.filter(item => {
    if (filterCategory.value && item.category !== filterCategory.value) return false
    if (filterSearch.value && !item.name.toLowerCase().includes(filterSearch.value.toLowerCase())) return false
    return true
  })
)

const selectedItems = computed(() =>
  sourceItems.value.filter(i => (quantities[i.id] ?? 0) > 0)
)

const selectedCount = computed(() => selectedItems.value.length)

const totalUnits = computed(() =>
  selectedItems.value.reduce((sum, i) => sum + (quantities[i.id] ?? 0), 0)
)

const hasErrors = computed(() =>
  sourceItems.value.some(item => (quantities[item.id] ?? 0) > item.stockQuantity)
)

// ── Location helpers ──────────────────────────────────────────
function locationLabel(val) {
  if (!val || val === 'warehouse') return 'Warehouse'
  return branches.value.find(b => b.id === val)?.name ?? val
}

// ── Step navigation ───────────────────────────────────────────
async function goToStep2() {
  // Reset step 2 state
  Object.keys(quantities).forEach(k => delete quantities[k])
  filterSearch.value   = ''
  filterCategory.value = ''
  error.value          = ''
  saved.value          = false

  loadingItems.value = true
  step.value = 2

  try {
    const filter = fromLocation.value === 'warehouse'
      ? { warehouseOnly: true, pageSize: 200 }
      : { branchId: fromLocation.value, pageSize: 200 }

    const data = await gql(INVENTORY_QUERY, { filter })
    sourceItems.value = data.inventory.items
    sourceItems.value.forEach(item => { quantities[item.id] = 0 })
  } catch {
    sourceItems.value = []
  } finally {
    loadingItems.value = false
  }
}

// Reset step 2 filters when going back from step 3
watch(() => step.value, (s) => {
  if (s === 2) error.value = ''
})

// ── Execute transfer ──────────────────────────────────────────
async function executeTransfer() {
  error.value = ''

  const toBranchId = toLocation.value === 'warehouse' ? null : toLocation.value

  const lines = selectedItems.value.map(item => ({
    fromItemId: item.id,
    toBranchId,
    quantity:   quantities[item.id],
  }))

  saving.value = true
  try {
    const data = await gql(BATCH_TRANSFER_MUTATION, {
      input: { lines, notes: notes.value.trim() || null },
    })

    const count = data.batchTransferStock.length
    savedMessage.value = `${count} item${count !== 1 ? 's' : ''} (${totalUnits.value} units) transferred from ${locationLabel(fromLocation.value)} to ${locationLabel(toLocation.value)}.`
    saved.value = true

    // Reset to step 1 for a new transfer
    step.value         = 1
    fromLocation.value = ''
    toLocation.value   = ''
    notes.value        = ''
    sourceItems.value  = []
    Object.keys(quantities).forEach(k => delete quantities[k])
  } catch (err) {
    error.value = err.message ?? 'Transfer failed. Please try again.'
  } finally {
    saving.value = false
  }
}
</script>

<style scoped>
/* Neutralise the border-left that _type.scss adds to .steps */
ul.steps {
  border-left: none;
  padding-left: 0;
  margin-bottom: 0;
}
</style>
