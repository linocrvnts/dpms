/**
 * authStorage.js
 *
 * Abstracts token and user-profile persistence so the auth store
 * doesn't need to know which mode is active.
 *
 * Modes (set via VITE_AUTH_MODE in .env files):
 *
 *   "local"  (development)
 *     - JWT stored in localStorage under 'gc_token'
 *     - User profile stored in localStorage under 'gc_user'
 *     - Token sent as Authorization: Bearer <token> header
 *
 *   "cookie" (production — S3 → CloudFront)
 *     - JWT stored in an HttpOnly cookie set by the backend
 *     - JavaScript never touches the token at all
 *     - User profile stored in sessionStorage (cleared on tab close)
 *     - Browser attaches the cookie automatically on every request
 *     - No Authorization header needed
 */

const MODE = import.meta.env.VITE_AUTH_MODE ?? 'local'

export const isCookieMode = MODE === 'cookie'

// ── Token ─────────────────────────────────────────────────────────────────────
// In cookie mode the token is HttpOnly — JS never reads or writes it.
// The backend sets it via Set-Cookie on login and clears it on logout.

export function saveToken(token) {
  if (isCookieMode) return   // backend handles this
  localStorage.setItem('gc_token', token)
}

export function getToken() {
  if (isCookieMode) return null   // never accessible from JS
  return localStorage.getItem('gc_token')
}

export function clearToken() {
  if (isCookieMode) return   // backend clears the cookie via Set-Cookie: Max-Age=0
  localStorage.removeItem('gc_token')
}

// ── User profile ──────────────────────────────────────────────────────────────
// The user object (name, role, etc.) is safe to store in JS — it contains
// no secrets. In cookie mode we use sessionStorage so it clears on tab close,
// matching the cookie's session-like security posture.

const profileStorage = isCookieMode ? sessionStorage : localStorage

export function saveUser(user) {
  profileStorage.setItem('gc_user', JSON.stringify(user))
}

export function loadUser() {
  try {
    return JSON.parse(profileStorage.getItem('gc_user') || 'null')
  } catch {
    return null
  }
}

export function clearUser() {
  profileStorage.removeItem('gc_user')
}

// ── Authorization header ──────────────────────────────────────────────────────
// Returns the headers object to merge into every API request.
// In cookie mode: empty — the browser sends the cookie automatically.
// In local mode: the Authorization header with the stored token.

export function authHeaders() {
  if (isCookieMode) return {}
  const token = getToken()
  return token ? { Authorization: `Bearer ${token}` } : {}
}
