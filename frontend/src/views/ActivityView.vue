<template>
  <PageHeader title="Activity Log" pretitle="Insights" />

  <div class="page-body">
    <div class="container-xl">
      <div class="card">

        <!-- Filter bar -->
        <div class="card-body border-bottom py-3">
          <div class="d-flex flex-column flex-sm-row gap-2 align-items-stretch align-items-sm-center">
            <div class="ms-sm-auto order-0 order-sm-1">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input type="text" class="form-control" placeholder="User, resource, details…"
                       v-model="filters.search" aria-label="Search activity" />
              </div>
            </div>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.action" aria-label="Filter by action">
              <option value="">All Actions</option>
              <option value="CREATED">Created</option>
              <option value="UPDATED">Updated</option>
              <option value="DELETED">Deleted</option>
              <option value="ACCESSED">Accessed (PHI)</option>
              <option value="LOGIN">Login</option>
              <option value="LOGOUT">Logout</option>
              <option value="PASSWORD_CHANGED">Password Changed</option>
              <option value="INVITED">Invited</option>
              <option value="INVITE_ACCEPTED">Invite Accepted</option>
              <option value="INVITE_RESENT">Invite Resent</option>
              <option value="INVITE_REVOKED">Invite Revoked</option>
              <option value="CONSENT_GRANTED">Consent Granted</option>
              <option value="CONSENT_WITHDRAWN">Consent Withdrawn</option>
              <option value="DATA_EXPORTED">Data Exported</option>
              <option value="BREACH_REPORTED">Breach Reported</option>
              <option value="DSR_SUBMITTED">DSR Submitted</option>
              <option value="DSR_FULFILLED">DSR Fulfilled</option>
            </select>
            <select class="form-select w-auto order-1 order-sm-0" v-model="filters.resourceType" aria-label="Filter by resource">
              <option value="">All Resources</option>
              <option value="patient">Patient</option>
              <option value="appointment">Appointment</option>
              <option value="invoice">Invoice</option>
              <option value="inventory">Inventory</option>
              <option value="branch">Branch</option>
              <option value="clinic">Clinic</option>
              <option value="user">User</option>
              <option value="session">Session</option>
            </select>
          </div>
        </div>

        <!-- Loading -->
        <div v-if="loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading activity…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Date &amp; Time</th>
                <th>User</th>
                <th>Action</th>
                <th>Resource</th>
                <th>Details</th>
                <th>Source IP</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="entry in paginated" :key="entry.id">
                <td>
                  <div>{{ formatDate(entry.createdAt) }}</div>
                  <div class="text-secondary small">{{ formatTime(entry.createdAt) }}</div>
                </td>
                <td>
                  <div class="d-flex align-items-center">
                    <UserAvatar
                      :thumbnail-url="entry.userAvatarThumbnailUrl"
                      :original-url="entry.userAvatarUrl"
                      :name="entry.userName ?? 'System'"
                      size="xs"
                      extra-class="me-2"
                    />
                    {{ entry.userName ?? 'System' }}
                  </div>
                </td>
                <td>
                  <span :class="`badge bg-${actionColor(entry.action)}-lt`">
                    {{ actionLabel(entry.action) }}
                  </span>
                </td>
                <td>
                  <div class="fw-medium">{{ entry.resourceName ?? '—' }}</div>
                  <div class="text-secondary small">{{ resourceTypeLabel(entry.resourceType) }}</div>
                </td>
                <td class="text-secondary">{{ entry.details ?? '—' }}</td>
                <td>
                  <span class="text-secondary small" :title="entry.userAgent">{{ entry.ipAddress ?? '—' }}</span>
                </td>
              </tr>
              <tr v-if="!loading && paginated.length === 0">
                <td colspan="6" class="text-center text-secondary py-4">No activity found.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ paginated.length }}</strong> of <strong>{{ total }}</strong> entries
              </p>
            </div>
            <div class="col-auto">
              <AppPagination
                :current-page="currentPage"
                :total-pages="totalPages"
                :page-numbers="pageNumbers"
                @prev="fetchPage(currentPage - 1)"
                @next="fetchPage(currentPage + 1)"
                @go-to="fetchPage"
              />
            </div>
          </div>
        </div>

      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, watch, onMounted } from 'vue'
import { gql } from '@/lib/gqlClient'
import PageHeader from '@/components/ui/PageHeader.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import UserAvatar from '@/components/ui/UserAvatar.vue'

const AUDIT_QUERY = `
  query AuditLogs($action: AuditAction, $resourceType: String, $search: String, $page: Int, $pageSize: Int) {
    auditLogs(action: $action, resourceType: $resourceType, search: $search, page: $page, pageSize: $pageSize) {
      total page pageSize
      items {
        id userName action resourceType resourceId resourceName details
        userAvatarUrl userAvatarThumbnailUrl ipAddress userAgent createdAt
      }
    }
  }
`

const PAGE_SIZE = 20

const entries  = ref([])
const total    = ref(0)
const loading  = ref(false)
const filters  = reactive({ action: '', resourceType: '', search: '' })

// Server-side pagination — we fetch per page
const currentPage = ref(1)
const totalPages  = ref(1)
const pageNumbers = ref([])
const paginated   = entries // already the current page from server

function buildPageNumbers(current, total) {
  const pages = []
  for (let i = Math.max(1, current - 2); i <= Math.min(total, current + 2); i++) {
    pages.push(i)
  }
  return pages
}

async function fetchPage(page = 1) {
  loading.value = true
  currentPage.value = page
  try {
    const data = await gql(AUDIT_QUERY, {
      action:       filters.action       || null,
      resourceType: filters.resourceType || null,
      search:       filters.search       || null,
      page,
      pageSize: PAGE_SIZE,
    })
    entries.value    = data.auditLogs.items
    total.value      = data.auditLogs.total
    totalPages.value = Math.max(1, Math.ceil(data.auditLogs.total / PAGE_SIZE))
    pageNumbers.value = buildPageNumbers(page, totalPages.value)
  } catch {
    entries.value = []
  } finally {
    loading.value = false
  }
}

onMounted(() => fetchPage(1))

// Reset to page 1 when filters change
watch(filters, () => fetchPage(1))

// ── Display helpers ───────────────────────────────────────────
function formatDate(iso) {
  return new Date(iso).toLocaleDateString('en-PH', { month: 'short', day: 'numeric', year: 'numeric' })
}
function formatTime(iso) {
  return new Date(iso).toLocaleTimeString('en-PH', { hour: '2-digit', minute: '2-digit' })
}

function actionLabel(a) {
  return { CREATED: 'Created', UPDATED: 'Updated', DELETED: 'Deleted',
           ACCESSED: 'Accessed',
           LOGIN: 'Login', LOGOUT: 'Logout',
           PASSWORD_CHANGED: 'Password Changed', INVITED: 'Invited',
           INVITE_ACCEPTED: 'Invite Accepted', INVITE_RESENT: 'Invite Resent',
           INVITE_REVOKED: 'Invite Revoked',
           CONSENT_GRANTED: 'Consent Granted', CONSENT_WITHDRAWN: 'Consent Withdrawn',
           DATA_EXPORTED: 'Data Exported', BREACH_REPORTED: 'Breach Reported',
           DSR_SUBMITTED: 'DSR Submitted', DSR_FULFILLED: 'DSR Fulfilled' }[a] ?? a
}

function actionColor(a) {
  return { CREATED: 'green', UPDATED: 'blue', DELETED: 'red',
           ACCESSED: 'teal',
           LOGIN: 'cyan', LOGOUT: 'secondary',
           PASSWORD_CHANGED: 'orange', INVITED: 'purple',
           INVITE_ACCEPTED: 'green', INVITE_RESENT: 'blue',
           INVITE_REVOKED: 'red',
           CONSENT_GRANTED: 'green', CONSENT_WITHDRAWN: 'orange',
           DATA_EXPORTED: 'indigo', BREACH_REPORTED: 'red',
           DSR_SUBMITTED: 'purple', DSR_FULFILLED: 'green' }[a] ?? 'secondary'
}

function resourceTypeLabel(type) {
  if (!type) return '—'
  return type.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase())
}
</script>
