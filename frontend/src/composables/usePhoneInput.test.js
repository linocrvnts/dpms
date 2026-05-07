import { describe, it, expect } from 'vitest'
import { usePhoneInput } from './usePhoneInput'

describe('usePhoneInput', () => {
  it('formats a full +63 number', () => {
    const { rawValue, payload } = usePhoneInput('+639001234567')
    expect(rawValue.value).toBe('+63 900 123 4567')
    expect(payload.value).toBe('+639001234567')
  })

  it('formats a local 09XX number', () => {
    const { rawValue, payload } = usePhoneInput('09001234567')
    expect(rawValue.value).toBe('+63 900 123 4567')
    expect(payload.value).toBe('+639001234567')
  })

  it('formats a pre-formatted number', () => {
    const { rawValue } = usePhoneInput('+63 900 123 4567')
    expect(rawValue.value).toBe('+63 900 123 4567')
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
    expect(rawValue.value).toBe('+63 900')
  })

  it('strips spaces from payload', () => {
    const { payload } = usePhoneInput('+63 900 123 4567')
    expect(payload.value).toBe('+639001234567')
  })
})
