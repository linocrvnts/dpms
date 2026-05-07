
/**
 * usePhoneInput.js
 *
 * Formats a Philippine mobile number as the user types:
 *   09XX XXX XXXX
 *
 * Display format: 0[3 digits] [3 digits] [4 digits]  (11 digits total)
 * Payload (API):  +639XXXXXXXXX  (E.164 format)
 *
 * rawValue  — the formatted string shown in the input (with spaces)
 * payload   — E.164 string sent to the API (e.g. "+639001234567")
 *
 * Usage:
 *   const { rawValue, payload, onInput } = usePhoneInput(initialValue)
 *   <input :value="rawValue" @input="onInput" />
 *   // send payload to API
 */
import { ref, computed } from 'vue'

/**
 * Strip everything except digits and a leading +.
 */
function digitsOnly(str) {
  return str.replace(/[^\d+]/g, '')
}

/**
 * Normalise any input into a local 11-digit string starting with 0.
 * Returns null if the input can't be normalised.
 */
function normalise(raw) {
  let digits = digitsOnly(raw)

  // +639XXXXXXXXX → 09XXXXXXXXX
  if (digits.startsWith('+63')) {
    digits = '0' + digits.slice(3)
  }
  // 639XXXXXXXXX (without +) → 09XXXXXXXXX
  if (digits.startsWith('63') && digits.length >= 12) {
    digits = '0' + digits.slice(2)
  }

  // Must start with 09
  if (!digits.startsWith('09')) return null

  // Cap at 11 digits
  return digits.slice(0, 11)
}

/**
 * Format a raw input into 09XX XXX XXXX.
 */
function format(raw) {
  const digits = normalise(raw)
  if (!digits) return raw

  // Build formatted string progressively
  let result = digits.slice(0, 4)
  if (digits.length > 4) result += ' ' + digits.slice(4, 7)
  if (digits.length > 7) result += ' ' + digits.slice(7, 11)

  return result
}

/**
 * Convert the display value to the stored payload.
 * e.g. "0900 123 4567" → "09001234567"
 */
function toPayload(formatted) {
  return formatted.replace(/\s/g, '')
}

export function usePhoneInput(initial = '') {
  const rawValue = ref(initial ? format(initial) : '')

  function onInput(event) {
    const cursor = event.target.selectionStart
    const raw    = event.target.value
    const next   = format(raw)
    rawValue.value = next

    // Count how many digits are to the left of the cursor in the raw input
    const digitsBeforeCursor = raw.slice(0, cursor).replace(/\D/g, '').length

    // Find the position in the formatted string that has the same number
    // of digits to its left — this keeps the cursor stable on deletion
    let newPos = 0
    let counted = 0
    for (let i = 0; i < next.length; i++) {
      if (/\d/.test(next[i])) counted++
      if (counted === digitsBeforeCursor) { newPos = i + 1; break }
    }
    // If we didn't reach enough digits, place cursor at end
    if (counted < digitsBeforeCursor) newPos = next.length

    requestAnimationFrame(() => {
      event.target.setSelectionRange(newPos, newPos)
    })
  }

  /** Set value programmatically (e.g. from DB) — applies formatting. */
  function setValue(raw) {
    rawValue.value = raw ? format(raw) : ''
  }

  const payload = computed(() => toPayload(rawValue.value))

  return { rawValue, payload, onInput, setValue }
}
