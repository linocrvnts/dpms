import { describe, it, expect, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useAttendanceStore } from './attendance'

vi.mock('@/lib/gqlClient', () => ({
  gql: vi.fn(),
}))

import { gql } from '@/lib/gqlClient'

describe('useAttendanceStore', () => {
  let store

  beforeEach(() => {
    setActivePinia(createPinia())
    store = useAttendanceStore()
    vi.clearAllMocks()
  })

  // ── fetchLogs ─────────────────────────────────────────────────────────────

  it('fetchLogs populates logs', async () => {
    gql.mockResolvedValueOnce({
      attendanceLogs: [
        { id: '1', userId: 'u1', date: '2025-01-15', status: 'PRESENT', staffName: 'Doc Smith' },
        { id: '2', userId: 'u2', date: '2025-01-15', status: 'HALF_DAY', staffName: 'Ana Cruz' },
      ],
    })

    await store.fetchLogs({ dateFrom: '2025-01-15', dateTo: '2025-01-15' })

    expect(store.logs).toHaveLength(2)
    expect(store.logs[0].status).toBe('PRESENT')
    expect(store.logs[1].staffName).toBe('Ana Cruz')
    expect(store.loading).toBe(false)
    expect(store.error).toBe('')
  })

  it('fetchLogs sets loading during call', async () => {
    let resolveGql
    gql.mockReturnValueOnce(new Promise(r => { resolveGql = r }))

    const promise = store.fetchLogs()
    expect(store.loading).toBe(true)

    resolveGql({ attendanceLogs: [] })
    await promise

    expect(store.loading).toBe(false)
  })

  it('fetchLogs sets error on failure', async () => {
    gql.mockRejectedValueOnce(new Error('Server down'))

    await store.fetchLogs()

    expect(store.error).toBe('Server down')
    expect(store.loading).toBe(false)
    expect(store.logs).toHaveLength(0)
  })

  // ── fetchRates ────────────────────────────────────────────────────────────

  it('fetchRates populates rates', async () => {
    gql.mockResolvedValueOnce({
      staffDailyRates: [
        { id: 'r1', userId: 'u1', dailyRateCents: 50000, effectiveFrom: '2025-01-01', effectiveTo: null },
      ],
    })

    await store.fetchRates()

    expect(store.rates).toHaveLength(1)
    expect(store.rates[0].dailyRateCents).toBe(50000)
    expect(store.rates[0].effectiveTo).toBeNull()
  })

  it('fetchRates filters by userId', async () => {
    gql.mockResolvedValueOnce({ staffDailyRates: [] })

    await store.fetchRates('user-123')

    expect(gql).toHaveBeenCalledWith(
      expect.any(String),
      { userId: 'user-123' },
    )
  })

  it('fetchRates sets error on failure', async () => {
    gql.mockRejectedValueOnce(new Error('Forbidden'))

    await store.fetchRates()

    expect(store.error).toBe('Forbidden')
  })

  // ── setAttendance ─────────────────────────────────────────────────────────

  it('setAttendance returns the created entry', async () => {
    const entry = { id: 'a1', userId: 'u1', date: '2025-01-15', status: 'PRESENT' }
    gql.mockResolvedValueOnce({ setAttendance: entry })

    const result = await store.setAttendance({
      userId: 'u1',
      date: '2025-01-15',
      status: 'PRESENT',
    })

    expect(result).toEqual(entry)
  })

  // ── batchSetAttendance ────────────────────────────────────────────────────

  it('batchSetAttendance returns all entries', async () => {
    const entries = [
      { id: 'a1', userId: 'u1', status: 'PRESENT' },
      { id: 'a2', userId: 'u2', status: 'ABSENT' },
    ]
    gql.mockResolvedValueOnce({ batchSetAttendance: entries })

    const result = await store.batchSetAttendance('2025-01-20', [
      { userId: 'u1', status: 'PRESENT' },
      { userId: 'u2', status: 'ABSENT' },
    ])

    expect(result).toHaveLength(2)
    expect(result[0].status).toBe('PRESENT')
    expect(result[1].status).toBe('ABSENT')
  })

  it('batchSetAttendance passes date and entries to gql', async () => {
    gql.mockResolvedValueOnce({ batchSetAttendance: [] })

    await store.batchSetAttendance('2025-01-20', [
      { userId: 'u1', status: 'HALF_DAY' },
    ])

    expect(gql).toHaveBeenCalledWith(
      expect.any(String),
      {
        date: '2025-01-20',
        entries: [{ userId: 'u1', status: 'HALF_DAY' }],
      },
    )
  })

  // ── setDailyRate ──────────────────────────────────────────────────────────

  it('setDailyRate returns the rate and refreshes rates list', async () => {
    const rate = { id: 'r1', userId: 'u1', dailyRateCents: 60000 }
    gql
      .mockResolvedValueOnce({ setStaffDailyRate: rate })       // setDailyRate call
      .mockResolvedValueOnce({ staffDailyRates: [rate] })       // fetchRates re-fetch

    const result = await store.setDailyRate({
      userId: 'u1',
      dailyRateCents: 60000,
      effectiveFrom: '2025-06-01',
    })

    // Assert — returns the new rate
    expect(result).toEqual(rate)

    // Assert — fetchRates was called (2 gql calls total)
    expect(gql).toHaveBeenCalledTimes(2)

    // Assert — rates list refreshed
    expect(store.rates).toHaveLength(1)
    expect(store.rates[0].dailyRateCents).toBe(60000)
  })
})
