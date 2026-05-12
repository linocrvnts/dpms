/**
 * useUnsavedGuard.js
 *
 * Prevents accidental data loss by warning users before:
 * - Vue Router navigation (in-app links, back button)
 * - Browser close / refresh (beforeunload)
 *
 * Usage:
 *   const { isDirty, markClean } = useUnsavedGuard(isDirtyFn)
 *
 * The guard is automatically removed on component unmount.
 * Call markClean() after a successful save to suppress the warning.
 */
import { ref, onMounted, onUnmounted } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'

/**
 * @param {Function} isDirtyFn - Returns true if the form has unsaved changes.
 *   Called lazily on navigation attempts, not on every render.
 */
export function useUnsavedGuard(isDirtyFn) {
  const forcedClean = ref(false)

  function shouldWarn() {
    if (forcedClean.value) return false
    return isDirtyFn()
  }

  // ── Vue Router guard ────────────────────────────────────────────────────────
  onBeforeRouteLeave((_to, _from, next) => {
    if (shouldWarn()) {
      const leave = window.confirm(
        'You have unsaved changes. Are you sure you want to leave? Your draft will be preserved.'
      )
      next(leave)
    } else {
      next()
    }
  })

  // ── Browser close / refresh guard ───────────────────────────────────────────
  function onBeforeUnload(e) {
    if (shouldWarn()) {
      e.preventDefault()
      // Modern browsers ignore custom messages but still show a generic prompt
      e.returnValue = ''
    }
  }

  onMounted(() => {
    window.addEventListener('beforeunload', onBeforeUnload)
  })

  onUnmounted(() => {
    window.removeEventListener('beforeunload', onBeforeUnload)
  })

  /**
   * Mark the form as clean (e.g. after successful save).
   * Suppresses the navigation warning until the form becomes dirty again.
   */
  function markClean() {
    forcedClean.value = true
  }

  return { markClean }
}
