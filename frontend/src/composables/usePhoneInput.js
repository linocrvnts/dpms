/**
 * usePhoneInput.js
 *
 * Formats a Philippine mobile number as the user types:
 *   +63 900 000 0000
 *
 * Rules derived from the placeholder VITE_PHONE_PLACEHOLDER=+63 900 000 0000:
 *   +63 [3 digits] [3 digits] [4 digits]
 *
 * rawValue  — the formatted string shown in the input (with spaces)
 * payload   — digits-only string sent to the API (e.g. "+63900000000")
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
 * Format a raw digit string into +63 XXX XXX XXXX.
 * Accepts input with or without the country code.
 */
function format(raw) {
  // Normalise: strip non-digits except leading +
  let digits = digitsOnly(raw)

  // If user typed a local 09XX number, convert to +63
  if (digits.startsWith('09')) {
    digits = '+63' + digits.slice(1)
  }
  // If user typed just the number without country code
  if (/^\d{10}$/.test(digits)) {
    digits = '+63' + digits
  }

  // Must start with +63
  if (!digits.startsWith('+63')) return raw

  const local = digits.slice(3) // digits after +63

  // Build formatted string progressively
  let result = '+63'
  if (local.length > 0) result += ' ' + local.slice(0, 3)
  if (local.length > 3) result += ' ' + local.slice(3, 6)
  if (local.length > 6) result += ' ' + local.slice(6, 10)

  return result
}

/**
 * Strip all spaces — the clean value sent to the API.
 * e.g. "+63 900 000 0000" → "+63900000000"
 */
function toPayload(formatted) {
  return formatted.replace(/\s/g, '')
}

export function usePhoneInput(initial = '') {
  const rawValue = ref(initial ? format(initial) : '')

  function onInput(event) {
    const cursor = event.target.selectionStart
    const prev   = rawValue.value
    const next   = format(event.target.value)
    rawValue.value = next

    // Restore cursor position after Vue re-renders the input value
    // Adjust for any characters added/removed by formatting
    const diff = next.length - prev.length
    requestAnimationFrame(() => {
      const pos = Math.max(0, cursor + diff)
      event.target.setSelectionRange(pos, pos)
    })
  }

  const payload = computed(() => toPayload(rawValue.value))

  return { rawValue, payload, onInput }
}
