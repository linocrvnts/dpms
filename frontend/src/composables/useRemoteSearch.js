import { ref, onScopeDispose } from 'vue'

/**
 * Composable for remote search with debounce, pagination, race condition
 * handling, query dedup, hydration, and error/retry.
 *
 * @param {Object} config
 * @param {(query: string, page: number, pageSize: number) => Promise<{items: Array, total?: number, hasMore?: boolean, page: number, pageSize: number}>} config.searchFn
 * @param {((id: string) => Promise<Object|null>)?} config.fetchFn
 * @param {number} [config.minChars=2]
 * @param {number} [config.debounceMs=300]
 * @param {number} [config.pageSize=20]
 */
export function useRemoteSearch(config) {
  const {
    searchFn,
    fetchFn = null,
    minChars = 2,
    debounceMs = 300,
    pageSize = 20,
  } = config

  // ── State ─────────────────────────────────────────────────────────────────
  const results      = ref([])
  const query        = ref('')
  const loading      = ref(false)
  const loadingMore  = ref(false)
  const error        = ref('')
  const hasMore      = ref(false)
  const selectedItem = ref(null)
  const hydrating    = ref(false)

  // ── Internal ──────────────────────────────────────────────────────────────
  let currentPage       = 1
  let generation        = 0   // race condition counter
  let debounceTimer     = null
  let lastSuccessQuery  = null
  let lastSearchQuery   = null // for retry
  let lastSearchPage    = 1   // for retry
  let disposed          = false

  onScopeDispose(() => {
    disposed = true
    clearTimeout(debounceTimer)
  })

  // ── Search ────────────────────────────────────────────────────────────────

  /**
   * Trigger a debounced search. Resets pagination to page 1.
   * @param {string} q
   */
  function search(q) {
    query.value = q
    clearTimeout(debounceTimer)

    if (q.length < minChars) {
      results.value = []
      hasMore.value = false
      error.value   = ''
      loading.value = false
      lastSuccessQuery = null
      return
    }

    // Dedup: skip if identical to last successful query
    if (q === lastSuccessQuery) return

    loading.value = true
    error.value   = ''

    debounceTimer = setTimeout(() => {
      _executeSearch(q, 1)
    }, debounceMs)
  }

  async function _executeSearch(q, page) {
    const gen = ++generation
    lastSearchQuery = q
    lastSearchPage  = page

    try {
      const result = await searchFn(q, page, pageSize)
      if (disposed || gen !== generation) return // stale

      const items = _deduplicate(result.items ?? [])
      results.value    = items
      currentPage      = result.page ?? page
      hasMore.value    = _computeHasMore(result, items.length)
      lastSuccessQuery = q
      error.value      = ''
    } catch (e) {
      if (disposed || gen !== generation) return
      error.value   = e.message || 'Failed to load results.'
      results.value = []
      hasMore.value = false
    } finally {
      if (!disposed && gen === generation) {
        loading.value = false
      }
    }
  }

  // ── Pagination ────────────────────────────────────────────────────────────

  /**
   * Load the next page and append results.
   */
  async function loadMore() {
    if (!hasMore.value || loadingMore.value || loading.value) return

    const gen = ++generation
    loadingMore.value = true
    const nextPage = currentPage + 1
    lastSearchPage = nextPage

    try {
      const result = await searchFn(query.value, nextPage, pageSize)
      if (disposed || gen !== generation) return

      const newItems = _deduplicate(result.items ?? [])
      // Append, dedup against existing
      const existingIds = new Set(results.value.map(i => _getId(i)))
      const unique = newItems.filter(i => !existingIds.has(_getId(i)))
      results.value = [...results.value, ...unique]
      currentPage   = result.page ?? nextPage
      hasMore.value = _computeHasMore(result, newItems.length)
      error.value   = ''
    } catch (e) {
      if (disposed || gen !== generation) return
      error.value = e.message || 'Failed to load more results.'
    } finally {
      if (!disposed && gen === generation) {
        loadingMore.value = false
      }
    }
  }

  // ── Hydration ─────────────────────────────────────────────────────────────

  /**
   * Fetch a single item by ID for display (edit mode).
   * @param {string} id
   * @returns {Promise<Object|null>}
   */
  async function hydrate(id) {
    if (!id) {
      selectedItem.value = null
      return null
    }

    // Check if already in results
    const existing = results.value.find(i => _getId(i) === id)
    if (existing) {
      selectedItem.value = existing
      return existing
    }

    if (!fetchFn) {
      selectedItem.value = null
      return null
    }

    hydrating.value = true
    try {
      const item = await fetchFn(id)
      if (disposed) return null
      selectedItem.value = item
      return item
    } catch {
      if (disposed) return null
      selectedItem.value = null
      return null
    } finally {
      if (!disposed) hydrating.value = false
    }
  }

  // ── Retry ─────────────────────────────────────────────────────────────────

  /**
   * Re-execute the last failed search.
   */
  function retry() {
    if (lastSearchQuery != null) {
      loading.value = true
      error.value   = ''
      _executeSearch(lastSearchQuery, lastSearchPage)
    }
  }

  // ── Reset ─────────────────────────────────────────────────────────────────

  function reset() {
    clearTimeout(debounceTimer)
    results.value      = []
    query.value        = ''
    loading.value      = false
    loadingMore.value  = false
    error.value        = ''
    hasMore.value      = false
    selectedItem.value = null
    hydrating.value    = false
    currentPage        = 1
    generation++
    lastSuccessQuery   = null
    lastSearchQuery    = null
    lastSearchPage     = 1
  }

  // ── Helpers ───────────────────────────────────────────────────────────────

  function _getId(item) {
    return item?.id ?? item
  }

  function _deduplicate(items) {
    const seen = new Set()
    return items.filter(i => {
      const id = _getId(i)
      if (seen.has(id)) return false
      seen.add(id)
      return true
    })
  }

  function _computeHasMore(result, itemCount) {
    if (typeof result.hasMore === 'boolean') return result.hasMore
    if (typeof result.total === 'number') {
      const loaded = ((result.page ?? 1) - 1) * pageSize + itemCount
      return loaded < result.total
    }
    return itemCount >= pageSize
  }

  return {
    // State
    results,
    query,
    loading,
    loadingMore,
    error,
    hasMore,
    selectedItem,
    hydrating,
    // Methods
    search,
    loadMore,
    hydrate,
    retry,
    reset,
  }
}
