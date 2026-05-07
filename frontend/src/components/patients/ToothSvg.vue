<template>
  <!--
    Tooth SVG — circular dartboard layout:
    - Center circle = Occlusal/Incisal (O)
    - Top wedge     = Buccal (B)
    - Bottom wedge  = Lingual (L)
    - Left wedge    = Mesial (M)
    - Right wedge   = Distal (D)
  -->
  <svg :width="SIZE" :height="SIZE" viewBox="0 0 44 44"
       style="width:100%;height:auto;"
       :class="{ 'cursor-pointer': !readonly }"
       xmlns="http://www.w3.org/2000/svg">

    <!-- Missing tooth: X overlay in circle -->
    <template v-if="isMissing">
      <circle cx="22" cy="22" r="20"
              :fill="cssVar('bg-surface-secondary')"
              :stroke="cssVar('border-color')" stroke-width="1"
              :style="{ cursor: readonly ? 'default' : 'pointer' }"
              @click.stop="$emit('click-surface', 'O')" />
      <line x1="11" y1="11" x2="33" y2="33" :stroke="cssVar('gray-400')" stroke-width="2" pointer-events="none"/>
      <line x1="33" y1="11" x2="11" y2="33" :stroke="cssVar('gray-400')" stroke-width="2" pointer-events="none"/>
    </template>

    <template v-else>
      <!-- Buccal — top wedge (315°→45°, i.e. -45°→45°) -->
      <path :d="wedge(315, 45)"
            :fill="surfaceColor('B')"
            :stroke="cssVar('bg-surface')" stroke-width="0.5"
            @click.stop="$emit('click-surface', 'B')" />

      <!-- Distal — right wedge (45°→135°) -->
      <path :d="wedge(45, 135)"
            :fill="surfaceColor('D')"
            :stroke="cssVar('bg-surface')" stroke-width="0.5"
            @click.stop="$emit('click-surface', 'D')" />

      <!-- Lingual — bottom wedge (135°→225°) -->
      <path :d="wedge(135, 225)"
            :fill="surfaceColor('L')"
            :stroke="cssVar('bg-surface')" stroke-width="0.5"
            @click.stop="$emit('click-surface', 'L')" />

      <!-- Mesial — left wedge (225°→315°) -->
      <path :d="wedge(225, 315)"
            :fill="surfaceColor('M')"
            :stroke="cssVar('bg-surface')" stroke-width="0.5"
            @click.stop="$emit('click-surface', 'M')" />

      <!-- Occlusal — center circle -->
      <circle cx="22" cy="22" :r="INNER_R"
              :fill="surfaceColor('O')"
              :stroke="cssVar('bg-surface')" stroke-width="0.5"
              @click.stop="$emit('click-surface', 'O')" />

      <!-- Outer border -->
      <circle cx="22" cy="22" r="20"
              fill="none" :stroke="cssVar('border-color')" stroke-width="1"
              pointer-events="none"/>
    </template>
  </svg>
</template>

<script setup>
import { computed } from 'vue'

const props = defineProps({
  tooth:    { type: Number, required: true },
  surfaces: { type: Object, default: () => ({}) },
  readonly: { type: Boolean, default: false },
})

defineEmits(['click-surface'])

const SIZE    = 44
const CX      = 22   // center x
const CY      = 22   // center y
const OUTER_R = 20   // outer radius
const INNER_R = 8    // occlusal circle radius

// ── Wedge path builder ────────────────────────────────────────────────────────
// Draws an annular wedge (donut slice) from startDeg to endDeg
// between INNER_R and OUTER_R, centered at (CX, CY).
function wedge(startDeg, endDeg) {
  const toRad = d => (d * Math.PI) / 180

  const s = toRad(startDeg)
  const e = toRad(endDeg)

  // Outer arc points
  const ox1 = CX + OUTER_R * Math.cos(s)
  const oy1 = CY + OUTER_R * Math.sin(s)
  const ox2 = CX + OUTER_R * Math.cos(e)
  const oy2 = CY + OUTER_R * Math.sin(e)

  // Inner arc points
  const ix1 = CX + INNER_R * Math.cos(e)
  const iy1 = CY + INNER_R * Math.sin(e)
  const ix2 = CX + INNER_R * Math.cos(s)
  const iy2 = CY + INNER_R * Math.sin(s)

  // Large arc flag: 1 if angle > 180°
  const diff = ((endDeg - startDeg) + 360) % 360
  const large = diff > 180 ? 1 : 0

  return [
    `M ${ox1} ${oy1}`,
    `A ${OUTER_R} ${OUTER_R} 0 ${large} 1 ${ox2} ${oy2}`,
    `L ${ix1} ${iy1}`,
    `A ${INNER_R} ${INNER_R} 0 ${large} 0 ${ix2} ${iy2}`,
    'Z',
  ].join(' ')
}

// ── Condition → Tabler color var ──────────────────────────────────────────────
const CONDITION_VARS = {
  // Destructive
  decay:     'red',
  fractured: 'pink',
  watch:     'orange',
  // Restorative
  filled:    'blue',
  crown:     'azure',
  rct:       'indigo',
  veneer:    'cyan',
  sealant:   'teal',
  // Structural
  missing:   'gray-500',
  implant:   'green',
  bridge:    'yellow',
}

function cssVar(name) {
  return `var(--tblr-${name})`
}

const isMissing = computed(() =>
  Object.values(props.surfaces).includes('missing')
)

function surfaceColor(s) {
  const cond = props.surfaces[s]
  if (!cond) return cssVar('bg-surface-secondary')
  return cssVar(CONDITION_VARS[cond] ?? 'secondary')
}
</script>

<style scoped>
svg path,
svg circle {
  transition: filter 0.1s;
}
svg:not(.cursor-pointer) path,
svg:not(.cursor-pointer) circle {
  cursor: default;
}
svg.cursor-pointer path:hover,
svg.cursor-pointer circle:hover {
  filter: brightness(0.85);
  cursor: pointer;
}
</style>
