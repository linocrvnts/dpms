<template>
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 68 68" width="32" height="32" v-bind="$attrs">
    <defs>
      <mask :id="maskId">
        <rect width="68" height="68" fill="white" />
        <!-- Centered tooth -->
        <g transform="translate(16, 16) scale(1.5)" fill="none" stroke="black" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M12 5.5c-1.074 -.586 -2.583 -1.5 -4 -1.5c-2.1 0 -4 1.247 -4 5c0 4.899 1.056 8.41 2.671 10.537c.573 .756 1.97 .521 2.567 -.236c.398 -.505 .819 -1.439 1.262 -2.801c.292 -.771 .892 -1.504 1.5 -1.5c.602 0 1.21 .737 1.5 1.5c.443 1.362 .864 2.295 1.262 2.8c.597 .759 2 .993 2.567 .237c1.615 -2.127 2.671 -5.637 2.671 -10.537c0 -3.74 -1.908 -5 -4 -5c-1.423 0 -2.92 .911 -4 1.5" />
          <path d="M12 5.5l3 1.5" />
        </g>
        <!-- Left curly bracket { -->
        <path d="M17 18 Q13 18 13 23 L13 27 Q13 30 7 34 Q13 38 13 41 L13 45 Q13 50 17 50" fill="none" stroke="black" stroke-width="3" stroke-linecap="square" stroke-linejoin="miter" />
        <!-- Right curly bracket } -->
        <path d="M51 18 Q55 18 55 23 L55 27 Q55 30 61 34 Q55 38 55 41 L55 45 Q55 50 51 50" fill="none" stroke="black" stroke-width="3" stroke-linecap="square" stroke-linejoin="miter" />
      </mask>
    </defs>
    <path d="M64.6 16.2C63 9.9 58.1 5 51.8 3.4 40 1.5 28 1.5 16.2 3.4 9.9 5 5 9.9 3.4 16.2 1.5 28 1.5 40 3.4 51.8 5 58.1 9.9 63 16.2 64.6c11.8 1.9 23.8 1.9 35.6 0C58.1 63 63 58.1 64.6 51.8c1.9-11.8 1.9-23.8 0-35.6z" :fill="color" :mask="`url(#${maskId})`" />
  </svg>
</template>

<script setup>
import { computed } from 'vue'

defineOptions({ inheritAttrs: false })

const props = defineProps({
  id: { type: String, default: '' },
  color: { type: String, default: '#d6336c' }
})

// Unique mask ID to avoid conflicts when multiple instances are on the same page
const maskId = computed(() => props.id ? `tooth-cutout-${props.id}` : `tooth-cutout-${Math.random().toString(36).slice(2, 8)}`)
</script>
