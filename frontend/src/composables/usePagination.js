import { ref, computed } from 'vue'

/**
 * Reusable pagination composable.
 * @param {Ref<Array>} items - the full reactive array to paginate
 * @param {number} perPage  - items per page (default 10)
 */
export function usePagination(items, perPage = 10) {
  const currentPage = ref(1)

  const totalPages = computed(() => Math.max(1, Math.ceil(items.value.length / perPage)))

  const paginated = computed(() => {
    const start = (currentPage.value - 1) * perPage
    return items.value.slice(start, start + perPage)
  })

  // Visible page numbers — show up to 5, centred around current page
  const pageNumbers = computed(() => {
    const total = totalPages.value
    if (total <= 5) return Array.from({ length: total }, (_, i) => i + 1)
    const cur = currentPage.value
    let start = Math.max(1, cur - 2)
    let end   = Math.min(total, start + 4)
    if (end - start < 4) start = Math.max(1, end - 4)
    return Array.from({ length: end - start + 1 }, (_, i) => start + i)
  })

  function goTo(page) {
    if (page >= 1 && page <= totalPages.value) currentPage.value = page
  }

  function prev() { goTo(currentPage.value - 1) }
  function next() { goTo(currentPage.value + 1) }

  // Reset to page 1 when the source array changes length (e.g. after filtering)
  // Callers should watch their filtered array and call this.
  function reset() { currentPage.value = 1 }

  return { currentPage, totalPages, paginated, pageNumbers, goTo, prev, next, reset }
}
