
import { describe, it, expect } from 'vitest'
import { usePhoneInput } from './usePhoneInput'

describe('usePhoneInput', () => {
  it('formats a full +63 number to local display', () => {
    const { rawValue, payload } = usePhoneInput('+639001234567')
    expect(rawValue.value).toBe('0900 123 4567')
    expect(payload.value).toBe('09001234567')
  })

  it('formats a local 09XX number', () => {
    const { rawValue, payload } = usePhoneInput('09001234567')
    expect(rawValue.value).toBe('0900 123 4567')
    expect(payload.value).toBe('09001234567')
  })

  it('formats a pre-formatted +63 number to local display', () => {
    const { rawValue } = usePhoneInput('+63 900 123 4567')
    expect(rawValue.value).toBe('0900 123 4567')
  })

  it('returns empty for empty input', () => {
    const { rawValue, payload } = usePhoneInput('')
    expect(rawValue.value).toBe('')
    expect(payload.value).toBe('')
  })

  it('returns empty for undefined input', () => {
    const { rawValue, payload } = usePhoneInput()
    expect(rawValue.value).toBe('')
    expect(payload.value).toBe('')
  })

  it('handles partial input', () => {
    const { rawValue } = usePhoneInput('+63900')
    expect(rawValue.value).toBe('0900')
  })

  it('payload is just digits without spaces', () => {
    const { payload } = usePhoneInput('0900 123 4567')
    expect(payload.value).toBe('09001234567')
  })

  it('handles partial local number', () => {
    const { rawValue, payload } = usePhoneInput('0917')
    expect(rawValue.value).toBe('0917')
    expect(payload.value).toBe('0917')
  })

  it('formats number without country code prefix 63', () => {
    const { rawValue, payload } = usePhoneInput('639171234567')
    expect(rawValue.value).toBe('0917 123 4567')
    expect(payload.value).toBe('09171234567')
  })
})
