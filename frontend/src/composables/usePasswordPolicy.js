/**
 * Shared password policy — single source of truth for all password forms.
 *
 * Used by: ResetPasswordView, AcceptInviteView, SettingsView (Change Password)
 *
 * Must stay aligned with the backend validation in
 * backend/src/domains/auth/mutation.rs → validate_password()
 */

import { computed } from 'vue'

// ── Policy constants ──────────────────────────────────────────────────────────

export const PASSWORD_MIN_LENGTH = 12
export const PASSWORD_MAX_LENGTH = 128
export const PASSWORD_PLACEHOLDER = `At least ${PASSWORD_MIN_LENGTH} characters`

// ── Composable ────────────────────────────────────────────────────────────────

/**
 * @param {import('vue').Ref<string>|import('vue').ComputedRef<string>} passwordRef
 *   A ref or computed that returns the current password string.
 * @returns Reactive password strength helpers.
 */
export function usePasswordStrength(passwordRef) {
  const strength = computed(() => {
    const p = typeof passwordRef.value === 'string' ? passwordRef.value : ''
    if (!p) return 0
    let score = 0
    if (p.length >= PASSWORD_MIN_LENGTH) score++
    if (/[A-Z]/.test(p))                score++
    if (/[0-9]/.test(p))                score++
    if (/[^A-Za-z0-9]/.test(p))         score++
    return score
  })

  const strengthLabel = computed(() =>
    ['', 'Weak', 'Fair', 'Good', 'Strong'][strength.value] ?? ''
  )

  const strengthColor = computed(() =>
    ['', 'danger', 'warning', 'info', 'success'][strength.value] ?? 'secondary'
  )

  function strengthBarColor(bar) {
    if (strength.value < bar) return ''
    return `bg-${strengthColor.value}`
  }

  function strengthBarWidth(bar) {
    return strength.value >= bar ? '100%' : '0%'
  }

  return { strength, strengthLabel, strengthColor, strengthBarColor, strengthBarWidth }
}

/**
 * Validate a password against the shared policy.
 * Returns an error message string, or '' if valid.
 *
 * @param {string} password
 * @returns {string} Error message or empty string.
 */
export function validatePassword(password) {
  if (password.length < PASSWORD_MIN_LENGTH) {
    return `Password must be at least ${PASSWORD_MIN_LENGTH} characters.`
  }
  if (password.length > PASSWORD_MAX_LENGTH) {
    return `Password must not exceed ${PASSWORD_MAX_LENGTH} characters.`
  }
  return ''
}

/**
 * Check whether a password meets the minimum requirements for form submission.
 *
 * @param {string} password
 * @returns {boolean}
 */
export function isPasswordValid(password) {
  return password.length >= PASSWORD_MIN_LENGTH && password.length <= PASSWORD_MAX_LENGTH
}
