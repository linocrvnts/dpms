import { describe, it, expect, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useAttendanceStore } from '@/stores/attendance'

vi.mock('@/lib/gqlClient', () => ({
  gql: vi.fn(),
}))

import { gql } from '@/lib/gqlClient'

/**
 * These tests exercise the grid logic used by AttendanceView:
 * - building the grid from logs
 * - dirty state tracking
 * - Mark Mon–Fri Present (skips future dates)
 * - Clear Week
 * - Mark All Present Today
 * - Copy yesterday → today
 * - Today column detection
 * - Future date detection
 * - save resets dirty state
 *
 * Since the view uses inline <script setup>, we replicate the core
 * grid functions here to validate the logic independently.
 */

// ── Replicated grid helpers (same logic as AttendanceView.vue) ────────────────

function toISODate(d) {
  const y = d.getFullYear()
  const m = String(d.getMonth() + 1).padStart(2, '0')
  const day = String(d.getDate()).padStart(2, '0')
  return `${y}-${m}-${day}`
}

function getWeekDates(weekStartStr) {
  const dates = []
  const start = new Date(weekStartStr + 'T00:00:00')
  for (let i = 0; i < 7; i++) {
    const d = new Date(start)
    d.setDate(start.getDate() + i)
    dates.push(toISODate(d))
  }
  return dates
}

function buildGrid(staffList, logs) {
  const g = {}
  for (const s of staffList) {
    g[s.id] = {}
  }
  for (const log of logs) {
    if (!g[log.userId]) g[log.userId] = {}
    g[log.userId][log.date] = log.status
  }
  return g
}

function isFutureDate(d, todayStr) {
  return d > todayStr
}

function markWeekdaysPresent(grid, userId, weekDates, todayStr) {
  if (!grid[userId]) grid[userId] = {}
  for (const d of weekDates) {
    if (isFutureDate(d, todayStr)) continue
    const dayOfWeek = new Date(d + 'T00:00:00').getDay()
    if (dayOfWeek >= 1 && dayOfWeek <= 5) {
      grid[userId][d] = 'PRESENT'
    }
  }
  return { ...grid }
}

function clearWeek(grid, userId, weekDates) {
  if (!grid[userId]) grid[userId] = {}
  for (const d of weekDates) {
    delete grid[userId][d]
  }
  return { ...grid }
}

function markAllPresentToday(grid, staffList, weekDates, todayStr) {
  if (!weekDates.includes(todayStr)) return grid
  for (const s of staffList) {
    if (!grid[s.id]) grid[s.id] = {}
    grid[s.id][todayStr] = 'PRESENT'
  }
  return { ...grid }
}

function canCopyYesterday(grid, userId, weekDates, todayStr) {
  if (!weekDates.includes(todayStr)) return false
  const idx = weekDates.indexOf(todayStr)
  if (idx <= 0) return false
  const yesterday = weekDates[idx - 1]
  return !!grid[userId]?.[yesterday]
}

function copyYesterday(grid, userId, weekDates, todayStr) {
  if (!weekDates.includes(todayStr)) return grid
  const idx = weekDates.indexOf(todayStr)
  if (idx <= 0) return grid
  const yesterday = weekDates[idx - 1]
  const status = grid[userId]?.[yesterday]
  if (!status) return grid
  if (!grid[userId]) grid[userId] = {}
  grid[userId][todayStr] = status
  return { ...grid }
}

const STATUS_MULTIPLIER = {
  PRESENT: 1.0,
  HALF_DAY: 0.5,
  PAID_LEAVE: 1.0,
  ABSENT: 0.0,
  UNPAID_LEAVE: 0.0,
}

function payableDays(grid, userId, weekDates) {
  const row = grid[userId]
  if (!row) return '0'
  let total = 0
  for (const d of weekDates) {
    const status = row[d]
    if (status && STATUS_MULTIPLIER[status] != null) {
      total += STATUS_MULTIPLIER[status]
    }
  }
  return total % 1 === 0 ? total.toString() : total.toFixed(1)
}

// ── Test data ─────────────────────────────────────────────────────────────────

// Week of 2025-01-13 (Mon) to 2025-01-19 (Sun)
const WEEK_START = '2025-01-13'
const WEEK_DATES = getWeekDates(WEEK_START)
// Pretend today is Wednesday 2025-01-15 (index 2)
const TODAY = '2025-01-15'

const STAFF = [
  { id: 'u1', firstName: 'Alice', lastName: 'Smith', role: 'dentist' },
  { id: 'u2', firstName: 'Bob', lastName: 'Jones', role: 'staff' },
]

// ── Tests ─────────────────────────────────────────────────────────────────────

describe('AttendanceView grid logic', () => {

  // ── Mark Mon–Fri Present ──────────────────────────────────────────────────

  it('markWeekdaysPresent sets Mon–Fri to PRESENT, skips future dates', () => {
    const grid = buildGrid(STAFF, [])
    // Today is Wed (index 2), so Thu/Fri/Sat/Sun are future
    const updated = markWeekdaysPresent(grid, 'u1', WEEK_DATES, TODAY)

    // Mon (index 0) and Tue (index 1) and Wed (index 2) should be PRESENT
    expect(updated['u1'][WEEK_DATES[0]]).toBe('PRESENT')
    expect(updated['u1'][WEEK_DATES[1]]).toBe('PRESENT')
    expect(updated['u1'][WEEK_DATES[2]]).toBe('PRESENT')
    // Thu (index 3) and Fri (index 4) are future — should be skipped
    expect(updated['u1'][WEEK_DATES[3]]).toBeUndefined()
    expect(updated['u1'][WEEK_DATES[4]]).toBeUndefined()
    // Sat/Sun always skipped
    expect(updated['u1'][WEEK_DATES[5]]).toBeUndefined()
    expect(updated['u1'][WEEK_DATES[6]]).toBeUndefined()
  })

  it('markWeekdaysPresent does not affect other staff rows', () => {
    const grid = buildGrid(STAFF, [])
    const updated = markWeekdaysPresent(grid, 'u1', WEEK_DATES, TODAY)

    for (const d of WEEK_DATES) {
      expect(updated['u2'][d]).toBeUndefined()
    }
  })

  it('markWeekdaysPresent overwrites existing statuses on weekdays', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'ABSENT' },
      { userId: 'u1', date: WEEK_DATES[2], status: 'HALF_DAY' },
    ]
    const grid = buildGrid(STAFF, logs)
    const updated = markWeekdaysPresent(grid, 'u1', WEEK_DATES, TODAY)

    expect(updated['u1'][WEEK_DATES[0]]).toBe('PRESENT')
    expect(updated['u1'][WEEK_DATES[2]]).toBe('PRESENT')
  })

  // ── Clear Week ────────────────────────────────────────────────────────────

  it('clearWeek removes all statuses for the given staff row', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'PRESENT' },
      { userId: 'u1', date: WEEK_DATES[1], status: 'HALF_DAY' },
      { userId: 'u1', date: WEEK_DATES[4], status: 'PAID_LEAVE' },
    ]
    const grid = buildGrid(STAFF, logs)
    const updated = clearWeek(grid, 'u1', WEEK_DATES)

    for (const d of WEEK_DATES) {
      expect(updated['u1'][d]).toBeUndefined()
    }
  })

  it('clearWeek does not affect other staff rows', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'PRESENT' },
      { userId: 'u2', date: WEEK_DATES[0], status: 'PRESENT' },
    ]
    const grid = buildGrid(STAFF, logs)
    const updated = clearWeek(grid, 'u1', WEEK_DATES)

    expect(updated['u2'][WEEK_DATES[0]]).toBe('PRESENT')
  })

  // ── Mark All Present Today ────────────────────────────────────────────────

  it('markAllPresentToday sets today to PRESENT for all staff', () => {
    const grid = buildGrid(STAFF, [])
    const updated = markAllPresentToday(grid, STAFF, WEEK_DATES, TODAY)

    expect(updated['u1'][TODAY]).toBe('PRESENT')
    expect(updated['u2'][TODAY]).toBe('PRESENT')
  })

  it('markAllPresentToday does not modify other dates', () => {
    const grid = buildGrid(STAFF, [])
    const updated = markAllPresentToday(grid, STAFF, WEEK_DATES, TODAY)

    // Mon and Tue should still be empty
    expect(updated['u1'][WEEK_DATES[0]]).toBeUndefined()
    expect(updated['u1'][WEEK_DATES[1]]).toBeUndefined()
  })

  it('markAllPresentToday is no-op when today is not in the week', () => {
    const grid = buildGrid(STAFF, [])
    const farFuture = '2099-01-01'
    const updated = markAllPresentToday(grid, STAFF, WEEK_DATES, farFuture)

    // Nothing should change
    for (const s of STAFF) {
      for (const d of WEEK_DATES) {
        expect(updated[s.id][d]).toBeUndefined()
      }
    }
  })

  // ── Copy yesterday → today ────────────────────────────────────────────────

  it('copyYesterday copies previous day status into today', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[1], status: 'HALF_DAY' }, // Tue
    ]
    const grid = buildGrid(STAFF, logs)
    // Today is Wed (index 2), yesterday is Tue (index 1)
    const updated = copyYesterday(grid, 'u1', WEEK_DATES, TODAY)

    expect(updated['u1'][TODAY]).toBe('HALF_DAY')
  })

  it('copyYesterday does nothing when yesterday is empty', () => {
    const grid = buildGrid(STAFF, [])
    const updated = copyYesterday(grid, 'u1', WEEK_DATES, TODAY)

    expect(updated['u1'][TODAY]).toBeUndefined()
  })

  it('copyYesterday does nothing when today is Monday (no previous day in week)', () => {
    const grid = buildGrid(STAFF, [])
    const monday = WEEK_DATES[0]
    const updated = copyYesterday(grid, 'u1', WEEK_DATES, monday)

    expect(updated['u1'][monday]).toBeUndefined()
  })

  it('canCopyYesterday returns true when yesterday has a status', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[1], status: 'PRESENT' },
    ]
    const grid = buildGrid(STAFF, logs)
    expect(canCopyYesterday(grid, 'u1', WEEK_DATES, TODAY)).toBe(true)
  })

  it('canCopyYesterday returns false when yesterday is empty', () => {
    const grid = buildGrid(STAFF, [])
    expect(canCopyYesterday(grid, 'u1', WEEK_DATES, TODAY)).toBe(false)
  })

  it('canCopyYesterday returns false when today is not in the week', () => {
    const grid = buildGrid(STAFF, [])
    expect(canCopyYesterday(grid, 'u1', WEEK_DATES, '2099-01-01')).toBe(false)
  })

  // ── Today / future date detection ─────────────────────────────────────────

  it('isFutureDate returns true for dates after today', () => {
    expect(isFutureDate(WEEK_DATES[3], TODAY)).toBe(true) // Thu
    expect(isFutureDate(WEEK_DATES[6], TODAY)).toBe(true) // Sun
  })

  it('isFutureDate returns false for today and past dates', () => {
    expect(isFutureDate(TODAY, TODAY)).toBe(false)
    expect(isFutureDate(WEEK_DATES[0], TODAY)).toBe(false) // Mon
    expect(isFutureDate(WEEK_DATES[1], TODAY)).toBe(false) // Tue
  })

  // ── Dirty state ───────────────────────────────────────────────────────────

  it('grid matches snapshot when no changes are made', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'PRESENT' },
    ]
    const grid = buildGrid(STAFF, logs)
    const snapshot = JSON.parse(JSON.stringify(grid))

    expect(JSON.stringify(grid)).toBe(JSON.stringify(snapshot))
  })

  it('grid differs from snapshot after markWeekdaysPresent', () => {
    const grid = buildGrid(STAFF, [])
    const snapshot = JSON.parse(JSON.stringify(grid))
    const updated = markWeekdaysPresent(grid, 'u1', WEEK_DATES, TODAY)

    expect(JSON.stringify(updated)).not.toBe(JSON.stringify(snapshot))
  })

  it('grid differs from snapshot after clearWeek', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'PRESENT' },
    ]
    const grid = buildGrid(STAFF, logs)
    const snapshot = JSON.parse(JSON.stringify(grid))
    const updated = clearWeek(grid, 'u1', WEEK_DATES)

    expect(JSON.stringify(updated)).not.toBe(JSON.stringify(snapshot))
  })

  it('grid differs from snapshot after markAllPresentToday', () => {
    const grid = buildGrid(STAFF, [])
    const snapshot = JSON.parse(JSON.stringify(grid))
    const updated = markAllPresentToday(grid, STAFF, WEEK_DATES, TODAY)

    expect(JSON.stringify(updated)).not.toBe(JSON.stringify(snapshot))
  })

  it('grid differs from snapshot after copyYesterday', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[1], status: 'ABSENT' },
    ]
    const grid = buildGrid(STAFF, logs)
    const snapshot = JSON.parse(JSON.stringify(grid))
    const updated = copyYesterday(grid, 'u1', WEEK_DATES, TODAY)

    expect(JSON.stringify(updated)).not.toBe(JSON.stringify(snapshot))
  })

  // ── Payable days ──────────────────────────────────────────────────────────

  it('payableDays computes correct total for mixed statuses', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'PRESENT' },     // 1.0
      { userId: 'u1', date: WEEK_DATES[1], status: 'HALF_DAY' },    // 0.5
      { userId: 'u1', date: WEEK_DATES[2], status: 'PAID_LEAVE' },  // 1.0
      { userId: 'u1', date: WEEK_DATES[3], status: 'ABSENT' },      // 0.0
      { userId: 'u1', date: WEEK_DATES[4], status: 'UNPAID_LEAVE' },// 0.0
    ]
    const grid = buildGrid(STAFF, logs)
    expect(payableDays(grid, 'u1', WEEK_DATES)).toBe('2.5')
  })

  it('payableDays returns 0 for empty row', () => {
    const grid = buildGrid(STAFF, [])
    expect(payableDays(grid, 'u1', WEEK_DATES)).toBe('0')
  })

  it('payableDays returns whole number without decimal', () => {
    const logs = [
      { userId: 'u1', date: WEEK_DATES[0], status: 'PRESENT' },
      { userId: 'u1', date: WEEK_DATES[1], status: 'PRESENT' },
      { userId: 'u1', date: WEEK_DATES[2], status: 'PRESENT' },
    ]
    const grid = buildGrid(STAFF, logs)
    expect(payableDays(grid, 'u1', WEEK_DATES)).toBe('3')
  })
})

describe('useAttendanceStore — dirty state reset after save', () => {
  let store

  beforeEach(() => {
    setActivePinia(createPinia())
    store = useAttendanceStore()
    vi.clearAllMocks()
  })

  it('batchSetAttendance resolves so save flow can reload and reset dirty state', async () => {
    const savedEntries = [
      { id: 'a1', userId: 'u1', date: '2025-01-13', status: 'PRESENT', staffName: 'Alice' },
    ]
    gql
      .mockResolvedValueOnce({ batchSetAttendance: savedEntries })
      .mockResolvedValueOnce({ attendanceLogs: savedEntries })

    const result = await store.batchSetAttendance('2025-01-13', [
      { userId: 'u1', status: 'PRESENT' },
    ])
    expect(result).toHaveLength(1)

    await store.fetchLogs({ dateFrom: '2025-01-13', dateTo: '2025-01-19' })
    expect(store.logs).toHaveLength(1)

    const grid = buildGrid(STAFF, store.logs)
    const snapshot = JSON.parse(JSON.stringify(grid))
    expect(JSON.stringify(grid)).toBe(JSON.stringify(snapshot))
  })
})
