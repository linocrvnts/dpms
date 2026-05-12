<template>
  <PageHeader title="Billing &amp; Invoices" pretitle="Finance">
    <template #actions>
      <button class="btn btn-primary" @click="openGenerateInvoice">
        <i class="icon ti ti-file-plus me-1"></i> Generate Invoice
      </button>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Error -->
      <div v-if="store.error" class="alert alert-danger alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ store.error }}</div>
        <a class="btn-close" @click="store.error = ''" aria-label="close"></a>
      </div>

      <!-- Summary cards -->
      <div class="row row-deck row-cards mb-4">
        <div class="col-sm-4">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Total billed</div>
              <div class="h1 mb-0">{{ formatMoney(store.summary?.totalBilledCents) }}</div>
            </div>
          </div>
        </div>
        <div class="col-sm-4">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Collected</div>
              <div class="h1 mb-0 text-success">{{ formatMoney(store.summary?.totalCollectedCents) }}</div>
            </div>
          </div>
        </div>
        <div class="col-sm-4">
          <div class="card">
            <div class="card-body">
              <div class="subheader">Outstanding</div>
              <div class="h1 mb-0 text-danger">{{ formatMoney(store.summary?.totalOutstandingCents) }}</div>
            </div>
          </div>
        </div>
      </div>

      <!-- Invoices table -->
      <div class="card">
        <div class="card-body border-bottom py-3">
          <div class="d-flex flex-column flex-sm-row gap-2 align-items-stretch align-items-sm-center">
            <div class="ms-sm-auto order-0 order-sm-1">
              <div class="input-group input-group-flat">
                <span class="input-group-text"><i class="icon ti ti-search"></i></span>
                <input type="text" class="form-control" placeholder="Patient name…"
                       aria-label="Search invoices" />
              </div>
            </div>
            <select class="form-select w-auto order-1 order-sm-0" v-model="invFilters.status"
                    @change="onInvFilter">
              <option value="">All statuses</option>
              <option value="DRAFT">Draft</option>
              <option value="PENDING">Pending</option>
              <option value="PAID">Paid</option>
              <option value="OVERDUE">Overdue</option>
              <option value="CANCELLED">Cancelled</option>
            </select>
          </div>
        </div>

        <div v-if="store.loading" class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading…
        </div>

        <div v-else class="table-responsive">
          <table class="table table-vcenter table-hover table-nowrap card-table">
            <thead>
              <tr>
                <th>Invoice #</th>
                <th>Patient</th>
                <th>Date</th>
                <th class="text-end">Total</th>
                <th class="text-end">Paid</th>
                <th class="text-end">Balance</th>
                <th>Status</th>
                <th>Due date</th>
                <th class="w-1"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="inv in store.invoices" :key="inv.id"
                  class="cursor-pointer"
                  tabindex="0"
                  role="button"
                  :aria-label="`View invoice ${inv.invoiceNumber}`"
                  @click="openInvoice(inv)"
                  @keydown.enter.prevent="openInvoice(inv)"
                  @keydown.space.prevent="openInvoice(inv)"
              >
                <td class="fw-medium">{{ inv.invoiceNumber }}</td>
                <td>{{ inv.patientName ?? '—' }}</td>
                <td>{{ formatDate(inv.createdAt?.split('T')[0]) }}</td>
                <td class="text-end">{{ formatMoney(inv.totalCents) }}</td>
                <td class="text-end">{{ formatMoney(inv.paidCents) }}</td>
                <td class="text-end">
                  <span :class="inv.balanceCents > 0 ? 'text-danger' : 'text-success'">
                    {{ formatMoney(inv.balanceCents) }}
                  </span>
                </td>
                <td><InvoiceStatusBadge :status="inv.status" /></td>
                <td>{{ inv.dueDate ? formatDate(inv.dueDate) : '—' }}</td>
                <td @click.stop>
                  <TableDropdown>
                    <a v-if="inv.status === 'PENDING' || inv.status === 'OVERDUE'"
                       href="#" class="dropdown-item"
                       @click.prevent="openPayment(inv)">
                      <i class="ti ti-cash dropdown-item-icon"></i>Record Payment
                    </a>
                    <a href="#" class="dropdown-item" @click.prevent="openInvoice(inv)">
                      <i class="ti ti-receipt dropdown-item-icon"></i>View Details
                    </a>
                    <template v-if="inv.status !== 'CANCELLED' && inv.status !== 'PAID'">
                      <div class="dropdown-divider"></div>
                      <a href="#" class="dropdown-item text-danger"
                         @click.prevent="store.cancelInvoice(inv.id)">
                        <i class="ti ti-x dropdown-item-icon"></i>Cancel
                      </a>
                    </template>
                  </TableDropdown>
                </td>
              </tr>
              <tr v-if="!store.loading && store.invoices.length === 0">
                <td colspan="9" class="text-center text-secondary py-4">No invoices found.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="card-footer d-flex align-items-center">
          <div class="row g-2 justify-content-center justify-content-sm-between w-100 align-items-center">
            <div class="col-auto">
              <p class="m-0 text-secondary">
                Showing <strong>{{ store.invoices.length }}</strong> of
                <strong>{{ store.invTotal }}</strong> invoices
              </p>
            </div>
            <div class="col-auto">
              <AppPagination
                :current-page="store.invPage"
                :total-pages="invTotalPages"
                :page-numbers="invPageNumbers"
                @prev="invGoTo(store.invPage - 1)"
                @next="invGoTo(store.invPage + 1)"
                @go-to="invGoTo"
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- ── Record Payment Modal ───────────────────────────────────────────── -->
  <AppModal id="modal-payment" title="Record Payment" v-model="showPaymentModal">
    <div v-if="paymentError" class="alert alert-danger mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ paymentError }}</div>
    </div>
    <div class="row g-3">
      <div class="col-12">
        <div class="text-secondary small mb-2">
          Invoice <strong>{{ paymentInvoice?.invoiceNumber }}</strong> —
          Balance: <strong class="text-danger">{{ formatMoney(paymentBalance) }}</strong>
        </div>
      </div>
      <div class="col-md-6">
        <label class="form-label required" for="pay-amount">Amount paid (₱)</label>
        <input type="number" class="form-control" id="pay-amount"
               v-model.number="paymentForm.amount" min="0.01" step="0.01" />
      </div>
      <div class="col-md-6">
        <label class="form-label" for="pay-date">Payment date</label>
        <AppDatePicker v-model="paymentForm.date" id="pay-date" placeholder="Select date" />
      </div>
      <div class="col-md-6">
        <label class="form-label" for="pay-method">Payment method</label>
        <select class="form-select" id="pay-method" v-model="paymentForm.method">
          <option value="">Select…</option>
          <option value="cash">Cash</option>
          <option value="transfer">Transfer</option>
          <option value="gcash">GCash</option>
          <option value="credit_debit">Credit/Debit</option>
        </select>
      </div>
      <div class="col-md-6">
        <label class="form-label" for="pay-notes">Notes</label>
        <input type="text" class="form-control" id="pay-notes"
               v-model="paymentForm.notes" placeholder="Reference number, etc." />
      </div>
    </div>
    <template #footer-actions>
      <button type="button" class="btn btn-primary"
              :disabled="paymentSaving" @click="submitPayment">
        <span v-if="paymentSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-cash me-1"></i>
        Save Payment
      </button>
    </template>
  </AppModal>

  <!-- ── Generate Invoice Modal ─────────────────────────────────────────── -->
  <AppModal id="modal-generate-invoice" title="Generate Invoice" v-model="showGenModal" size="lg">
    <div v-if="genError" class="alert alert-danger mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ genError }}</div>
    </div>

    <!-- Patient search -->
    <div class="row g-3 mb-3">
      <div class="col-12">
        <label class="form-label required">Patient</label>
        <RemoteSearchSelect
          v-model="genPatientId"
          :search-fn="genPatientSearchFn"
          :fetch-fn="genPatientFetchFn"
          :label-fn="p => `${p.firstName} ${p.lastName}`"
          value-field="id"
          placeholder="Search patients…"
          input-id="gen-patient"
          @select="onGenPatientSelected"
        />
      </div>
    </div>

    <!-- Outstanding records -->
    <div v-if="genLoading" class="text-center text-secondary py-4">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading records…
    </div>

    <div v-else-if="genPatientId && genRecords.length === 0" class="text-center text-secondary py-4">
      No outstanding treatment records for this patient.
    </div>

    <div v-else-if="genRecords.length > 0">
      <div class="subheader mb-2">Outstanding treatment records</div>
      <div class="list-group list-group-flush mb-3">
        <div v-for="r in genRecords" :key="r.id"
             class="list-group-item">
          <label class="form-check d-flex align-items-center gap-3 mb-0">
            <input type="checkbox" class="form-check-input m-0 flex-shrink-0"
                   :value="r.id" v-model="genSelected" />
            <div class="flex-fill">
              <div class="fw-medium">{{ formatDate(r.date) }}</div>
              <div v-for="(l, i) in r.lines" :key="i" class="text-secondary small">
                <span v-if="formatTeeth(l.toothNumbers) !== '—'" class="me-1">{{ formatTeeth(l.toothNumbers) }}</span>
                {{ l.procedureName ?? '—' }}
              </div>
            </div>
            <div class="fw-medium ms-auto">{{ formatMoney(r.totalChargedCents) }}</div>
          </label>
        </div>
      </div>

      <div class="d-flex justify-content-between align-items-center">
        <div class="text-secondary small">
          {{ genSelected.length }} of {{ genRecords.length }} selected
        </div>
        <div class="fw-bold">
          Total: {{ formatMoney(genSelectedTotal) }}
        </div>
      </div>
    </div>

    <template #footer-actions>
      <button type="button" class="btn btn-primary"
              :disabled="genSaving || genSelected.length === 0"
              @click="submitGenerate">
        <span v-if="genSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-file-plus me-1"></i>
        Generate Invoice
      </button>
    </template>
  </AppModal>

  <!-- ── Invoice Detail Modal ──────────────────────────────────────────── -->
  <AppModal id="modal-invoice-detail" :title="`Invoice ${selectedInvoice?.invoiceNumber ?? ''}`"
            v-model="showDetailModal" size="lg">

    <div v-if="selectedInvoice" class="invoice-detail">
      <!-- Header info -->
      <div class="row g-3 mb-4">
        <div class="col-sm-6">
          <div class="text-secondary small">Patient</div>
          <div class="fw-medium">{{ selectedInvoice.patientName ?? '—' }}</div>
        </div>
        <div class="col-sm-3">
          <div class="text-secondary small">Date</div>
          <div>{{ formatDate(selectedInvoice.createdAt?.split('T')[0]) }}</div>
        </div>
        <div class="col-sm-3">
          <div class="text-secondary small">Status</div>
          <InvoiceStatusBadge :status="selectedInvoice.status" />
        </div>
      </div>

      <!-- Line items -->
      <div class="subheader mb-2">Procedures</div>
      <table class="table table-sm table-vcenter mb-4">
        <thead>
          <tr>
            <th>Procedure</th>
            <th class="text-center">Qty</th>
            <th class="text-end">Unit price</th>
            <th class="text-end">Total</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="l in selectedInvoice.lines" :key="l.id">
            <td>{{ l.treatmentName ?? '—' }}</td>
            <td class="text-center">{{ l.quantity }}</td>
            <td class="text-end">{{ formatMoney(l.unitPriceCents) }}</td>
            <td class="text-end">{{ formatMoney(l.lineTotalCents) }}</td>
          </tr>
          <tr v-if="!selectedInvoice.lines?.length">
            <td colspan="4" class="text-secondary text-center">No line items.</td>
          </tr>
        </tbody>
        <tfoot>
          <tr>
            <td colspan="3" class="text-end fw-medium">Total</td>
            <td class="text-end fw-medium">{{ formatMoney(selectedInvoice.totalCents) }}</td>
          </tr>
        </tfoot>
      </table>

      <!-- Payment history -->
      <div class="subheader mb-2">Payment history</div>
      <table class="table table-sm table-vcenter mb-3">
        <thead>
          <tr>
            <th>Date</th>
            <th>Method</th>
            <th>Notes</th>
            <th class="text-end">Amount</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="p in selectedInvoice.payments" :key="p.id">
            <td>{{ formatDate(p.paymentDate) }}</td>
            <td>{{ formatMethod(p.paymentMethod) }}</td>
            <td class="text-secondary">{{ p.notes ?? '—' }}</td>
            <td class="text-end text-success">{{ formatMoney(p.amountCents) }}</td>
          </tr>
          <tr v-if="!selectedInvoice.payments?.length">
            <td colspan="4" class="text-secondary text-center">No payments recorded.</td>
          </tr>
        </tbody>
      </table>

      <!-- Balance summary -->
      <div class="d-flex justify-content-end">
        <table class="table table-sm w-auto">
          <tbody>
            <tr>
              <td class="text-secondary pe-4">Total charged</td>
              <td class="text-end fw-medium">{{ formatMoney(selectedInvoice.totalCents) }}</td>
            </tr>
            <tr>
              <td class="text-secondary pe-4">Total paid</td>
              <td class="text-end text-success fw-medium">{{ formatMoney(selectedInvoice.paidCents) }}</td>
            </tr>
            <tr class="border-top">
              <td class="pe-4 fw-bold">Balance</td>
              <td class="text-end fw-bold"
                  :class="selectedInvoice.balanceCents > 0 ? 'text-danger' : 'text-success'">
                {{ formatMoney(selectedInvoice.balanceCents) }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <template #footer-actions>
      <button type="button" class="btn btn-ghost-secondary" @click="printInvoice">
        <i class="icon ti ti-printer me-1"></i>Print
      </button>
      <button v-if="selectedInvoice?.status === 'PENDING' || selectedInvoice?.status === 'OVERDUE'"
              type="button" class="btn btn-primary"
              @click="openPaymentFromDetail">
        <i class="icon ti ti-cash me-1"></i>Record Payment
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, computed, onMounted, defineComponent, h } from 'vue'
import { useBillingStore } from '@/stores/billing'
import PageHeader from '@/components/ui/PageHeader.vue'
import AppModal from '@/components/ui/AppModal.vue'
import AppDatePicker from '@/components/ui/AppDatePicker.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import RemoteSearchSelect from '@/components/ui/RemoteSearchSelect.vue'
import { gql } from '@/lib/gqlClient'
import { formatPhone } from '@/lib/formatPhone'

// ── Invoice status badge ──────────────────────────────────────────────────────
const InvoiceStatusBadge = defineComponent({
  props: { status: String },
  setup(props) {
    const MAP = {
      DRAFT:     { label: 'Draft',     color: 'secondary' },
      PENDING:   { label: 'Pending',   color: 'warning'   },
      PAID:      { label: 'Paid',      color: 'success'   },
      OVERDUE:   { label: 'Overdue',   color: 'danger'    },
      CANCELLED: { label: 'Cancelled', color: 'secondary' },
    }
    return () => {
      const s = MAP[props.status] ?? { label: props.status, color: 'secondary' }
      return h('span', { class: `badge bg-${s.color}-lt` }, s.label)
    }
  },
})

// ── Store ─────────────────────────────────────────────────────────────────────
const store = useBillingStore()

// ── Clinic info (for print header) ────────────────────────────────────────────
const CLINIC_QUERY = `query { clinicSettings { name email phone } }`
const clinicInfo = ref({ name: '', email: '', phone: '' })

// ── Filters & pagination ──────────────────────────────────────────────────────
const invFilters = reactive({ status: '' })

const invTotalPages  = computed(() => Math.max(1, Math.ceil(store.invTotal / store.invPageSize)))
const invPageNumbers = computed(() => {
  const pages = []
  for (let i = Math.max(1, store.invPage - 2); i <= Math.min(invTotalPages.value, store.invPage + 2); i++) pages.push(i)
  return pages
})

function onInvFilter() {
  store.invPage = 1
  store.fetchInvoices({ status: invFilters.status || undefined })
}
function invGoTo(p) {
  store.invPage = p
  store.fetchInvoices({ status: invFilters.status || undefined })
}

function openInvoice(inv) {
  selectedInvoice.value  = inv
  showDetailModal.value  = true
}

function openPaymentFromDetail() {
  showDetailModal.value = false
  openPayment(selectedInvoice.value)
}

function printInvoice() {
  if (!selectedInvoice.value) return
  const inv = selectedInvoice.value
  const clinic = clinicInfo.value

  // ── Procedure rows ──────────────────────────────────────────────────────
  const lineRows = (inv.lines ?? []).map((l, i) =>
    `<tr>
      <td style="padding:10px 12px;text-align:center;color:#666">${i + 1}</td>
      <td style="padding:10px 12px">
        <div style="font-weight:500">${esc(l.treatmentName ?? '—')}</div>
      </td>
      <td style="padding:10px 12px;text-align:center">${l.quantity}</td>
      <td style="padding:10px 12px;text-align:right;white-space:nowrap">${formatMoney(l.unitPriceCents)}</td>
      <td style="padding:10px 12px;text-align:right;white-space:nowrap">${formatMoney(l.lineTotalCents)}</td>
    </tr>`
  ).join('')

  // ── Payment summary line ────────────────────────────────────────────────
  const paymentSummary = (inv.payments ?? []).length > 0
    ? (inv.payments ?? []).map(p =>
        `${formatDate(p.paymentDate)} — ${formatMethod(p.paymentMethod)} — ${formatMoney(p.amountCents)}`
      ).join('<br>')
    : ''

  // ── Build document ──────────────────────────────────────────────────────
  const html = `
    <div style="max-width:800px;margin:0 auto;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;color:#1e293b;font-size:14px;line-height:1.5">

      <!-- Header: clinic + patient -->
      <div style="display:flex;justify-content:space-between;margin-bottom:24px">
        <div>
          <div style="font-size:18px;font-weight:600;margin-bottom:4px">${esc(clinic.name || 'Clinic')}</div>
          ${clinic.phone ? `<div style="color:#666">${esc(formatPhone(clinic.phone))}</div>` : ''}
          ${clinic.email ? `<div style="color:#666">${esc(clinic.email)}</div>` : ''}
        </div>
        <div style="text-align:right">
          <div style="font-size:18px;font-weight:600;margin-bottom:4px">Patient</div>
          <div>${esc(inv.patientName ?? '—')}</div>
        </div>
      </div>

      <!-- Invoice title + meta -->
      <div style="margin-bottom:32px">
        <h1 style="font-size:24px;font-weight:700;margin:0 0 8px 0">Invoice ${esc(inv.invoiceNumber)}</h1>
        <div style="color:#666">
          Date: ${formatDate(inv.createdAt?.split('T')[0])}${inv.dueDate ? ` &nbsp;·&nbsp; Due: ${formatDate(inv.dueDate)}` : ''}
        </div>
      </div>

      <!-- Procedures table -->
      <table style="width:100%;table-layout:fixed;border-collapse:collapse;margin-bottom:32px">
        <colgroup>
          <col style="width:6%">
          <col style="width:44%">
          <col style="width:10%">
          <col style="width:20%">
          <col style="width:20%">
        </colgroup>
        <thead>
          <tr style="border-bottom:2px solid #d1d5db">
            <th style="padding:10px 12px;text-align:center;color:#666;font-weight:500"></th>
            <th style="padding:10px 12px;text-align:left;font-weight:500">Procedure</th>
            <th style="padding:10px 12px;text-align:center;font-weight:500">Qty</th>
            <th style="padding:10px 12px;text-align:right;font-weight:500">Unit Price</th>
            <th style="padding:10px 12px;text-align:right;font-weight:500">Amount</th>
          </tr>
        </thead>
        <tbody style="border-bottom:1px solid #e5e7eb">
          ${lineRows || '<tr><td colspan="5" style="padding:16px 12px;text-align:center;color:#999">No procedures.</td></tr>'}
        </tbody>
        <tfoot>
          <tr>
            <td colspan="4" style="padding:8px 12px 6px 0;text-align:right;color:#666">Total charged</td>
            <td style="padding:8px 12px 6px 12px;text-align:right;font-weight:500;white-space:nowrap">${formatMoney(inv.totalCents)}</td>
          </tr>
          <tr>
            <td colspan="4" style="padding:6px 12px 6px 0;text-align:right;color:#666">Total paid</td>
            <td style="padding:6px 12px;text-align:right;font-weight:500;color:#16a34a;white-space:nowrap">${formatMoney(inv.paidCents)}</td>
          </tr>
          <tr style="border-top:2px solid #1e293b">
            <td colspan="4" style="padding:10px 12px 0 0;text-align:right;font-weight:700;font-size:15px">Balance Due</td>
            <td style="padding:10px 12px 0 12px;text-align:right;font-weight:700;font-size:15px;white-space:nowrap;color:${inv.balanceCents > 0 ? '#dc2626' : '#16a34a'}">${formatMoney(inv.balanceCents)}</td>
          </tr>
        </tfoot>
      </table>

      ${paymentSummary ? `
      <!-- Payment history (compact) -->
      <div style="margin-bottom:32px">
        <div style="font-weight:500;margin-bottom:6px;color:#666;font-size:12px;text-transform:uppercase;letter-spacing:0.05em">Payments Received</div>
        <div style="font-size:13px;color:#666;line-height:1.7">${paymentSummary}</div>
      </div>
      ` : ''}

      <!-- Footer -->
      <div style="text-align:center;color:#999;font-size:13px;padding-top:24px;border-top:1px solid #e5e7eb">
        Thank you for your visit.
      </div>
    </div>
  `

  let area = document.getElementById('print-area')
  if (!area) {
    area = document.createElement('div')
    area.id = 'print-area'
    document.body.appendChild(area)
  }
  area.innerHTML = html
  window.print()
}

/** Escape HTML entities for safe interpolation into print markup */
function esc(str) {
  if (!str) return ''
  return str.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

// ── Invoice detail ────────────────────────────────────────────────────────────
const showDetailModal  = ref(false)
const selectedInvoice  = ref(null)

// ── Record Payment ────────────────────────────────────────────────────────────
const showPaymentModal = ref(false)
const paymentInvoice   = ref(null)
const paymentSaving    = ref(false)
const paymentError     = ref('')
const paymentForm      = reactive({ amount: 0, date: '', method: '', notes: '' })

const paymentBalance = computed(() => {
  if (!paymentInvoice.value) return 0
  return (paymentInvoice.value.totalCents ?? 0) - (paymentInvoice.value.paidCents ?? 0)
})

function openPayment(inv) {
  paymentInvoice.value = inv
  paymentForm.amount   = (paymentBalance.value / 100)
  paymentForm.date     = new Date().toISOString().split('T')[0]
  paymentForm.method   = ''
  paymentForm.notes    = ''
  paymentError.value   = ''
  showPaymentModal.value = true
}

async function submitPayment() {
  if (!paymentForm.amount || paymentForm.amount <= 0) return
  paymentSaving.value = true
  paymentError.value  = ''
  try {
    await store.recordInvoicePayment({
      invoiceId:     paymentInvoice.value.id,
      amountCents:   Math.round(paymentForm.amount * 100),
      paymentDate:   paymentForm.date || null,
      paymentMethod: paymentForm.method || null,
      notes:         paymentForm.notes.trim() || null,
    })
    showPaymentModal.value = false
    store.fetchSummary(new Date().getFullYear(), new Date().getMonth() + 1)
  } catch (e) {
    paymentError.value = e.message
  } finally {
    paymentSaving.value = false
  }
}

// ── Generate Invoice ───────────────────────────────────────────────────────────
const showGenModal = ref(false)
const genPatientId = ref('')
const genRecords   = ref([])
const genSelected  = ref([])
const genLoading   = ref(false)
const genSaving    = ref(false)
const genError     = ref('')

// ── Patient search/fetch for RemoteSearchSelect ─────────────────────────────
const GEN_PATIENT_SEARCH_QUERY = `
  query PatientSearch($filter: PatientFilter) {
    patients(filter: $filter) {
      total page pageSize
      items { id firstName lastName phone }
    }
  }
`

const GEN_PATIENT_FETCH_QUERY = `
  query PatientFetch($id: UUID!) {
    patient(id: $id) { id firstName lastName phone }
  }
`

async function genPatientSearchFn(query, page, pageSize) {
  const data = await gql(GEN_PATIENT_SEARCH_QUERY, {
    filter: { search: query, page, pageSize },
  })
  return data.patients
}

async function genPatientFetchFn(id) {
  const data = await gql(GEN_PATIENT_FETCH_QUERY, { id })
  return data.patient ?? null
}

function onGenPatientSelected() {
  // Triggered after v-model updates genPatientId
  onGenPatientChange()
}

const genSelectedTotal = computed(() =>
  genRecords.value
    .filter(r => genSelected.value.includes(r.id))
    .reduce((sum, r) => sum + (r.totalChargedCents ?? 0), 0)
)

async function openGenerateInvoice() {
  genPatientId.value = ''
  genRecords.value   = []
  genSelected.value  = []
  genError.value     = ''
  showGenModal.value = true
}

async function onGenPatientChange() {
  genRecords.value  = []
  genSelected.value = []
  if (!genPatientId.value) return
  genLoading.value = true
  try {
    const records = await store.fetchPatientOutstanding(genPatientId.value)
    genRecords.value = records
    // Pre-select all
    genSelected.value = records.map(r => r.id)
  } catch (e) {
    genError.value = e.message
  } finally {
    genLoading.value = false
  }
}

async function submitGenerate() {
  if (!genSelected.value.length) return
  genSaving.value = true
  genError.value  = ''
  try {
    await store.generateInvoice(genSelected.value)
    showGenModal.value = false
    const now = new Date()
    store.fetchSummary(now.getFullYear(), now.getMonth() + 1)
  } catch (e) {
    genError.value = e.message
  } finally {
    genSaving.value = false
  }
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatDate(d) {
  if (!d) return '—'
  return new Date(d + 'T00:00:00').toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}

function formatMoney(cents) {
  if (cents == null) return '₱0.00'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}

function formatTeeth(json) {
  try {
    const arr = JSON.parse(json || '[]')
    return arr.length ? arr.join(', ') : '—'
  } catch { return '—' }
}

function formatMethod(method) {
  const MAP = { cash: 'Cash', transfer: 'Transfer', gcash: 'GCash', credit_debit: 'Credit/Debit' }
  return MAP[method] ?? method ?? '—'
}
onMounted(() => {
  const now = new Date()
  store.fetchInvoices()
  store.fetchSummary(now.getFullYear(), now.getMonth() + 1)
  gql(CLINIC_QUERY).then(data => {
    if (data.clinicSettings) clinicInfo.value = data.clinicSettings
  }).catch(() => {})
})
</script>
