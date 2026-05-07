/**
 * Maps raw duplicate-match reason tokens from the backend
 * to user-friendly badge labels.
 */

const REASON_LABELS = {
  name_match:      'Same Name',
  last_name_match: 'Same Last Name',
  dob_match:       'Same DOB',
  phone_match:     'Same Phone',
  email_match:     'Same Email',
  address_match:   'Same Address',
  guardian_match:   'Same Guardian',
  branch_match:    'Same Branch',
}

/**
 * Convert a raw snake_case token to Title Case.
 * Strips a trailing "_match" if present, then title-cases each word.
 * Example: "legacy_patient_id" → "Legacy Patient Id"
 */
function fallbackLabel(token) {
  const base = token.endsWith('_match') ? token.slice(0, -6) : token
  return 'Same ' + base
    .split('_')
    .map(w => w.charAt(0).toUpperCase() + w.slice(1))
    .join(' ')
}

/**
 * Parse a comma-separated reason string into an array of badge labels.
 * Returns an empty array when the input is null/undefined/empty.
 *
 * @param {string|null|undefined} raw  e.g. "name_match, dob_match"
 * @returns {string[]}                 e.g. ["Same Name", "Same DOB"]
 */
export function parseReasons(raw) {
  if (!raw) return []
  return raw
    .split(',')
    .map(r => r.trim())
    .filter(Boolean)
    .map(r => REASON_LABELS[r] ?? fallbackLabel(r))
}
