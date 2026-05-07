<template>
  <div class="dropdown" ref="triggerRef">
    <button
      class="btn btn-sm btn-action"
      @click.stop="toggle"
      :aria-expanded="isOpen"
      aria-label="Row actions"
    >
      <i class="icon ti ti-dots-vertical"></i>
    </button>

    <!-- position: fixed escapes table-responsive overflow clipping without needing Teleport -->
    <div
      v-if="isOpen"
      class="dropdown-menu dropdown-menu-end show"
      :style="menuStyle"
      ref="menuRef"
    >
      <slot />
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'

const triggerRef  = ref(null)
const menuRef     = ref(null)
const isOpen      = ref(false)
const triggerRect = ref(null)

function toggle() {
  if (!isOpen.value) {
    triggerRect.value = triggerRef.value.getBoundingClientRect()
  }
  isOpen.value = !isOpen.value
}

function close() {
  isOpen.value = false
}

const menuStyle = computed(() => {
  if (!triggerRect.value) return {}
  return {
    position: 'fixed',
    top:      `${triggerRect.value.bottom + 4}px`,
    right:    `${window.innerWidth - triggerRect.value.right}px`,
    zIndex:   1050,
    minWidth: '10rem',
  }
})

function onClickOutside(e) {
  if (
    triggerRef.value && !triggerRef.value.contains(e.target) &&
    menuRef.value    && !menuRef.value.contains(e.target)
  ) {
    close()
  }
}

function onScroll() {
  if (isOpen.value) {
    triggerRect.value = triggerRef.value?.getBoundingClientRect()
  }
}

onMounted(() => {
  document.addEventListener('click', onClickOutside, true)
  document.addEventListener('scroll', onScroll, true)
})

onUnmounted(() => {
  document.removeEventListener('click', onClickOutside, true)
  document.removeEventListener('scroll', onScroll, true)
})
</script>
