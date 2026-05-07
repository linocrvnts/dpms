/**
 * useWizardDraft.js
 *
 * Lightweight draft persistence for multi-step wizard forms.
 * Uses sessionStorage (cleared on tab close) to prevent data loss
 * during accidental navigation or browser refresh.
 *
 * Design decisions:
 * - sessionStorage over localStorage: drafts are session-scoped,
 *   not shared across tabs, and auto-clear on tab close.
 * - Debounced saves: avoids thrashing storage on every keystroke.
 * - Staleness check: drafts older than 24h are discarded.
 * - Signature data is excluded from drafts (too large for storage,
 *   and signatures should be re-captured for legal validity).
 */
import { watch, onUnmounted } from 'vue'
import { log } from '@/lib/logger'

const DRAFT_KEY = 'patient-wizard-draft'
const STALE_MS  = 24 * 60 * 60 * 1000 // 24 hours

/**
 * Serialize wizard state into a storable snapshot.
 * Excludes signature data (base64 images are too large and
 * legally should be re-captured in a fresh session).
 * Privacy consent selections (checkboxes, purpose IDs) ARE persisted
 * since they are lightweight and don't require re-capture.
 */
function buildSnapshot(form, mh, dh, chart, chartNotes, phoneInputs, stepFlags, consentState) {
  // Strip signatureData from mh to keep draft small
  const mhClean = { ...mh }
  delete mhClean.signatureData

  return {
    version: 2,
    savedAt: Date.now(),
    form: { ...form },
    phones: {
      phone:       phoneInputs.phone?.rawValue?.value ?? '',
      officePhone: phoneInputs.officePhone?.rawValue?.value ?? '',
      ecPhone:     phoneInputs.ecPhone?.rawValue?.value ?? '',
      refPhone:    phoneInputs.refPhone?.rawValue?.value ?? '',
    },
    mh: mhClean,
    dh: { ...dh },
    chart: JSON.parse(JSON.stringify(chart)),
    chartNotes: chartNotes.value ?? '',
    stepFlags: { ...stepFlags },
    // Privacy consent (lightweight checkbox/ID data — no signatures)
    privacyConsent: consentState?.privacyConsentData?.value ?? null,
  }
}

/**
 * Check if a draft exists and is not stale.
 */
export function hasDraft() {
  try {
    const raw = sessionStorage.getItem(DRAFT_KEY)
    if (!raw) return false
    const draft = JSON.parse(raw)
    if (Date.now() - draft.savedAt > STALE_MS) {
      sessionStorage.removeItem(DRAFT_KEY)
      log('info', 'draft.stale_discarded', { ageMs: Date.now() - draft.savedAt })
      return false
    }
    return true
  } catch {
    return false
  }
}

/**
 * Read the stored draft. Returns null if missing or stale.
 */
export function readDraft() {
  try {
    const raw = sessionStorage.getItem(DRAFT_KEY)
    if (!raw) return null
    const draft = JSON.parse(raw)
    if (Date.now() - draft.savedAt > STALE_MS) {
      sessionStorage.removeItem(DRAFT_KEY)
      return null
    }
    return draft
  } catch {
    sessionStorage.removeItem(DRAFT_KEY)
    return null
  }
}

/**
 * Clear the stored draft. Call after successful save.
 */
export function clearDraft() {
  try { sessionStorage.removeItem(DRAFT_KEY) } catch {}
}

/**
 * Restore a draft snapshot into the reactive form state.
 */
export function restoreDraft(draft, form, mh, dh, chart, chartNotes, phoneInputs) {
  if (!draft) return

  // Restore form fields
  if (draft.form) {
    Object.keys(draft.form).forEach(k => {
      if (k in form) form[k] = draft.form[k]
    })
  }

  // Restore phone inputs
  if (draft.phones) {
    if (phoneInputs.phone)       phoneInputs.phone.rawValue.value       = draft.phones.phone ?? ''
    if (phoneInputs.officePhone) phoneInputs.officePhone.rawValue.value = draft.phones.officePhone ?? ''
    if (phoneInputs.ecPhone)     phoneInputs.ecPhone.rawValue.value     = draft.phones.ecPhone ?? ''
    if (phoneInputs.refPhone)    phoneInputs.refPhone.rawValue.value    = draft.phones.refPhone ?? ''
  }

  // Restore medical history (without signatureData)
  if (draft.mh) {
    Object.keys(draft.mh).forEach(k => {
      if (k in mh && k !== 'signatureData') mh[k] = draft.mh[k]
    })
  }

  // Restore dental history
  if (draft.dh) {
    Object.keys(draft.dh).forEach(k => {
      if (k in dh) dh[k] = draft.dh[k]
    })
  }

  // Restore dental chart
  if (draft.chart) {
    Object.keys(chart).forEach(k => delete chart[k])
    Object.assign(chart, draft.chart)
  }

  // Restore chart notes
  if (draft.chartNotes != null) {
    chartNotes.value = draft.chartNotes
  }

  return {
    stepFlags: draft.stepFlags ?? null,
    privacyConsent: draft.privacyConsent ?? null,
  }
}

/**
 * Start auto-saving drafts on state changes.
 * Returns a cleanup function (also auto-cleaned on unmount).
 *
 * @param {Object} form - reactive patient form
 * @param {Object} mh - reactive medical history
 * @param {Object} dh - reactive dental history
 * @param {Object} chart - reactive dental chart
 * @param {import('vue').Ref} chartNotes - chart notes ref
 * @param {Object} phoneInputs - { phone, officePhone, ecPhone, refPhone }
 * @param {Function} getStepFlags - returns { step, step1Done, mhFilled, dhFilled, consentFilled, chartFilled }
 * @param {Object} [consentState] - { privacyConsentData: Ref } optional consent refs to persist
 */
export function useWizardDraft(form, mh, dh, chart, chartNotes, phoneInputs, getStepFlags, consentState) {
  let timer = null

  function saveDraft() {
    try {
      const snapshot = buildSnapshot(form, mh, dh, chart, chartNotes, phoneInputs, getStepFlags(), consentState)
      sessionStorage.setItem(DRAFT_KEY, JSON.stringify(snapshot))
      log('debug', 'draft.saved', { step: snapshot.stepFlags?.step })
    } catch {
      // Storage full or unavailable
      log('warn', 'draft.storage_full')
    }
  }

  function debouncedSave() {
    clearTimeout(timer)
    timer = setTimeout(saveDraft, 1000)
  }

  // Watch all reactive sources for changes
  const stopWatchers = [
    watch(form, debouncedSave, { deep: true }),
    watch(mh, debouncedSave, { deep: true }),
    watch(dh, debouncedSave, { deep: true }),
    watch(chart, debouncedSave, { deep: true }),
    watch(chartNotes, debouncedSave),
  ]

  // Also watch phone inputs
  for (const key of ['phone', 'officePhone', 'ecPhone', 'refPhone']) {
    if (phoneInputs[key]?.rawValue) {
      stopWatchers.push(watch(phoneInputs[key].rawValue, debouncedSave))
    }
  }

  // Watch privacy consent data if provided
  if (consentState?.privacyConsentData) {
    stopWatchers.push(watch(consentState.privacyConsentData, debouncedSave, { deep: true }))
  }

  function cleanup() {
    clearTimeout(timer)
    stopWatchers.forEach(stop => stop())
  }

  onUnmounted(cleanup)

  return { saveDraft, cleanup }
}
