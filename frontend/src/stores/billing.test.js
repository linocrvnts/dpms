import { describe, it, expect, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useBillingStore } from './billing'

// Mock the gql client
vi.mock('@/lib/gqlClient', () => ({
  gql: vi.fn(),
}))

import { gql } from '@/lib/gqlClient'

describe('useBillingStore', () => {
  let store

  beforeEach(() => {
    setActivePinia(createPinia())
    store = useBillingStore()
    vi.clearAllMocks()
  })

  // ── fetchInvoices ─────────────────────────────────────────────────────────

  it('fetchInvoices populates invoices and pagination', async () => {
    // Arrange
    gql.mockResolvedValueOnce({
      invoices: {
        items: [{ id: '1', invoiceNumber: 'INV-001', totalCents: 10000 }],
        total: 1,
        page: 1,
        pageSize: 20,
      },
    })

    // Act
    await store.fetchInvoices()

    // Assert
    expect(store.invoices).toHaveLength(1)
    expect(store.invoices[0].invoiceNumber).toBe('INV-001')
    expect(store.invTotal).toBe(1)
    expect(store.loading).toBe(false)
    expect(store.error).toBe('')
  })

  it('fetchInvoices sets loading during call', async () => {
    // Arrange — gql never resolves (we check loading mid-flight)
    let resolveGql
    gql.mockReturnValueOnce(new Promise(r => { resolveGql = r }))

    // Act
    const promise = store.fetchInvoices()
    expect(store.loading).toBe(true)

    // Resolve
    resolveGql({
      invoices: { items: [], total: 0, page: 1, pageSize: 20 },
    })
    await promise

    // Assert
    expect(store.loading).toBe(false)
  })

  it('fetchInvoices sets error on failure', async () => {
    // Arrange
    gql.mockRejectedValueOnce(new Error('Network error'))

    // Act
    await store.fetchInvoices()

    // Assert
    expect(store.error).toBe('Network error')
    expect(store.loading).toBe(false)
    expect(store.invoices).toHaveLength(0)
  })

  // ── fetchRecords ──────────────────────────────────────────────────────────

  it('fetchRecords populates records', async () => {
    gql.mockResolvedValueOnce({
      treatmentRecords: {
        items: [{ id: 'r1', totalChargedCents: 12000 }],
        total: 1,
        page: 1,
        pageSize: 20,
      },
    })

    await store.fetchRecords()

    expect(store.records).toHaveLength(1)
    expect(store.records[0].totalChargedCents).toBe(12000)
    expect(store.recTotal).toBe(1)
  })

  it('fetchRecords sets error on failure', async () => {
    gql.mockRejectedValueOnce(new Error('Server error'))

    await store.fetchRecords()

    expect(store.error).toBe('Server error')
    expect(store.records).toHaveLength(0)
  })

  // ── cancelInvoice ─────────────────────────────────────────────────────────

  it('cancelInvoice updates local status to CANCELLED', async () => {
    // Arrange — pre-populate an invoice
    store.invoices = [
      { id: 'inv-1', status: 'PENDING', totalCents: 10000 },
    ]
    gql.mockResolvedValueOnce(true)

    // Act
    await store.cancelInvoice('inv-1')

    // Assert — local state updated without re-fetch
    expect(store.invoices[0].status).toBe('CANCELLED')
  })

  // ── deleteRecord ──────────────────────────────────────────────────────────

  it('deleteRecord removes record from local state', async () => {
    // Arrange
    store.records = [
      { id: 'r1', totalChargedCents: 5000 },
      { id: 'r2', totalChargedCents: 8000 },
    ]
    gql.mockResolvedValueOnce(true)

    // Act
    await store.deleteRecord('r1')

    // Assert
    expect(store.records).toHaveLength(1)
    expect(store.records[0].id).toBe('r2')
  })

  // ── recordInvoicePayment ──────────────────────────────────────────────────

  it('recordInvoicePayment updates invoice in local state', async () => {
    // Arrange
    store.invoices = [
      { id: 'inv-1', status: 'PENDING', totalCents: 10000, paidCents: 0 },
    ]
    gql.mockResolvedValueOnce({
      addInvoicePayment: {
        id: 'inv-1',
        status: 'PAID',
        totalCents: 10000,
        paidCents: 10000,
        balanceCents: 0,
      },
    })

    // Act
    const result = await store.recordInvoicePayment({
      invoiceId: 'inv-1',
      amountCents: 10000,
      paymentMethod: 'cash',
    })

    // Assert — local invoice updated
    expect(store.invoices[0].status).toBe('PAID')
    expect(store.invoices[0].paidCents).toBe(10000)
    expect(result.balanceCents).toBe(0)
  })

  // ── fetchSummary ──────────────────────────────────────────────────────────

  it('fetchSummary populates summary', async () => {
    gql.mockResolvedValueOnce({
      billingSummary: {
        totalBilledCents: 50000,
        totalCollectedCents: 30000,
        totalOutstandingCents: 20000,
      },
    })

    await store.fetchSummary(2025, 1)

    expect(store.summary).not.toBeNull()
    expect(store.summary.totalBilledCents).toBe(50000)
    expect(store.summary.totalCollectedCents).toBe(30000)
  })

  // ── markPaid ──────────────────────────────────────────────────────────────

  it('markPaid does nothing when balance is zero', async () => {
    store.invoices = [
      { id: 'inv-1', totalCents: 10000, paidCents: 10000 },
    ]

    await store.markPaid('inv-1')

    // Assert — gql was never called (balance <= 0)
    expect(gql).not.toHaveBeenCalled()
  })

  it('markPaid does nothing when invoice not found', async () => {
    store.invoices = []

    await store.markPaid('nonexistent')

    expect(gql).not.toHaveBeenCalled()
  })

  // ── fetchPatientOutstanding ────────────────────────────────────────────────

  it('fetchPatientOutstanding filters out invoiced records', async () => {
    gql.mockResolvedValueOnce({
      treatmentRecords: {
        items: [
          { id: 'r1', invoiceId: null },
          { id: 'r2', invoiceId: 'inv-1' },
          { id: 'r3', invoiceId: null },
        ],
      },
    })

    const result = await store.fetchPatientOutstanding('patient-1')

    // Assert — only records without invoiceId
    expect(result).toHaveLength(2)
    expect(result.map(r => r.id)).toEqual(['r1', 'r3'])
  })
})
