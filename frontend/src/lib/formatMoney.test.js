import { describe, it, expect } from 'vitest'
import { formatMoney } from './formatMoney'

describe('formatMoney', () => {
  it('formats zero cents', () => {
    expect(formatMoney(0)).toBe('₱0.00')
  })

  it('formats positive cents', () => {
    expect(formatMoney(10000)).toBe('₱100.00')
  })

  it('formats cents with decimals', () => {
    expect(formatMoney(12345)).toBe('₱123.45')
  })

  it('formats large amounts with comma separators', () => {
    const result = formatMoney(1234567)
    expect(result).toMatch(/₱12,345\.67/)
  })

  it('returns dash for null', () => {
    expect(formatMoney(null)).toBe('—')
  })

  it('returns dash for undefined', () => {
    expect(formatMoney(undefined)).toBe('—')
  })

  it('formats negative cents', () => {
    const result = formatMoney(-5000)
    expect(result).toContain('50.00')
  })

  it('formats single cent', () => {
    expect(formatMoney(1)).toBe('₱0.01')
  })
})
