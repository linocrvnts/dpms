import { defineStore } from 'pinia'
import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

// ── GraphQL ───────────────────────────────────────────────────────────────────

const TREATMENT_RECORDS_QUERY = `
  query TreatmentRecords($filter: TreatmentRecordFilter) {
    treatmentRecords(filter: $filter) {
      total page pageSize
      items {
        id patientId appointmentId invoiceId date
        procedureNotes nextAppointmentDate patientName
        totalChargedCents
        dentists { userId dentistName role }
        lines { id toothNumbers procedureName amountChargedCents sortOrder }
        createdAt updatedAt
      }
    }
  }
`

const CREATE_RECORD_MUTATION = `
  mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
    createTreatmentRecord(input: $input) {
      id patientId date totalChargedCents
      patientName dentists { dentistName role }
      lines { id toothNumbers procedureName amountChargedCents }
    }
  }
`

const UPDATE_RECORD_MUTATION = `
  mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
    updateTreatmentRecord(id: $id, input: $input) {
      id patientId date totalChargedCents
      patientName dentists { dentistName role }
      lines { id toothNumbers procedureName amountChargedCents }
    }
  }
`

const DELETE_RECORD_MUTATION = `
  mutation DeleteTreatmentRecord($id: UUID!) {
    deleteTreatmentRecord(id: $id)
  }
`

const INVOICES_QUERY = `
  query Invoices($filter: InvoiceFilter) {
    invoices(filter: $filter) {
      total page pageSize
      items {
        id invoiceNumber patientId appointmentId
        subtotalCents discountCents taxCents totalCents
        paidCents balanceCents
        status dueDate paidAt notes patientName
        lines { id treatmentName quantity unitPriceCents lineTotalCents }
        payments { id amountCents paymentDate paymentMethod notes createdAt }
        createdAt
      }
    }
  }
`

const BILLING_SUMMARY_QUERY = `
  query BillingSummary($year: Int, $month: Int) {
    billingSummary(year: $year, month: $month) {
      totalBilledCents totalCollectedCents totalOutstandingCents
    }
  }
`

const GENERATE_INVOICE_MUTATION = `
  mutation GenerateInvoiceFromRecords($recordIds: [UUID!]!) {
    generateInvoiceFromRecords(recordIds: $recordIds) {
      id invoiceNumber patientId totalCents status createdAt patientName
    }
  }
`

const PATIENT_OUTSTANDING_QUERY = `
  query PatientOutstandingRecords($filter: TreatmentRecordFilter) {
    treatmentRecords(filter: $filter) {
      items {
        id date totalChargedCents invoiceId
        lines { procedureName toothNumbers amountChargedCents }
      }
    }
  }
`

const RECORD_PAYMENT_MUTATION = `
  mutation AddInvoicePayment($input: AddInvoicePaymentInput!) {
    addInvoicePayment(input: $input) {
      id invoiceNumber totalCents status paidAt
      paidCents balanceCents
      payments { id amountCents paymentDate paymentMethod notes createdAt }
      patientName
    }
  }
`

const CANCEL_INVOICE_MUTATION = `
  mutation CancelInvoice($id: UUID!) {
    cancelInvoice(id: $id)
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useBillingStore = defineStore('billing', () => {
  // Treatment records
  const records   = ref([])
  const recTotal  = ref(0)
  const recPage   = ref(1)
  const recPageSize = ref(20)

  // Invoices
  const invoices    = ref([])
  const invTotal    = ref(0)
  const invPage     = ref(1)
  const invPageSize = ref(20)

  // Summary
  const summary = ref(null)

  const loading = ref(false)
  const error   = ref('')

  // ── Treatment records ───────────────────────────────────────────────────────
  async function fetchRecords(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(TREATMENT_RECORDS_QUERY, {
        filter: { page: recPage.value, pageSize: recPageSize.value, ...filter },
      })
      records.value    = data.treatmentRecords.items
      recTotal.value   = data.treatmentRecords.total
      recPage.value    = data.treatmentRecords.page
      recPageSize.value = data.treatmentRecords.pageSize
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  async function createRecord(input) {
    const data = await gql(CREATE_RECORD_MUTATION, { input })
    await fetchRecords()
    return data.createTreatmentRecord
  }

  async function updateRecord(id, input) {
    const data = await gql(UPDATE_RECORD_MUTATION, { id, input })
    const idx = records.value.findIndex(r => r.id === id)
    if (idx !== -1) records.value[idx] = data.updateTreatmentRecord
    return data.updateTreatmentRecord
  }

  async function deleteRecord(id) {
    await gql(DELETE_RECORD_MUTATION, { id })
    records.value = records.value.filter(r => r.id !== id)
  }

  // ── Invoices ────────────────────────────────────────────────────────────────
  async function fetchInvoices(filter = {}) {
    loading.value = true
    error.value   = ''
    try {
      const data = await gql(INVOICES_QUERY, {
        filter: { page: invPage.value, pageSize: invPageSize.value, ...filter },
      })
      invoices.value    = data.invoices.items
      invTotal.value    = data.invoices.total
      invPage.value     = data.invoices.page
      invPageSize.value = data.invoices.pageSize
    } catch (e) {
      error.value = e.message
    } finally {
      loading.value = false
    }
  }

  async function markPaid(id) {
    // Full payment — pay the remaining balance
    const inv = invoices.value.find(i => i.id === id)
    if (!inv) return
    const balance = (inv.totalCents ?? 0) - (inv.paidCents ?? 0)
    if (balance <= 0) return
    return recordInvoicePayment({ invoiceId: id, amountCents: balance })
  }

  async function cancelInvoice(id) {
    await gql(CANCEL_INVOICE_MUTATION, { id })
    const idx = invoices.value.findIndex(i => i.id === id)
    if (idx !== -1) invoices.value[idx].status = 'CANCELLED'
  }

  async function generateInvoice(recordIds) {
    const data = await gql(GENERATE_INVOICE_MUTATION, { recordIds })
    await fetchInvoices()
    return data.generateInvoiceFromRecords
  }

  async function fetchPatientOutstanding(patientId) {
    const data = await gql(PATIENT_OUTSTANDING_QUERY, {
      filter: { patientId, pageSize: 100 },
    })
    // Return only records without an invoice
    return (data.treatmentRecords.items ?? []).filter(r => !r.invoiceId)
  }

  async function recordInvoicePayment({ invoiceId, amountCents, paymentDate, paymentMethod, notes }) {
    const data = await gql(RECORD_PAYMENT_MUTATION, {
      input: { invoiceId, amountCents, paymentDate, paymentMethod, notes },
    })
    const updated = data.addInvoicePayment
    const idx = invoices.value.findIndex(i => i.id === invoiceId)
    if (idx !== -1) invoices.value[idx] = updated
    return updated
  }

  // ── Summary ─────────────────────────────────────────────────────────────────
  async function fetchSummary(year, month) {
    try {
      const data = await gql(BILLING_SUMMARY_QUERY, { year, month })
      summary.value = data.billingSummary
    } catch (e) {
      error.value = e.message
    }
  }

  return {
    records, recTotal, recPage, recPageSize,
    invoices, invTotal, invPage, invPageSize,
    summary, loading, error,
    fetchRecords, createRecord, updateRecord, deleteRecord,
    fetchInvoices, markPaid, cancelInvoice, generateInvoice, fetchPatientOutstanding,
    recordInvoicePayment, fetchSummary,
  }
})
