/**
 * Format a Philippine phone number for display.
 * Returns "0900 123 4567" format, or "—" for null/empty.
 *
 * @param {string|null|undefined} phone - Raw phone from the database (e.g. "+639001234567", "09001234567")
 * @returns {string}
 */
export function formatPhone(phone) {
  if (!phone) return '—'

  let digits = phone.replace(/[^\d+]/g, '')

  // +639XXXXXXXXX → 09XXXXXXXXX
  if (digits.startsWith('+63')) {
    digits = '0' + digits.slice(3)
  }
  // 639XXXXXXXXX (without +) → 09XXXXXXXXX
  if (digits.startsWith('63') && digits.length >= 12) {
    digits = '0' + digits.slice(2)
  }

  // Must start with 09
  if (!digits.startsWith('09')) return phone

  // Cap at 11 digits
  digits = digits.slice(0, 11)

  // Build formatted string: 09XX XXX XXXX
  let result = digits.slice(0, 4)
  if (digits.length > 4) result += ' ' + digits.slice(4, 7)
  if (digits.length > 7) result += ' ' + digits.slice(7, 11)

  return result
}
