<template>
  <!--
    Tooth SVG — circular dartboard layout with pattern overlays:
    - Center circle = Occlusal/Incisal (O)
    - Top wedge     = Buccal (B)
    - Bottom wedge  = Lingual (L)
    - Left wedge    = Mesial (M)
    - Right wedge   = Distal (D)
  -->
  <svg :width="SIZE" :height="SIZE" viewBox="0 0 44 44"
       style="width:100%;height:auto;"
       :class="{ 'cursor-pointer': !readonly, 'highlight-all': highlightAll }"
       xmlns="http://www.w3.org/2000/svg"
       :aria-label="toothAriaLabel"
       role="img">

    <!-- Pattern definitions -->
    <defs>
      <!-- Caries: diagonal hatch -->
      <pattern :id="`pat-caries-${uid}`" patternUnits="userSpaceOnUse" width="4" height="4" patternTransform="rotate(45)">
        <line x1="0" y1="0" x2="0" y2="4" stroke="rgba(255,255,255,0.7)" stroke-width="1"/>
      </pattern>
      <!-- Fractured: no pattern, uses crack icon overlay -->
      <!-- Observe: dotted -->
      <pattern :id="`pat-observe-${uid}`" patternUnits="userSpaceOnUse" width="4" height="4">
        <circle cx="2" cy="2" r="0.8" fill="rgba(255,255,255,0.7)"/>
      </pattern>
      <!-- Veneer: vertical thin lines -->
      <pattern :id="`pat-veneer-${uid}`" patternUnits="userSpaceOnUse" width="3" height="3" patternTransform="rotate(0)">
        <line x1="1.5" y1="0" x2="1.5" y2="3" stroke="rgba(255,255,255,0.7)" stroke-width="0.6"/>
      </pattern>
      <!-- Sealant: horizontal lines -->
      <pattern :id="`pat-sealant-${uid}`" patternUnits="userSpaceOnUse" width="4" height="4">
        <line x1="0" y1="2" x2="4" y2="2" stroke="rgba(255,255,255,0.7)" stroke-width="0.7"/>
      </pattern>
      <!-- Onlay/Inlay: small squares -->
      <pattern :id="`pat-onlay-${uid}`" patternUnits="userSpaceOnUse" width="5" height="5">
        <rect x="1" y="1" width="3" height="3" fill="none" stroke="rgba(255,255,255,0.7)" stroke-width="0.5"/>
      </pattern>
      <!-- Crown: no pattern, uses icon overlay instead -->
      <!-- RCT: no pattern, uses icon overlay instead -->
      <!-- Implant: no pattern, uses icon overlay instead -->
      <!-- FPD: horizontal dashes -->
      <pattern :id="`pat-fpd-${uid}`" patternUnits="userSpaceOnUse" width="6" height="4">
        <line x1="0" y1="2" x2="3" y2="2" stroke="rgba(255,255,255,0.7)" stroke-width="0.8"/>
      </pattern>

      <!-- Clip paths for surface overlays -->
      <clipPath :id="`clip-B-${uid}`"><path :d="wedge(315, 45)"/></clipPath>
      <clipPath :id="`clip-D-${uid}`"><path :d="wedge(45, 135)"/></clipPath>
      <clipPath :id="`clip-L-${uid}`"><path :d="wedge(135, 225)"/></clipPath>
      <clipPath :id="`clip-M-${uid}`"><path :d="wedge(225, 315)"/></clipPath>
      <clipPath :id="`clip-O-${uid}`"><circle cx="22" cy="22" :r="INNER_R"/></clipPath>
    </defs>

    <!-- Missing tooth: X overlay in circle -->
    <template v-if="isMissing">
      <circle cx="22" cy="22" r="20"
              :fill="cssVar('bg-surface-secondary')"
              :stroke="cssVar('border-color')" stroke-width="1"
              :style="{ cursor: readonly ? 'default' : 'pointer' }"
              :aria-label="`Tooth ${tooth}: Missing`"
              role="button"
              :tabindex="readonly ? -1 : 0"
              @click.stop="$emit('click-surface', 'O')"
              @keydown.enter.stop="$emit('click-surface', 'O')"
              @keydown.space.prevent.stop="$emit('click-surface', 'O')" />
      <line x1="11" y1="11" x2="33" y2="33" :stroke="cssVar('gray-400')" stroke-width="2.5" pointer-events="none"/>
      <line x1="33" y1="11" x2="11" y2="33" :stroke="cssVar('gray-400')" stroke-width="2.5" pointer-events="none"/>
    </template>

    <template v-else>
      <!-- ── Surface fills ─────────────────────────────────────────────── -->
      <!-- Buccal — top wedge -->
      <path :d="wedge(315, 45)"
            :fill="surfaceColor('B')"
            :stroke="cssVar('bg-surface')" stroke-width="1.5"
            :aria-label="surfaceAriaLabel('B', 'Buccal')"
            role="button"
            :tabindex="readonly ? -1 : 0"
            @click.stop="$emit('click-surface', 'B')"
            @keydown.enter.stop="$emit('click-surface', 'B')"
            @keydown.space.prevent.stop="$emit('click-surface', 'B')" />

      <!-- Distal — right wedge -->
      <path :d="wedge(45, 135)"
            :fill="surfaceColor('D')"
            :stroke="cssVar('bg-surface')" stroke-width="1.5"
            :aria-label="surfaceAriaLabel('D', 'Distal')"
            role="button"
            :tabindex="readonly ? -1 : 0"
            @click.stop="$emit('click-surface', 'D')"
            @keydown.enter.stop="$emit('click-surface', 'D')"
            @keydown.space.prevent.stop="$emit('click-surface', 'D')" />

      <!-- Lingual — bottom wedge -->
      <path :d="wedge(135, 225)"
            :fill="surfaceColor('L')"
            :stroke="cssVar('bg-surface')" stroke-width="1.5"
            :aria-label="surfaceAriaLabel('L', 'Lingual')"
            role="button"
            :tabindex="readonly ? -1 : 0"
            @click.stop="$emit('click-surface', 'L')"
            @keydown.enter.stop="$emit('click-surface', 'L')"
            @keydown.space.prevent.stop="$emit('click-surface', 'L')" />

      <!-- Mesial — left wedge -->
      <path :d="wedge(225, 315)"
            :fill="surfaceColor('M')"
            :stroke="cssVar('bg-surface')" stroke-width="1.5"
            :aria-label="surfaceAriaLabel('M', 'Mesial')"
            role="button"
            :tabindex="readonly ? -1 : 0"
            @click.stop="$emit('click-surface', 'M')"
            @keydown.enter.stop="$emit('click-surface', 'M')"
            @keydown.space.prevent.stop="$emit('click-surface', 'M')" />

      <!-- Occlusal — center circle -->
      <circle cx="22" cy="22" :r="INNER_R"
              :fill="surfaceColor('O')"
              :stroke="cssVar('bg-surface')" stroke-width="1.5"
              :aria-label="surfaceAriaLabel('O', 'Occlusal')"
              role="button"
              :tabindex="readonly ? -1 : 0"
              @click.stop="$emit('click-surface', 'O')"
              @keydown.enter.stop="$emit('click-surface', 'O')"
              @keydown.space.prevent.stop="$emit('click-surface', 'O')" />

      <!-- ── Pattern overlays (clipped to each surface) ────────────────── -->
      <template v-for="s in SURFACE_KEYS" :key="s">
        <rect v-if="surfacePattern(s)"
              x="0" y="0" width="44" height="44"
              :fill="surfacePattern(s)"
              :clip-path="`url(#clip-${s}-${uid})`"
              pointer-events="none" />
      </template>

      <!-- ── Fractured: lightning bolt icon on each fractured surface ──────── -->
      <!-- B (right): vertical bolt centered at ~(35, 22) -->
      <path v-if="surfaces['B'] === 'fractured'"
            d="M35 16 L36.5 20 L33.5 22 L36.5 24 L35 28"
            fill="none" stroke="#fff" stroke-width="1.2" stroke-linejoin="miter" stroke-linecap="square"
            pointer-events="none" />
      <!-- D (bottom): horizontal bolt centered at ~(22, 35) -->
      <path v-if="surfaces['D'] === 'fractured'"
            d="M16 35 L20 33.5 L22 36.5 L24 33.5 L28 35"
            fill="none" stroke="#fff" stroke-width="1.2" stroke-linejoin="miter" stroke-linecap="square"
            pointer-events="none" />
      <!-- L (left): vertical bolt centered at ~(9, 22) -->
      <path v-if="surfaces['L'] === 'fractured'"
            d="M9 16 L10.5 20 L7.5 22 L10.5 24 L9 28"
            fill="none" stroke="#fff" stroke-width="1.2" stroke-linejoin="miter" stroke-linecap="square"
            pointer-events="none" />
      <!-- M (top): horizontal bolt centered at ~(22, 9) -->
      <path v-if="surfaces['M'] === 'fractured'"
            d="M16 9 L20 7.5 L22 10.5 L24 7.5 L28 9"
            fill="none" stroke="#fff" stroke-width="1.2" stroke-linejoin="miter" stroke-linecap="square"
            pointer-events="none" />
      <!-- O (center): centered at (22, 22) -->
      <path v-if="surfaces['O'] === 'fractured'"
            d="M22 17 L23.5 20 L20.5 22 L23.5 24 L22 27"
            fill="none" stroke="#fff" stroke-width="1.2" stroke-linejoin="miter" stroke-linecap="square"
            pointer-events="none" />

      <!-- Outer border -->
      <circle cx="22" cy="22" r="20"
              fill="none" :stroke="cssVar('border-color')" stroke-width="1"
              pointer-events="none"/>

      <!-- ── Whole-tooth overlays (icons/badges) ───────────────────────── -->
      <!-- Crown: full circle fill + crown icon overlay -->
      <template v-if="wholeToothCondition === 'crown'">
        <circle cx="22" cy="22" r="20" :fill="surfaceColor('O')" class="whole-tooth-fill"/>
        <path d="M13 30 L15 18 L18 23 L22 14 L26 23 L29 18 L31 30 Z"
              fill="none" stroke="#fff" stroke-width="1.5" stroke-linejoin="round" pointer-events="none"/>
      </template>

      <!-- RCT: full circle fill + endo file icon (handle + tapered file) -->
      <template v-if="wholeToothCondition === 'rct'">
        <circle cx="22" cy="22" r="20" :fill="surfaceColor('O')" class="whole-tooth-fill"/>
        <!-- Handle (filled square grip) -->
        <rect x="19" y="8" width="6" height="9" rx="1" fill="#fff" pointer-events="none" class="whole-tooth-icon"/>
        <!-- Tapered file shaft -->
        <path d="M21 17 L23 17 L22.5 36 L21.5 36 Z" fill="#fff" pointer-events="none" class="whole-tooth-icon"/>
      </template>

      <!-- Implant: full circle fill + screw icon overlay -->
      <template v-if="wholeToothCondition === 'implant'">
        <circle cx="22" cy="22" r="20" :fill="surfaceColor('O')" class="whole-tooth-fill"/>
        <!-- Screw body (tapered) -->
        <path d="M19 9 L25 9 L24 31 L20 31 Z"
              fill="none" stroke="#fff" stroke-width="1.5" stroke-linejoin="round" pointer-events="none"/>
        <!-- Thread lines -->
        <line x1="18" y1="14" x2="26" y2="14" stroke="#fff" stroke-width="1.2" stroke-linecap="round" pointer-events="none"/>
        <line x1="18.5" y1="20" x2="25.5" y2="20" stroke="#fff" stroke-width="1.2" stroke-linecap="round" pointer-events="none"/>
        <line x1="19" y1="26" x2="25" y2="26" stroke="#fff" stroke-width="1.2" stroke-linecap="round" pointer-events="none"/>
        <!-- Pointed tip -->
        <path d="M20 31 L22 35 L24 31" fill="none" stroke="#fff" stroke-width="1.5" stroke-linejoin="round" pointer-events="none"/>
      </template>

      <!-- FPD: bridge connector lines (pattern comes from surface pattern overlay) -->
      <template v-if="wholeToothCondition === 'fpd'">
        <line x1="2" y1="22" x2="42" y2="22" stroke="rgba(255,255,255,0.8)" stroke-width="2" pointer-events="none"/>
        <circle cx="6" cy="22" r="2" fill="rgba(255,255,255,0.8)" pointer-events="none"/>
        <circle cx="38" cy="22" r="2" fill="rgba(255,255,255,0.8)" pointer-events="none"/>
      </template>
    </template>
  </svg>
</template>

<script setup>
import { computed } from 'vue'

const props = defineProps({
  tooth:        { type: Number, required: true },
  surfaces:     { type: Object, default: () => ({}) },
  readonly:     { type: Boolean, default: false },
  highlightAll: { type: Boolean, default: false },
})

defineEmits(['click-surface'])

// Unique ID per instance to avoid SVG pattern/clip ID collisions
const uid = Math.random().toString(36).slice(2, 8)

const SIZE    = 44
const CX      = 22
const CY      = 22
const OUTER_R = 20
const INNER_R = 8

const SURFACE_KEYS = ['B', 'D', 'L', 'M', 'O']

// ── Wedge path builder ────────────────────────────────────────────────────────
function wedge(startDeg, endDeg) {
  const toRad = d => (d * Math.PI) / 180
  const s = toRad(startDeg)
  const e = toRad(endDeg)
  const ox1 = CX + OUTER_R * Math.cos(s)
  const oy1 = CY + OUTER_R * Math.sin(s)
  const ox2 = CX + OUTER_R * Math.cos(e)
  const oy2 = CY + OUTER_R * Math.sin(e)
  const ix1 = CX + INNER_R * Math.cos(e)
  const iy1 = CY + INNER_R * Math.sin(e)
  const ix2 = CX + INNER_R * Math.cos(s)
  const iy2 = CY + INNER_R * Math.sin(s)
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

// ── Condition → color ─────────────────────────────────────────────────────────
const CONDITION_VARS = {
  caries:      'red',
  fractured:   'pink',
  observe:     'orange',
  restored:    'blue',
  crown:       'azure',
  rct:         'indigo',
  veneer:      'cyan',
  sealant:     'teal',
  onlay_inlay: 'purple',
  missing:     'gray-500',
  implant:     'green',
  fpd:         'yellow',
}

// ── Condition → pattern ID mapping ────────────────────────────────────────────
const CONDITION_PATTERN = {
  caries:      'caries',
  observe:     'observe',
  veneer:      'veneer',
  sealant:     'sealant',
  onlay_inlay: 'onlay',
  fpd:         'fpd',
  // fractured: no pattern, uses crack icon overlay
  // restored: no pattern (solid fill is intentional — represents completed work)
  // crown: no pattern, uses crown icon overlay
  // rct: no pattern, uses root canal icon overlay
  // implant: no pattern, uses screw icon overlay
  // missing: handled separately with X overlay
}

// ── Condition labels ──────────────────────────────────────────────────────────
const CONDITION_LABELS = {
  caries:      'Caries',
  fractured:   'Fractured',
  observe:     'Observe',
  restored:    'Restored',
  crown:       'Crown',
  rct:         'RCT',
  veneer:      'Veneer',
  sealant:     'Sealant',
  onlay_inlay: 'Onlay/Inlay',
  missing:     'Missing',
  implant:     'Implant',
  fpd:         'FPD',
}

function cssVar(name) {
  return `var(--tblr-${name})`
}

const isMissing = computed(() =>
  Object.values(props.surfaces).includes('missing')
)

const hasFractured = computed(() =>
  Object.values(props.surfaces).includes('fractured')
)

// Detect whole-tooth condition for overlay icons
const wholeToothCondition = computed(() => {
  const entries = Object.entries(props.surfaces)
  if (entries.length === 0) return null
  const first = entries[0][1]
  if (!['crown', 'rct', 'implant', 'fpd'].includes(first)) return null
  // Check if all surfaces have the same condition
  for (const [, v] of entries) {
    if (v !== first) return null
  }
  return first
})

function surfaceColor(s) {
  const cond = props.surfaces[s]
  if (!cond) return cssVar('bg-surface-secondary')
  return cssVar(CONDITION_VARS[cond] ?? 'secondary')
}

function surfacePattern(s) {
  const cond = props.surfaces[s]
  if (!cond) return null
  const patKey = CONDITION_PATTERN[cond]
  if (!patKey) return null
  return `url(#pat-${patKey}-${uid})`
}

// ── Accessibility ─────────────────────────────────────────────────────────────
const toothAriaLabel = computed(() => {
  const conditions = Object.entries(props.surfaces)
    .map(([s, c]) => `${s}: ${CONDITION_LABELS[c] || c}`)
    .join(', ')
  if (!conditions) return `Tooth ${props.tooth}: No conditions`
  return `Tooth ${props.tooth}: ${conditions}`
})

function surfaceAriaLabel(key, name) {
  const cond = props.surfaces[key]
  if (!cond) return `Tooth ${props.tooth} ${name}: No condition`
  return `Tooth ${props.tooth} ${name}: ${CONDITION_LABELS[cond] || cond}`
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
/* Whole-tooth highlight: hovering any part dims all surfaces */
svg.highlight-all:hover path,
svg.highlight-all:hover circle:not([pointer-events="none"]) {
  filter: brightness(0.85);
  cursor: pointer;
}
/* Whole-tooth overlay fill follows hover */
svg.cursor-pointer:hover .whole-tooth-fill,
svg.cursor-pointer:hover .whole-tooth-icon {
  filter: brightness(0.85);
  cursor: pointer;
}
/* Focus ring for keyboard navigation */
svg path:focus,
svg circle:focus {
  outline: 2px solid var(--tblr-primary);
  outline-offset: 1px;
}
svg path:focus:not(:focus-visible),
svg circle:focus:not(:focus-visible) {
  outline: none;
}
</style>
