<template>
        <!-- Filter bar -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex align-items-center">
            <div class="text-secondary fw-medium">Transfer History</div>
            <div class="ms-auto">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input type="text" class="form-control" placeholder="Search item or location…"
                       v-model="search" aria-label="Search transfers" />
              </div>
            </div>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading transfer history…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Date</th>
                <th>Item</th>
                <th>From</th>
                <th>To</th>
                <th>Qty</th>
                <th>Transferred by</th>
                <th>Notes</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="t in paginated" :key="t.id">
                <td>
                  <div>{{ formatDate(t.createdAt) }}</div>
                  <div class="text-secondary small">{{ formatTime(t.createdAt) }}</div>
                </td>
                <td class="fw-medium">{{ t.itemName }}</td>
                <td>
                  <span class="badge bg-secondary-lt">
                    <i class="icon ti ti-building-warehouse me-1"></i>
                    {{ t.fromLocationName }}
                  </span>
                </td>
                <td>
                  <span class="badge bg-blue-lt">
                    <i class="icon ti ti-building me-1"></i>
                    {{ t.toLocationName }}
                  </span>
                </td>
                <td class="fw-bold">{{ t.quantity }}</td>
                <td>{{ t.transferredByName ?? '—' }}</td>
                <td class="text-secondary">{{ t.notes ?? '—' }}</td>
              </tr>
              <tr v-if="!loading && filtered.length === 0">
                <td colspan="7" class="text-center text-secondary py-4">
                  No transfers found.
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ paginated.length }}</strong> of <strong>{{ filtered.length }}</strong> transfers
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
        </div>

</template>

<script setup>
import { ref, computed, watch, onMounted } from 'vue'
import { gql } from '@/lib/gqlClient'
import { usePagination } from '@/composables/usePagination'
import AppPagination from '@/components/ui/AppPagination.vue'

const TRANSFERS_QUERY = `
  query StockTransfers($page: Int, $pageSize: Int) {
    stockTransfers(page: $page, pageSize: $pageSize) {
      total page pageSize
      items {
        id itemName fromLocationName toLocationName
        quantity notes transferredByName createdAt
      }
    }
  }
`

const transfers = ref([])
const loading   = ref(false)
const search    = ref('')

const filtered = computed(() => {
  if (!search.value) return transfers.value
  const q = search.value.toLowerCase()
  return transfers.value.filter(t =>
    t.itemName.toLowerCase().includes(q) ||
    t.fromLocationName.toLowerCase().includes(q) ||
    t.toLocationName.toLowerCase().includes(q)
  )
})

const { currentPage, totalPages, paginated, pageNumbers, prev, next, goTo, reset } =
  usePagination(filtered, 20)
watch(filtered, reset)

onMounted(async () => {
  loading.value = true
  try {
    const data = await gql(TRANSFERS_QUERY, { pageSize: 200 })
    transfers.value = data.stockTransfers.items
  } catch {
    // Non-fatal
  } finally {
    loading.value = false
  }
})

function formatDate(iso) {
  return new Date(iso).toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}

function formatTime(iso) {
  return new Date(iso).toLocaleTimeString('en-PH', {
    hour: '2-digit', minute: '2-digit',
  })
}
</script>
