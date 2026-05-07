import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { useRemoteSearch } from './useRemoteSearch'

// Helper: create a mock searchFn that resolves with given items
function mockSearchFn(items = [], opts = {}) {
  const { total, hasMore, delay = 0 } = opts
  return vi.fn((query, page, pageSize) => {
    const result = { items, page, pageSize }
    if (total != null) result.total = total
    if (hasMore != null) result.hasMore = hasMore
    return delay > 0
      ? new Promise(r => setTimeout(() => r(result), delay))
      : Promise.resolve(result)
  })
}

// Helper: create a mock fetchFn
function mockFetchFn(item = null, opts = {}) {
  const { delay = 0, shouldFail = false } = opts
  return vi.fn(() => {
    if (shouldFail) return Promise.reject(new Error('Not found'))
    return delay > 0
      ? new Promise(r => setTimeout(() => r(item), delay))
      : Promise.resolve(item)
  })
}

// Helper: advance timers and flush microtasks
async function flush(ms = 350) {
  vi.advanceTimersByTime(ms)
  await vi.runAllTimersAsync()
}

describe('useRemoteSearch', () => {
  beforeEach(() => { vi.useFakeTimers() })
  afterEach(() => { vi.useRealTimers() })

  // ── Debounce ────────────────────────────────────────────────────────────

  it('does not call searchFn before debounce expires', () => {
    const searchFn = mockSearchFn()
    const { search } = useRemoteSearch({ searchFn })

    search('ab')
    expect(searchFn).not.toHaveBeenCalled()
  })

  it('calls searchFn after debounce expires', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'Test' }])
    const { search, results } = useRemoteSearch({ searchFn, debounceMs: 100 })

    search('ab')
    await flush(150)

    expect(searchFn).toHaveBeenCalledWith('ab', 1, 20)
    expect(results.value).toHaveLength(1)
  })

  it('resets debounce timer on new input', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'Test' }])
    const { search } = useRemoteSearch({ searchFn, debounceMs: 200 })

    search('ab')
    vi.advanceTimersByTime(150)
    search('abc') // reset timer
    vi.advanceTimersByTime(150)

    // Only 300ms total, first timer was reset at 150ms
    expect(searchFn).not.toHaveBeenCalled()

    await flush(100) // now 250ms from second search → fires
    expect(searchFn).toHaveBeenCalledTimes(1)
    expect(searchFn).toHaveBeenCalledWith('abc', 1, 20)
  })

  // ── Min chars ───────────────────────────────────────────────────────────

  it('does not search below minChars', async () => {
    const searchFn = mockSearchFn()
    const { search, results } = useRemoteSearch({ searchFn, minChars: 3 })

    search('ab')
    await flush()

    expect(searchFn).not.toHaveBeenCalled()
    expect(results.value).toHaveLength(0)
  })

  it('searches at exactly minChars', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'Test' }])
    const { search } = useRemoteSearch({ searchFn, minChars: 2 })

    search('ab')
    await flush()

    expect(searchFn).toHaveBeenCalledTimes(1)
  })

  // ── Query dedup ─────────────────────────────────────────────────────────

  it('skips search if query matches last successful query', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'Test' }])
    const { search } = useRemoteSearch({ searchFn })

    search('test')
    await flush()
    expect(searchFn).toHaveBeenCalledTimes(1)

    // Search same query again
    search('test')
    await flush()
    expect(searchFn).toHaveBeenCalledTimes(1) // not called again
  })

  it('re-searches after a different query then back to original', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'Test' }])
    const { search } = useRemoteSearch({ searchFn })

    search('test')
    await flush()
    expect(searchFn).toHaveBeenCalledTimes(1)

    search('other')
    await flush()
    expect(searchFn).toHaveBeenCalledTimes(2)

    search('test')
    await flush()
    // 'test' was last successful, but 'other' was searched in between
    // lastSuccessQuery is now 'other', so 'test' should re-search
    expect(searchFn).toHaveBeenCalledTimes(3)
  })

  // ── Race conditions ─────────────────────────────────────────────────────

  it('discards stale responses via generation counter', async () => {
    let resolvers = []
    const searchFn = vi.fn(() => new Promise(r => resolvers.push(r)))
    const { search, results } = useRemoteSearch({ searchFn, debounceMs: 0 })

    search('ab')
    await flush(10)
    // First call in flight

    search('abc')
    await flush(10)
    // Second call in flight, first is stale

    // Resolve first (stale) with different data
    resolvers[0]({ items: [{ id: 'stale', name: 'Stale' }], page: 1, pageSize: 20 })
    await flush(10)

    // Stale result should be discarded
    expect(results.value).toHaveLength(0)

    // Resolve second (current)
    resolvers[1]({ items: [{ id: 'fresh', name: 'Fresh' }], page: 1, pageSize: 20 })
    await flush(10)

    expect(results.value).toHaveLength(1)
    expect(results.value[0].id).toBe('fresh')
  })

  // ── Pagination ──────────────────────────────────────────────────────────

  it('appends results on loadMore', async () => {
    let callCount = 0
    const searchFn = vi.fn((q, page) => {
      callCount++
      if (page === 1) return Promise.resolve({ items: [{ id: '1', name: 'A' }], page: 1, pageSize: 1, total: 2 })
      return Promise.resolve({ items: [{ id: '2', name: 'B' }], page: 2, pageSize: 1, total: 2 })
    })
    const { search, loadMore, results, hasMore } = useRemoteSearch({ searchFn, pageSize: 1 })

    search('test')
    await flush()
    expect(results.value).toHaveLength(1)
    expect(hasMore.value).toBe(true)

    await loadMore()
    expect(results.value).toHaveLength(2)
    expect(results.value[1].id).toBe('2')
  })

  it('does not loadMore when hasMore is false', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'A' }], { hasMore: false })
    const { search, loadMore, hasMore } = useRemoteSearch({ searchFn })

    search('test')
    await flush()
    expect(hasMore.value).toBe(false)

    await loadMore()
    expect(searchFn).toHaveBeenCalledTimes(1) // no additional call
  })

  // ── Deduplication ───────────────────────────────────────────────────────

  it('deduplicates results by id', async () => {
    const searchFn = mockSearchFn([
      { id: '1', name: 'A' },
      { id: '1', name: 'A duplicate' },
      { id: '2', name: 'B' },
    ])
    const { search, results } = useRemoteSearch({ searchFn })

    search('test')
    await flush()

    expect(results.value).toHaveLength(2)
    expect(results.value[0].id).toBe('1')
    expect(results.value[1].id).toBe('2')
  })

  // ── Error + retry ─────────────────────────────────────────────────────

  it('sets error on search failure', async () => {
    const searchFn = vi.fn(() => Promise.reject(new Error('Network error')))
    const { search, error, results } = useRemoteSearch({ searchFn })

    search('test')
    await flush()

    expect(error.value).toBe('Network error')
    expect(results.value).toHaveLength(0)
  })

  it('retry re-executes last failed search', async () => {
    let shouldFail = true
    const searchFn = vi.fn(() => {
      if (shouldFail) return Promise.reject(new Error('fail'))
      return Promise.resolve({ items: [{ id: '1', name: 'A' }], page: 1, pageSize: 20 })
    })
    const { search, retry, error, results } = useRemoteSearch({ searchFn })

    search('test')
    await flush()
    expect(error.value).toBe('fail')

    shouldFail = false
    retry()
    await flush(10)

    expect(error.value).toBe('')
    expect(results.value).toHaveLength(1)
  })

  // ── Hydration ─────────────────────────────────────────────────────────

  it('hydrates from fetchFn', async () => {
    const fetchFn = mockFetchFn({ id: '42', name: 'Juan' })
    const { hydrate, selectedItem, hydrating } = useRemoteSearch({ searchFn: mockSearchFn(), fetchFn })

    const promise = hydrate('42')
    expect(hydrating.value).toBe(true)

    const item = await promise
    expect(item).toEqual({ id: '42', name: 'Juan' })
    expect(selectedItem.value).toEqual({ id: '42', name: 'Juan' })
    expect(hydrating.value).toBe(false)
    expect(fetchFn).toHaveBeenCalledWith('42')
  })

  it('hydration returns null when fetchFn is not provided', async () => {
    const { hydrate, selectedItem } = useRemoteSearch({ searchFn: mockSearchFn() })

    const item = await hydrate('42')
    expect(item).toBeNull()
    expect(selectedItem.value).toBeNull()
  })

  it('hydration returns null on fetchFn failure', async () => {
    const fetchFn = mockFetchFn(null, { shouldFail: true })
    const { hydrate, selectedItem, hydrating } = useRemoteSearch({ searchFn: mockSearchFn(), fetchFn })

    const item = await hydrate('42')
    expect(item).toBeNull()
    expect(selectedItem.value).toBeNull()
    expect(hydrating.value).toBe(false)
  })

  it('hydrate uses existing result if available', async () => {
    const fetchFn = mockFetchFn()
    const searchFn = mockSearchFn([{ id: '42', name: 'Juan' }])
    const { search, hydrate, selectedItem } = useRemoteSearch({ searchFn, fetchFn })

    search('ju')
    await flush()

    const item = await hydrate('42')
    expect(item).toEqual({ id: '42', name: 'Juan' })
    expect(fetchFn).not.toHaveBeenCalled() // used cached result
  })

  it('hydrate clears selectedItem for null id', async () => {
    const fetchFn = mockFetchFn({ id: '42', name: 'Juan' })
    const { hydrate, selectedItem } = useRemoteSearch({ searchFn: mockSearchFn(), fetchFn })

    await hydrate('42')
    expect(selectedItem.value).not.toBeNull()

    await hydrate(null)
    expect(selectedItem.value).toBeNull()
  })

  // ── Reset ─────────────────────────────────────────────────────────────

  it('reset clears all state', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'A' }], { total: 5 })
    const { search, reset, results, query, loading, hasMore } = useRemoteSearch({ searchFn })

    search('test')
    await flush()
    expect(results.value).toHaveLength(1)

    reset()
    expect(results.value).toHaveLength(0)
    expect(query.value).toBe('')
    expect(loading.value).toBe(false)
    expect(hasMore.value).toBe(false)
  })

  // ── Loading states ────────────────────────────────────────────────────

  it('sets loading true during search', async () => {
    const searchFn = mockSearchFn([], { delay: 100 })
    const { search, loading } = useRemoteSearch({ searchFn, debounceMs: 0 })

    search('ab')
    // loading is set immediately when query meets minChars
    expect(loading.value).toBe(true)
  })

  it('clears loading below minChars', () => {
    const searchFn = mockSearchFn()
    const { search, loading } = useRemoteSearch({ searchFn })

    search('ab') // sets loading
    search('a')  // below minChars, clears loading
    expect(loading.value).toBe(false)
  })

  // ── Results reset on new query ──────────────────────────────────────

  it('resets results when a new query is searched', async () => {
    let callNum = 0
    const searchFn = vi.fn(() => {
      callNum++
      if (callNum === 1) return Promise.resolve({ items: [{ id: '1', name: 'First' }], page: 1, pageSize: 20 })
      return Promise.resolve({ items: [{ id: '2', name: 'Second' }], page: 1, pageSize: 20 })
    })
    const { search, results } = useRemoteSearch({ searchFn })

    search('first')
    await flush()
    expect(results.value).toHaveLength(1)
    expect(results.value[0].name).toBe('First')

    search('second')
    await flush()
    expect(results.value).toHaveLength(1)
    expect(results.value[0].name).toBe('Second')
  })

  // ── Free-text mode contract ──────────────────────────────────────────

  it('selectedItem is independent of search results (free-text foundation)', async () => {
    const searchFn = mockSearchFn([
      { id: '1', name: 'Alice' },
      { id: '2', name: 'Alicia' },
    ])
    const { search, results, selectedItem } = useRemoteSearch({ searchFn })

    search('al')
    await flush()

    // Results are populated but nothing is auto-selected
    expect(results.value).toHaveLength(2)
    expect(selectedItem.value).toBeNull()
  })

  it('selecting an item and resetting clears selectedItem (models free-text clear on select)', async () => {
    const searchFn = mockSearchFn([{ id: '1', name: 'Alice' }])
    const { search, results, selectedItem, reset } = useRemoteSearch({ searchFn })

    search('al')
    await flush()
    expect(results.value).toHaveLength(1)

    // Simulate selection (component sets selectedItem directly)
    selectedItem.value = results.value[0]
    expect(selectedItem.value).toEqual({ id: '1', name: 'Alice' })

    // Reset clears selectedItem — models the component clearing free-text on select then clearing all
    reset()
    expect(selectedItem.value).toBeNull()
  })

  it('reset clears both selectedItem and results (models clear of modelValue and freeText)', async () => {
    const fetchFn = mockFetchFn({ id: '42', name: 'Juan' })
    const searchFn = mockSearchFn([{ id: '1', name: 'Test' }])
    const { search, hydrate, reset, results, selectedItem } = useRemoteSearch({ searchFn, fetchFn })

    // Hydrate a selected item (edit mode)
    await hydrate('42')
    expect(selectedItem.value).toEqual({ id: '42', name: 'Juan' })

    // Also have search results populated
    search('te')
    await flush()
    expect(results.value).toHaveLength(1)

    // Reset clears everything — both selectedItem (modelValue) and results
    reset()
    expect(selectedItem.value).toBeNull()
    expect(results.value).toHaveLength(0)
  })

  // ── Cleanup prevents state updates ─────────────────────────────────

  it('reset discards in-flight requests via generation counter', async () => {
    let resolver
    const searchFn = vi.fn(() => new Promise(r => { resolver = r }))
    const { search, reset, results, loading } = useRemoteSearch({ searchFn, debounceMs: 0 })

    search('test')
    await flush(10) // debounce fires, request in flight
    expect(loading.value).toBe(true)

    reset() // increment generation, clear state

    // Resolve the now-stale request
    resolver({ items: [{ id: '1', name: 'Late' }], page: 1, pageSize: 20 })
    await flush(10)

    // Stale result should be discarded
    expect(results.value).toHaveLength(0)
    expect(loading.value).toBe(false)
  })
})
