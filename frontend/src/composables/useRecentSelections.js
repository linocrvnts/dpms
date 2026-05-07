import { ref, watch } from 'vue'

/**
 * Track recently selected item IDs in localStorage.
 *
 * @param {string} storageKey  localStorage key
 * @param {Object} [opts]
 * @param {number} [opts.max=5] Maximum number of recent IDs to keep
 * @returns {{ recentIds: import('vue').Ref<string[]>, trackSelection: (id: string) => void }}
 */
export function useRecentSelections(storageKey, opts = {}) {
  const { max = 5 } = opts

  function load() {
    try {
      const raw = localStorage.getItem(storageKey)
      if (!raw) return []
      const parsed = JSON.parse(raw)
      return Array.isArray(parsed) ? parsed.slice(0, max) : []
    } catch {
      return []
    }
  }

  const recentIds = ref(load())

  function save() {
    try {
      localStorage.setItem(storageKey, JSON.stringify(recentIds.value))
    } catch {
      // Storage full or unavailable — silently ignore
    }
  }

  /**
   * Record a selection. Moves the ID to the front, deduplicates, and trims to max.
   * @param {string} id
   */
  function trackSelection(id) {
    if (!id) return
    const str = String(id)
    const list = recentIds.value.filter(v => v !== str)
    list.unshift(str)
    recentIds.value = list.slice(0, max)
    save()
  }

  return { recentIds, trackSelection }
}
