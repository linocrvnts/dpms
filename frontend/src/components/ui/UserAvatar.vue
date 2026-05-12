<template>
  <span :class="avatarClasses" :style="avatarStyle">
    <template v-if="!resolvedUrl">{{ computedInitials }}</template>
  </span>
  <!-- Hidden img to detect load failures (thumbnail not yet generated, etc.) -->
  <img v-if="resolvedUrl" :src="resolvedUrl" class="d-none"
       @error="onError" @load="failed = false" />
</template>

<script setup>
import { ref, computed, watch } from 'vue'

const props = defineProps({
  /** Preferred URL — typically the thumbnail. */
  thumbnailUrl: { type: String, default: null },
  /** Fallback URL — typically the original full-size image. */
  originalUrl:  { type: String, default: null },
  /** Display name used to derive initials and background color. */
  name:         { type: String, default: '' },
  /** Tabler avatar size class: xs, sm, md, lg, xl. */
  size:         { type: String, default: 'sm' },
  /** Extra CSS classes to merge onto the avatar span. */
  extraClass:   { type: String, default: '' },
})

const failed = ref(false)

/**
 * Resolved URL with fallback chain:
 *   thumbnailUrl → originalUrl → null (show initials)
 */
const resolvedUrl = computed(() => {
  if (failed.value) return props.originalUrl || null
  return props.thumbnailUrl || props.originalUrl || null
})

function onError() {
  if (!failed.value && props.originalUrl && resolvedUrl.value !== props.originalUrl) {
    // Thumbnail failed — try original
    failed.value = true
  }
  // If original also fails, resolvedUrl becomes null → initials shown
}

// Reset when URLs change (e.g. after upload + refetch)
watch(() => [props.thumbnailUrl, props.originalUrl], () => {
  failed.value = false
})

// ── Initials + color ──────────────────────────────────────────
const computedInitials = computed(() => {
  if (!props.name) return '?'
  return props.name
    .split(' ')
    .map(w => w[0])
    .join('')
    .slice(0, 2)
    .toUpperCase()
})

const COLORS = ['#066fd1', '#2fb344', '#ae3ec9', '#f76707', '#d63939', '#be185d', '#4263eb']

const bgColor = computed(() => {
  if (!props.name) return COLORS[0]
  const idx = [...props.name].reduce((s, c) => s + c.charCodeAt(0), 0) % COLORS.length
  return COLORS[idx]
})

const avatarClasses = computed(() => {
  const base = `avatar avatar-${props.size} avatar-rounded`
  return props.extraClass ? `${base} ${props.extraClass}` : base
})

const avatarStyle = computed(() => {
  if (resolvedUrl.value) {
    return { backgroundImage: `url(${resolvedUrl.value})` }
  }
  return { backgroundColor: bgColor.value, color: '#fff', fontWeight: 600 }
})
</script>
