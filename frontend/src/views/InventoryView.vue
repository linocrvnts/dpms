<template>
  <PageHeader title="Inventory" pretitle="Inventory">
    <template #actions>
      <button v-if="activeTab === 'stock'" class="btn btn-primary" @click="openCreate">
        <i class="icon ti ti-plus me-1"></i> Add Item
      </button>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Tab header -->
      <div class="card" :class="{ 'mb-0': activeTab === 'transfer' }">
        <!-- Tabs -->
        <div class="card-header">
          <ul class="nav nav-tabs card-header-tabs" role="tablist">
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link" :class="{ active: activeTab === 'stock' }"
                 @click.prevent="setTab('stock')" role="tab">
                <i class="icon ti ti-package me-2"></i>Stock
              </a>
            </li>
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link" :class="{ active: activeTab === 'transfer' }"
                 @click.prevent="setTab('transfer')" role="tab">
                <i class="icon ti ti-transfer me-2"></i>Batch Transfer
              </a>
            </li>
            <li class="nav-item" role="presentation">
              <a href="#" class="nav-link" :class="{ active: activeTab === 'history' }"
                 @click.prevent="setTab('history')" role="tab">
                <i class="icon ti ti-history me-2"></i>Transfer History
              </a>
            </li>
          </ul>
        </div>

        <!-- Stock tab (default) -->
        <template v-if="activeTab === 'stock'">

        <!-- Filter bar -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex flex-column flex-sm-row gap-2 align-items-stretch align-items-sm-center">
            <div class="ms-sm-auto order-0 order-sm-1">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input type="text" class="form-control" placeholder="Item name…"
                       v-model="filters.search" aria-label="Search inventory" />
              </div>
            </div>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.location" aria-label="Filter by location">
              <option value="">All Locations</option>
              <option value="warehouse">Warehouse</option>
              <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
            </select>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.category" aria-label="Filter by category">
              <option value="">All Categories</option>
              <option v-for="c in categories" :key="c">{{ c }}</option>
            </select>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.lowStock" aria-label="Filter by status">
              <option value="">All Statuses</option>
              <option value="true">Low Stock</option>
            </select>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading inventory…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Item</th>
                <th>Category</th>
                <th>Stock</th>
                <th>Min. stock</th>
                <th>Unit cost</th>
                <th>Status</th>
                <th class="w-1"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="item in paginated" :key="item.id"
                  class="cursor-pointer"
                  tabindex="0"
                  role="button"
                  :aria-label="`Edit ${item.name}`"
                  @click="openEdit(item)"
                  @keydown.enter.prevent="openEdit(item)"
                  @keydown.space.prevent="openEdit(item)"
              >
                <td>
                  <div class="fw-medium">{{ item.name }}</div>
                  <div class="text-secondary small">{{ item.unit }}</div>
                  <div v-if="item.branchName" class="text-secondary small">
                    <i class="icon ti ti-building me-1"></i>{{ item.branchName }}
                  </div>
                  <div v-else class="text-secondary small">
                    <i class="icon ti ti-building-warehouse me-1"></i>Warehouse
                  </div>
                </td>
                <td>{{ item.category }}</td>
                <td>{{ item.stockQuantity }}</td>
                <td>{{ item.minStockQuantity }}</td>
                <td>{{ formatPrice(item.unitCostCents) }}</td>
                <td><StatusBadge :status="statusLabel(item.stockStatus)" /></td>
                <td @click.stop>
                  <TableDropdown>
                    <a href="#" class="dropdown-item" @click.prevent="openEdit(item)">
                      <i class="ti ti-edit dropdown-item-icon"></i>Edit
                    </a>
                    <a href="#" class="dropdown-item" @click.prevent="openAdjust(item, 1)">
                      <i class="ti ti-plus dropdown-item-icon"></i>Add Stock
                    </a>
                    <a href="#" class="dropdown-item" @click.prevent="openAdjust(item, -1)">
                      <i class="ti ti-minus dropdown-item-icon"></i>Deduct Stock
                    </a>
                    <a href="#" class="dropdown-item" @click.prevent="openTransfer(item)">
                      <i class="ti ti-transfer dropdown-item-icon"></i>Transfer
                    </a>
                    <template v-if="item.stockStatus !== 'IN_STOCK'">
                      <div class="dropdown-divider"></div>
                      <a href="#" class="dropdown-item text-warning" @click.prevent="openAdjust(item, 1)">
                        <i class="ti ti-refresh dropdown-item-icon"></i>Reorder
                      </a>
                    </template>
                  </TableDropdown>
                </td>
              </tr>
              <tr v-if="!loading && paginated.length === 0">
                <td colspan="7" class="text-center text-secondary py-4">No items found.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ paginated.length }}</strong> of <strong>{{ total }}</strong> items
              </p>
            </div>
            <div class="col-auto">
              <AppPagination
                :current-page="currentPage"
                :total-pages="totalPages"
                :page-numbers="pageNumbers"
                @prev="prev"
                @next="next"
                @go-to="goTo"
              />
            </div>
          </div>
        </div><!-- /card-footer -->

        </template><!-- /stock tab -->

        <!-- Transfer History tab -->
        <template v-if="activeTab === 'history'">
          <StockTransferPanel />
        </template>

      </div><!-- /card -->

      <!-- Batch Transfer tab (rendered outside the card to avoid nested cards) -->
      <div v-if="activeTab === 'transfer'" class="mt-4">
        <BatchTransferPanel />
      </div>
    </div>
  </div>

  <!-- ── Add / Edit Item modal ─────────────────────────────────────────── -->
  <AppModal id="modal-inventory-item"
            :title="isEditing ? 'Edit Item' : 'Add Item'"
            v-model="showItemModal">
    <div v-if="itemError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ itemError }}</div>
      <a class="btn-close" @click="itemError = ''" aria-label="close"></a>
    </div>

    <form id="item-form" @submit.prevent="saveItem">
      <div class="row g-3">
        <div class="col-md-8">
          <label class="form-label required" for="inv-name">Item name</label>
          <input type="text" class="form-control" id="inv-name"
                 v-model="itemForm.name" placeholder="e.g. Dental Gloves" />
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="inv-category">Category</label>
          <input type="text" class="form-control" id="inv-category"
                 v-model="itemForm.category" placeholder="e.g. PPE"
                 list="inv-category-list" />
          <datalist id="inv-category-list">
            <option v-for="c in categories" :key="c" :value="c" />
          </datalist>
        </div>
        <div class="col-12">
          <label class="form-label required" for="inv-location">Location</label>
          <select class="form-select" id="inv-location" v-model="itemForm.branchId">
            <option :value="null">Warehouse (central stock)</option>
            <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
          </select>
          <small class="form-hint">Warehouse = shared stock not tied to a specific branch.</small>
        </div>
        <div class="col-md-6">
          <label class="form-label required" for="inv-unit">Unit</label>
          <input type="text" class="form-control" id="inv-unit"
                 v-model="itemForm.unit" placeholder="e.g. Box of 100" />
        </div>
        <div class="col-md-3">
          <label class="form-label required" for="inv-min-stock">Minimum stock</label>
          <input type="number" class="form-control" id="inv-min-stock"
                 v-model.number="itemForm.minStockQuantity" min="0" placeholder="0" />
        </div>
        <div class="col-md-3">
          <label class="form-label required" for="inv-cost">Unit cost (₱)</label>
          <div class="input-group">
            <span class="input-group-text">₱</span>
            <input type="number" class="form-control" id="inv-cost"
                   v-model.number="itemForm.costDisplay" min="0" step="0.01" placeholder="0.00" />
          </div>
        </div>
        <div v-if="!isEditing" class="col-md-6">
          <label class="form-label required" for="inv-stock">Initial stock</label>
          <input type="number" class="form-control" id="inv-stock"
                 v-model.number="itemForm.stockQuantity" min="0" placeholder="0" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="inv-supplier">Supplier</label>
          <input type="text" class="form-control" id="inv-supplier"
                 v-model="itemForm.supplier" placeholder="Supplier name" />
        </div>
        <div class="col-12">
          <label class="form-label" for="inv-notes">Notes</label>
          <textarea class="form-control" id="inv-notes" rows="2"
                    v-model="itemForm.notes" placeholder="Storage instructions, etc."></textarea>
        </div>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="item-form" class="btn btn-primary" :disabled="itemSaving">
        <span v-if="itemSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        {{ isEditing ? 'Save Changes' : 'Add Item' }}
      </button>
    </template>
  </AppModal>

  <!-- ── Adjust Stock modal ────────────────────────────────────────────── -->
  <AppModal id="modal-adjust-stock" title="Adjust Stock" v-model="showAdjustModal" size="sm">
    <div v-if="adjustError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ adjustError }}</div>
      <a class="btn-close" @click="adjustError = ''" aria-label="close"></a>
    </div>

    <form id="adjust-form" @submit.prevent="saveAdjust">
      <div class="row g-3">
        <div class="col-12">
          <div class="fw-medium mb-1">{{ adjustingItem?.name }}</div>
          <div class="text-secondary small">
            Current stock: <strong>{{ adjustingItem?.stockQuantity }}</strong> {{ adjustingItem?.unit }}
          </div>
        </div>
        <div class="col-12">
          <label class="form-label required" for="adj-delta">
            {{ adjustDelta > 0 ? 'Quantity to Add' : 'Quantity to Deduct' }}
          </label>
          <input type="number" class="form-control" id="adj-delta"
                 v-model.number="adjustForm.quantity" min="1" placeholder="0" />
        </div>
        <div class="col-12">
          <label class="form-label" for="adj-reason">Reason</label>
          <input type="text" class="form-control" id="adj-reason"
                 v-model="adjustForm.reason"
                 :placeholder="adjustDelta > 0 ? 'e.g. Monthly reorder received' : 'e.g. Used in procedures'" />
        </div>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="adjust-form" class="btn btn-primary" :disabled="adjustSaving">
        <span v-if="adjustSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        {{ adjustDelta > 0 ? 'Add Stock' : 'Deduct Stock' }}
      </button>
    </template>
  </AppModal>

  <!-- ── Transfer Stock modal ─────────────────────────────────────────── -->
  <AppModal id="modal-transfer-stock" title="Transfer Stock" v-model="showTransferModal" size="sm">
    <div v-if="transferError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ transferError }}</div>
      <a class="btn-close" @click="transferError = ''" aria-label="close"></a>
    </div>

    <form id="transfer-form" @submit.prevent="saveTransfer">
      <div class="row g-3">
        <div class="col-12">
          <div class="fw-medium mb-1">{{ transferringItem?.name }}</div>
          <div class="text-secondary small">
            From: <strong>{{ transferringItem?.branchName ?? 'Warehouse' }}</strong>
            — {{ transferringItem?.stockQuantity }} {{ transferringItem?.unit }} available
          </div>
        </div>
        <div class="col-12">
          <label class="form-label required" for="tr-destination">Transfer To</label>
          <select class="form-select" id="tr-destination" v-model="transferForm.toBranchId">
            <option value="">Select destination…</option>
            <option value="warehouse">Warehouse</option>
            <option v-for="b in branches" :key="b.id" :value="b.id"
                    :disabled="b.id === transferringItem?.branchId">
              {{ b.name }}
            </option>
          </select>
          <small class="form-hint">Item will be created at the destination if it doesn't exist yet.</small>
        </div>
        <div class="col-12">
          <label class="form-label required" for="tr-quantity">Quantity</label>
          <input type="number" class="form-control" id="tr-quantity"
                 v-model.number="transferForm.quantity" min="1"
                 :max="transferringItem?.stockQuantity" placeholder="0" />
        </div>
        <div class="col-12">
          <label class="form-label" for="tr-notes">Notes</label>
          <input type="text" class="form-control" id="tr-notes"
                 v-model="transferForm.notes" placeholder="e.g. Weekly branch restock" />
        </div>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="transfer-form" class="btn btn-primary" :disabled="transferSaving">
        <span v-if="transferSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-transfer me-1"></i>
        Transfer
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, computed, watch, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { gql } from '@/lib/gqlClient'
import { useBranchesStore } from '@/stores/branches'
import { usePagination } from '@/composables/usePagination'
import PageHeader from '@/components/ui/PageHeader.vue'
import StatusBadge from '@/components/ui/StatusBadge.vue'
import AppModal from '@/components/ui/AppModal.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import BatchTransferPanel from '@/views/BatchTransferView.vue'
import StockTransferPanel from '@/views/StockTransferView.vue'

const route  = useRoute()
const router = useRouter()

// ── Tabs ──────────────────────────────────────────────────────
const VALID_TABS = ['stock', 'transfer', 'history']
const activeTab = computed(() => {
  const t = route.query.tab
  return VALID_TABS.includes(t) ? t : 'stock'
})

function setTab(tab) {
  router.replace({ query: { ...route.query, tab: tab === 'stock' ? undefined : tab } })
}

const branchStore = useBranchesStore()
const branches    = computed(() => branchStore.branches)

// ── GraphQL ───────────────────────────────────────────────────
const INVENTORY_QUERY = `
  query Inventory($filter: InventoryFilter) {
    inventory(filter: $filter) {
      total page pageSize
      items {
        id branchId branchName name category unit
        stockQuantity minStockQuantity unitCostCents
        supplier notes stockStatus createdAt
      }
    }
  }
`

const CREATE_MUTATION = `
  mutation CreateInventoryItem($input: CreateInventoryItemInput!) {
    createInventoryItem(input: $input) {
      id branchId branchName name category unit
      stockQuantity minStockQuantity unitCostCents
      supplier notes stockStatus createdAt
    }
  }
`

const UPDATE_MUTATION = `
  mutation UpdateInventoryItem($id: UUID!, $input: UpdateInventoryItemInput!) {
    updateInventoryItem(id: $id, input: $input) {
      id branchId branchName name category unit
      stockQuantity minStockQuantity unitCostCents
      supplier notes stockStatus createdAt
    }
  }
`

const ADJUST_MUTATION = `
  mutation AdjustStock($id: UUID!, $input: AdjustStockInput!) {
    adjustStock(id: $id, input: $input) {
      id stockQuantity stockStatus
    }
  }
`

const TRANSFER_MUTATION = `
  mutation TransferStock($input: TransferStockInput!) {
    transferStock(input: $input) {
      id itemName fromLocationName toLocationName quantity createdAt
    }
  }
`
// ── State ─────────────────────────────────────────────────────
const items   = ref([])
const total   = ref(0)
const loading = ref(false)

const filters = reactive({ location: '', category: '', lowStock: '', search: '' })

// Unique categories from loaded items
const categories = computed(() => [...new Set(items.value.map(i => i.category))].sort())

// Client-side filter on top of server-side (for instant feedback)
const filtered = computed(() =>
  items.value.filter(item => {
    if (filters.location === 'warehouse' && item.branchId !== null) return false
    if (filters.location && filters.location !== 'warehouse' && item.branchId !== filters.location) return false
    if (filters.category && item.category !== filters.category) return false
    if (filters.lowStock  && item.stockStatus === 'IN_STOCK')   return false
    if (filters.search    && !item.name.toLowerCase().includes(filters.search.toLowerCase())) return false
    return true
  })
)

const { currentPage, totalPages, paginated, pageNumbers, prev, next, goTo, reset } =
  usePagination(filtered, 10)
watch(filtered, reset)

// ── Load ──────────────────────────────────────────────────────
async function fetchInventory() {
  loading.value = true
  try {
    const data = await gql(INVENTORY_QUERY, {
      filter: { pageSize: 200 }, // load all, filter client-side
    })
    items.value = data.inventory.items
    total.value = data.inventory.total
  } catch {
    // Non-fatal
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await Promise.all([fetchInventory(), branchStore.fetchBranches(false)])
})

// ── Add / Edit ────────────────────────────────────────────────
const showItemModal = ref(false)
const isEditing     = ref(false)
const editingId     = ref(null)
const itemSaving    = ref(false)
const itemError     = ref('')

const itemForm = reactive({
  name: '', category: '', unit: '',
  branchId: null,
  stockQuantity: 0, minStockQuantity: 0,
  costDisplay: 0, supplier: '', notes: '',
})

function openCreate() {
  Object.assign(itemForm, {
    name: '', category: '', unit: '',
    branchId: null,
    stockQuantity: 0, minStockQuantity: 0,
    costDisplay: 0, supplier: '', notes: '',
  })
  isEditing.value    = false
  editingId.value    = null
  itemError.value    = ''
  showItemModal.value = true
}

function openEdit(item) {
  Object.assign(itemForm, {
    name:             item.name,
    category:         item.category,
    unit:             item.unit,
    branchId:         item.branchId ?? null,
    minStockQuantity: item.minStockQuantity,
    costDisplay:      item.unitCostCents / 100,
    supplier:         item.supplier ?? '',
    notes:            item.notes    ?? '',
  })
  isEditing.value    = true
  editingId.value    = item.id
  itemError.value    = ''
  showItemModal.value = true
}

async function saveItem() {
  itemError.value = ''
  if (!itemForm.name.trim())     { itemError.value = 'Name is required.';     return }
  if (!itemForm.category.trim()) { itemError.value = 'Category is required.'; return }
  if (!itemForm.unit.trim())     { itemError.value = 'Unit is required.';     return }

  const unitCostCents = Math.round(itemForm.costDisplay * 100)

  itemSaving.value = true
  try {
    if (!isEditing.value) {
      const data = await gql(CREATE_MUTATION, {
        input: {
          branchId:         itemForm.branchId || null,
          name:             itemForm.name.trim(),
          category:         itemForm.category.trim(),
          unit:             itemForm.unit.trim(),
          stockQuantity:    itemForm.stockQuantity,
          minStockQuantity: itemForm.minStockQuantity,
          unitCostCents,
          supplier: itemForm.supplier.trim() || null,
          notes:    itemForm.notes.trim()    || null,
        },
      })
      items.value.push(data.createInventoryItem)
      total.value++
    } else {
      const data = await gql(UPDATE_MUTATION, {
        id: editingId.value,
        input: {
          branchId:         itemForm.branchId || null,
          name:             itemForm.name.trim(),
          category:         itemForm.category.trim(),
          unit:             itemForm.unit.trim(),
          minStockQuantity: itemForm.minStockQuantity,
          unitCostCents,
          supplier: itemForm.supplier.trim() || null,
          notes:    itemForm.notes.trim()    || null,
        },
      })
      const idx = items.value.findIndex(i => i.id === editingId.value)
      if (idx !== -1) items.value[idx] = data.updateInventoryItem
    }
    showItemModal.value = false
  } catch (err) {
    itemError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    itemSaving.value = false
  }
}

// ── Adjust Stock ──────────────────────────────────────────────
const showAdjustModal = ref(false)
const adjustingItem   = ref(null)
const adjustDelta     = ref(1)   // +1 = add, -1 = deduct direction
const adjustSaving    = ref(false)
const adjustError     = ref('')

const adjustForm = reactive({ quantity: 1, reason: '' })

function openAdjust(item, direction) {
  adjustingItem.value   = item
  adjustDelta.value     = direction
  adjustForm.quantity   = 1
  adjustForm.reason     = ''
  adjustError.value     = ''
  showAdjustModal.value = true
}

async function saveAdjust() {
  adjustError.value = ''
  if (!adjustForm.quantity || adjustForm.quantity < 1) {
    adjustError.value = 'Quantity must be at least 1.'
    return
  }

  const delta = adjustDelta.value * adjustForm.quantity

  adjustSaving.value = true
  try {
    const data = await gql(ADJUST_MUTATION, {
      id: adjustingItem.value.id,
      input: {
        delta,
        reason: adjustForm.reason.trim() || null,
      },
    })
    // Update the item in the list
    const idx = items.value.findIndex(i => i.id === adjustingItem.value.id)
    if (idx !== -1) {
      items.value[idx] = { ...items.value[idx], ...data.adjustStock }
    }
    showAdjustModal.value = false
  } catch (err) {
    adjustError.value = err.message ?? 'Failed to adjust stock. Please try again.'
  } finally {
    adjustSaving.value = false
  }
}

// ── Transfer Stock ────────────────────────────────────────────
const showTransferModal  = ref(false)
const transferringItem   = ref(null)
const transferSaving     = ref(false)
const transferError      = ref('')

const transferForm = reactive({ toBranchId: '', quantity: 1, notes: '' })

// No longer need transferDestinations — any branch is a valid destination
function openTransfer(item) {
  transferringItem.value   = item
  transferForm.toBranchId  = ''
  transferForm.quantity    = 1
  transferForm.notes       = ''
  transferError.value      = ''
  showTransferModal.value  = true
}

async function saveTransfer() {
  transferError.value = ''
  if (!transferForm.toBranchId) { transferError.value = 'Please select a destination.'; return }
  if (!transferForm.quantity || transferForm.quantity < 1) { transferError.value = 'Quantity must be at least 1.'; return }

  const toBranchId = transferForm.toBranchId === 'warehouse' ? null : transferForm.toBranchId

  transferSaving.value = true
  try {
    await gql(TRANSFER_MUTATION, {
      input: {
        fromItemId: transferringItem.value.id,
        toBranchId,
        quantity:   transferForm.quantity,
        notes:      transferForm.notes.trim() || null,
      },
    })
    await fetchInventory()
    showTransferModal.value = false
  } catch (err) {
    transferError.value = err.message ?? 'Transfer failed. Please try again.'
  } finally {
    transferSaving.value = false
  }
}

// ── Display helpers ───────────────────────────────────────────
function formatPrice(cents) {
  return '₱' + (cents / 100).toLocaleString('en-PH', { minimumFractionDigits: 2 })
}

function statusLabel(status) {
  return { IN_STOCK: 'In Stock', LOW_STOCK: 'Low Stock', OUT_OF_STOCK: 'Out of Stock' }[status] ?? status
}
</script>
