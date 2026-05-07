import { describe, it, expect } from 'vitest'
import { parseReasons } from './matchReasons'

describe('parseReasons', () => {
  it('maps "name_match" to "Same Name"', () => {
    expect(parseReasons('name_match')).toEqual(['Same Name'])
  })

  it('maps "dob_match" to "Same DOB"', () => {
    expect(parseReasons('dob_match')).toEqual(['Same DOB'])
  })

  it('handles comma-separated reasons', () => {
    expect(parseReasons('name_match, dob_match, phone_match')).toEqual([
      'Same Name',
      'Same DOB',
      'Same Phone',
    ])
  })

  it('returns empty array for null/undefined/empty', () => {
    expect(parseReasons(null)).toEqual([])
    expect(parseReasons(undefined)).toEqual([])
    expect(parseReasons('')).toEqual([])
  })

  it('falls back gracefully for unknown reasons', () => {
    expect(parseReasons('legacy_patient_id')).toEqual(['Same Legacy Patient Id'])
  })

  it('strips _match suffix in fallback', () => {
    expect(parseReasons('guardian_match')).toEqual(['Same Guardian'])
  })
})
