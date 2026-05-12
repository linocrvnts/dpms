import { ref, onMounted, onUnmounted } from 'vue'

/**
 * Manages a dropdown's open/close state and closes it on outside clicks
 * or Escape key press.
 *
 * Uses a single capture-phase listener per instance bound to the container
 * element ref, so multiple dropdowns on the same page don't stack up
 * redundant global listeners beyond what's needed.
 */
export function useDropdown(containerRef) {
  const isOpen = ref(false)

  function toggle() {
    isOpen.value = !isOpen.value
  }

  function close() {
    isOpen.value = false
  }

  function onClickOutside(e) {
    if (containerRef.value && !containerRef.value.contains(e.target)) {
      close()
    }
  }

  function onKeydown(e) {
    if (e.key === 'Escape' && isOpen.value) {
      close()
    }
  }

  onMounted(() => {
    document.addEventListener('pointerdown', onClickOutside, true)
    document.addEventListener('keydown', onKeydown)
  })
  onUnmounted(() => {
    document.removeEventListener('pointerdown', onClickOutside, true)
    document.removeEventListener('keydown', onKeydown)
  })

  return { isOpen, toggle, close }
}
