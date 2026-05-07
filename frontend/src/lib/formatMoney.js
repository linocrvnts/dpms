/**
 * Format cents to Philippine peso display string.
 * Used across all views for consistent money display.
 *
 * @param {number|null|undefined} cents
 * @returns {string} e.g. "₱1,234.56" or "—" for null
 */
export function formatMoney(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })
}
