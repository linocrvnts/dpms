import { describe, it, expect, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useCashRegisterStore } from './cashRegister'

vi.mock('@/lib/gqlClient', () => ({
  gql: vi.fn(),
}))

import { gql } from '@/lib/gqlClient'

describe('useCashRegisterStore', () => {
  let store

  beforeEach(() => {
    setActivePinia(createPinia())
    store = useCashRegisterStore()
    vi.clearAllMocks()
  })

  // ── fetchEntries ──────────────────────────────────────────────────────────

  it('fetchEntries populates entries and pagination', async () => {
    gql.mockResolvedValueOnce({
      cashRegisterEntries: {
        items: [
          { id: '1', entryType: 'CASH_OUT', category: 'FOOD', amountCents: 5000 },
        ],
        total: 1,
        page: 1,
        pageSize: 50,
      },
    })

    await store.fetchEntries()

    expect(store.entries).toHaveLength(1)
    expect(store.entries[0].category).toBe('FOOD')
    expect(store.total).toBe(1)
    expect(store.loading).toBe(false)
    expect(store.error).toBe('')
  })

  it('fetchEntries sets error on failure', async () => {
    gql.mockRejectedValueOnce(new Error('Connection refused'))

    await store.fetchEntries()

    expect(store.error).toBe('Connection refused')
    expect(store.loading).toBe(false)
    expect(store.entries).toHaveLength(0)
  })

  it('fetchEntries passes filter to gql', async () => {
    gql.mockResolvedValueOnce({
      cashRegisterEntries: { items: [], total: 0, page: 1, pageSize: 50 },
    })

    await store.fetchEntries({ dateFrom: '2025-01-01', entryType: 'CASH_OUT' })

    expect(gql).toHaveBeenCalledWith(
      expect.any(String),
      expect.objectContaining({
        filter: expect.objectContaining({
          dateFrom: '2025-01-01',
          entryType: 'CASH_OUT',
          page: 1,
          pageSize: 50,
        }),
      }),
    )
  })

  // ── fetchSummary ──────────────────────────────────────────────────────────

  it('fetchSummary populates summary with net cash', async () => {
    gql.mockResolvedValueOnce({
      cashRegisterSummary: {
        totalCashInCents: 20000,
        totalCashOutCents: 5000,
        netCashCents: 15000,
        pettyCashBalanceCents: 50000,
      },
    })

    await store.fetchSummary('2025-01-01', '2025-01-31')

    expect(store.summary).not.toBeNull()
    expect(store.summary.netCashCents).toBe(15000)
    expect(store.summary.pettyCashBalanceCents).toBe(50000)
  })

  it('fetchSummary clears summary on error', async () => {
    // Arrange — set a previous summary
    store.summary = { netCashCents: 999 }
    gql.mockRejectedValueOnce(new Error('Timeout'))

    await store.fetchSummary('2025-01-01', '2025-01-31')

    expect(store.summary).toBeNull()
    expect(store.error).toBe('Timeout')
  })

  // ── fetchPettyCash ────────────────────────────────────────────────────────

  it('fetchPettyCash populates petty cash fund', async () => {
    gql.mockResolvedValueOnce({
      pettyCashFund: {
        id: 'fund-1',
        balanceCents: 35000,
        replenishmentAmountCents: 50000,
      },
    })

    await store.fetchPettyCash()

    expect(store.pettyCash).not.toBeNull()
    expect(store.pettyCash.balanceCents).toBe(35000)
  })

  it('fetchPettyCash sets error on failure', async () => {
    gql.mockRejectedValueOnce(new Error('DB error'))

    await store.fetchPettyCash()

    expect(store.error).toBe('DB error')
  })

  // ── recordCashOut ─────────────────────────────────────────────────────────

  it('recordCashOut returns the created entry', async () => {
    const entry = { id: 'e1', entryType: 'CASH_OUT', amountCents: 15000 }
    gql.mockResolvedValueOnce({ recordCashOut: entry })

    const result = await store.recordCashOut({
      category: 'EMERGENCY_PURCHASE',
      amountCents: 15000,
    })

    expect(result).toEqual(entry)
    expect(gql).toHaveBeenCalledTimes(1)
  })

  // ── recordCashIn ──────────────────────────────────────────────────────────

  it('recordCashIn returns the created entry', async () => {
    const entry = { id: 'e2', entryType: 'CASH_IN', amountCents: 20000 }
    gql.mockResolvedValueOnce({ recordCashIn: entry })

    const result = await store.recordCashIn({
      amountCents: 20000,
      description: 'Misc income',
    })

    expect(result).toEqual(entry)
  })

  // ── reconcilePettyCash ────────────────────────────────────────────────────

  it('reconcilePettyCash updates local pettyCash state', async () => {
    const fund = { id: 'f1', balanceCents: 100000, replenishmentAmountCents: 100000 }
    gql.mockResolvedValueOnce({ reconcilePettyCash: fund })

    const result = await store.reconcilePettyCash({
      replenishmentAmountCents: 100000,
    })

    expect(result).toEqual(fund)
    expect(store.pettyCash).toEqual(fund)
    expect(store.pettyCash.balanceCents).toBe(100000)
  })
})
