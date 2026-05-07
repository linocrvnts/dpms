import { ref, computed, onMounted, onUnmounted } from 'vue'

/**
 * Like useDropdown, but positions the menu with position:fixed so it escapes
 * any overflow:hidden/scroll ancestor (e.g. the fixed sidebar).
 * Closes on outside click or Escape key press.
 *
 * @param {Ref<HTMLElement>} triggerRef  - the element to anchor to
 * @param {'above'|'below'}  placement  - open above or below the trigger
 * @param {Ref<HTMLElement>} menuRef    - the dropdown menu element (for outside-click detection)
 */
export function useFixedDropdown(triggerRef, placement = 'below', menuRef = null) {
  const isOpen = ref(false)
  const rect   = ref(null)

  function open() {
    rect.value   = triggerRef.value?.getBoundingClientRect() ?? null
    isOpen.value = true
  }

  function close() {
    isOpen.value = false
  }

  function toggle() {
    isOpen.value ? close() : open()
  }

  // Recompute position on scroll so the menu tracks the trigger
  function onScroll() {
    if (isOpen.value && triggerRef.value) {
      rect.value = triggerRef.value.getBoundingClientRect()
    }
  }

  function onPointerDown(e) {
    const inTrigger = triggerRef.value?.contains(e.target)
    const inMenu    = menuRef?.value?.contains(e.target)
    if (!inTrigger && !inMenu) {
      close()
    }
  }

  function onKeydown(e) {
    if (e.key === 'Escape' && isOpen.value) {
      close()
    }
  }

  onMounted(() => {
    document.addEventListener('pointerdown', onPointerDown, true)
    document.addEventListener('scroll',      onScroll,      true)
    document.addEventListener('keydown',     onKeydown)
  })
  onUnmounted(() => {
    document.removeEventListener('pointerdown', onPointerDown, true)
    document.removeEventListener('scroll',      onScroll,      true)
    document.removeEventListener('keydown',     onKeydown)
  })

  const menuStyle = computed(() => {
    if (!rect.value) return { display: 'none' }
    const r = rect.value
    if (placement === 'above') {
      return {
        position: 'fixed',
        bottom:   `${window.innerHeight - r.top + 4}px`,
        left:     `${r.left}px`,
        zIndex:   1060,
        minWidth: '18rem',
      }
    }
    return {
      position: 'fixed',
      top:      `${r.bottom + 4}px`,
      left:     `${r.left}px`,
      zIndex:   1060,
      minWidth: '18rem',
    }
  })

  return { isOpen, toggle, close, menuStyle }
}
