/**
 * usePatientAssets.js
 *
 * Manages CloudFront signed cookies for patient asset access.
 *
 * Flow:
 *   1. Frontend calls POST /auth/patient-assets-cookies
 *   2. Backend (patient-assets Lambda) validates JWT, generates CloudFront signed cookies
 *   3. Backend sets cookies via Set-Cookie headers (HttpOnly, Secure, SameSite=None)
 *   4. Browser automatically sends cookies on requests to patient-assets domain
 *   5. Patient photo <img> tags load via stable CloudFront URLs
 *
 * Cookie lifecycle:
 *   - Cookies expire after PATIENT_ASSETS_COOKIE_TTL_SECONDS (default 15 min)
 *   - On 403 from patient asset images, cookies are re-issued once
 *   - No infinite retry — falls back to initials after one retry
 *
 * Local dev:
 *   The patient-assets-cookies endpoint only exists on the dedicated Lambda
 *   (not on the local dev server). In local dev, this composable detects the
 *   missing endpoint and disables itself — patient photos fall back to initials.
 */
import { ref } from 'vue'
import { authHeaders } from '@/lib/authStorage'
import { log } from '@/lib/logger'

const API_URL = import.meta.env.VITE_API_URL || ''

/** Whether cookies have been issued in this session. */
const cookiesIssued = ref(false)

/** Whether a cookie request is currently in flight. */
const issuing = ref(false)

/** Timestamp when cookies were last issued (ms). */
let lastIssuedAt = 0

/** Cookie TTL from the server response (seconds). */
let cookieTtlSecs = 900

/** Whether the patient assets CDN is enabled (false in local dev without config). */
const cdnEnabled = ref(true)

/**
 * Detect local development — the patient-assets-cookies endpoint is only
 * served by the dedicated Lambda, not the local Axum dev server.
 */
const isLocalDev = API_URL.includes('localhost') || API_URL.includes('127.0.0.1')

/**
 * Issue CloudFront signed cookies for patient assets.
 *
 * Safe to call multiple times — deduplicates concurrent requests and
 * skips re-issuance if cookies are still fresh (within 80% of TTL).
 *
 * @param {object} options
 * @param {boolean} options.force - Force re-issuance even if cookies are fresh
 * @returns {Promise<boolean>} true if cookies were issued (or already fresh)
 */
async function issuePatientAssetCookies({ force = false } = {}) {
  // Local dev: endpoint doesn't exist on the local server — skip entirely
  if (isLocalDev) {
    cdnEnabled.value = false
    return false
  }

  // Skip if already issuing (deduplicate concurrent calls)
  if (issuing.value) return cookiesIssued.value

  // Skip if cookies are still fresh (within 80% of TTL)
  if (!force && cookiesIssued.value) {
    const elapsed = Date.now() - lastIssuedAt
    const freshWindow = cookieTtlSecs * 0.8 * 1000
    if (elapsed < freshWindow) return true
  }

  issuing.value = true
  try {
    const res = await fetch(`${API_URL}/auth/patient-assets-cookies`, {
      method: 'POST',
      credentials: 'include', // Required for cross-subdomain Set-Cookie acceptance
      headers: {
        'Content-Type': 'application/json',
        ...authHeaders(),
      },
    })

    if (!res.ok) {
      log('warn', 'patientAssets.cookieFailed', { status: res.status })
      return false
    }

    const data = await res.json()

    if (data.expiresIn) {
      cookieTtlSecs = data.expiresIn
    }

    cookiesIssued.value = true
    lastIssuedAt = Date.now()
    return true
  } catch (e) {
    log('error', 'patientAssets.cookieError', { message: e.message })
    return false
  } finally {
    issuing.value = false
  }
}

/**
 * Handle a 403 error on a patient asset image.
 * Re-issues cookies once, then gives up.
 *
 * @returns {Promise<boolean>} true if cookies were re-issued (caller should retry image load)
 */
async function handleAsset403() {
  if (isLocalDev) return false

  // Only retry once — if cookies were already issued recently, don't loop
  const elapsed = Date.now() - lastIssuedAt
  if (elapsed < 5000) {
    // Cookies were just issued < 5s ago — likely a real 403, not expired cookies
    return false
  }

  return issuePatientAssetCookies({ force: true })
}

export function usePatientAssets() {
  return {
    cookiesIssued,
    issuing,
    cdnEnabled,
    issuePatientAssetCookies,
    handleAsset403,
  }
}
