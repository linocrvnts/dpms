<template>
  <div>
    <!-- Shared SVG pattern defs for legend swatches -->
    <svg width="0" height="0" style="position:absolute" aria-hidden="true">
      <defs>
        <pattern id="legend-hatch" patternUnits="userSpaceOnUse" width="4" height="4" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="4" stroke="rgba(255,255,255,0.7)" stroke-width="1"/>
        </pattern>
        <pattern id="legend-cross" patternUnits="userSpaceOnUse" width="5" height="5">
          <line x1="0" y1="5" x2="5" y2="0" stroke="rgba(255,255,255,0.7)" stroke-width="0.8"/>
          <line x1="2.5" y1="5" x2="5" y2="2.5" stroke="rgba(255,255,255,0.5)" stroke-width="0.5"/>
        </pattern>
        <pattern id="legend-dots" patternUnits="userSpaceOnUse" width="4" height="4">
          <circle cx="2" cy="2" r="0.8" fill="rgba(255,255,255,0.7)"/>
        </pattern>
        <pattern id="legend-vlines" patternUnits="userSpaceOnUse" width="3" height="3">
          <line x1="1.5" y1="0" x2="1.5" y2="3" stroke="rgba(255,255,255,0.7)" stroke-width="0.6"/>
        </pattern>
        <pattern id="legend-hlines" patternUnits="userSpaceOnUse" width="4" height="4">
          <line x1="0" y1="2" x2="4" y2="2" stroke="rgba(255,255,255,0.7)" stroke-width="0.7"/>
        </pattern>
        <pattern id="legend-squares" patternUnits="userSpaceOnUse" width="5" height="5">
          <rect x="1" y="1" width="3" height="3" fill="none" stroke="rgba(255,255,255,0.7)" stroke-width="0.5"/>
        </pattern>
        <pattern id="legend-vdash" patternUnits="userSpaceOnUse" width="4" height="6">
          <line x1="2" y1="0" x2="2" y2="3" stroke="rgba(255,255,255,0.7)" stroke-width="0.8"/>
        </pattern>
        <pattern id="legend-ddots" patternUnits="userSpaceOnUse" width="5" height="5" patternTransform="rotate(45)">
          <circle cx="2.5" cy="2.5" r="0.7" fill="rgba(255,255,255,0.7)"/>
        </pattern>
        <pattern id="legend-hdash" patternUnits="userSpaceOnUse" width="6" height="4">
          <line x1="0" y1="2" x2="3" y2="2" stroke="rgba(255,255,255,0.7)" stroke-width="0.8"/>
        </pattern>
      </defs>
    </svg>

    <!-- Condition picker / Legend — clickable in edit mode, passive in readonly -->
    <div class="mb-4">
      <div class="subheader mb-2">{{ readonly ? 'Legend' : 'Active Condition' }}</div>
      <div class="condition-grid">
        <button v-for="c in CONDITIONS" :key="c.key"
                type="button"
                class="condition-swatch"
                :class="{ active: !readonly && activeCondition === c.key, readonly: readonly }"
                :title="c.hint || c.label"
                :disabled="readonly"
                @click="!readonly && (activeCondition = c.key)">
          <svg width="18" height="18" viewBox="0 0 18 18" class="legend-swatch" :aria-label="c.label">
            <rect x="0" y="0" width="18" height="18" rx="9"
                  :fill="`var(--tblr-${c.color})`" />
            <!-- Pattern overlay -->
            <rect v-if="c.pattern" x="0" y="0" width="18" height="18" rx="9"
                  :fill="c.pattern" />
            <!-- Crown icon -->
            <template v-if="c.icon === 'crown'">
              <path d="M4 14 L6 7 L8 10 L9 4 L10 10 L12 7 L14 14 Z"
                    fill="none" stroke="#fff" stroke-width="1.5" stroke-linejoin="round"/>
            </template>
            <!-- Crack icon (fractured) -->
            <template v-if="c.icon === 'crack'">
              <path d="M9 2 L10.5 6 L7.5 9 L10.5 12 L9 16"
                    fill="none" stroke="#fff" stroke-width="1.5" stroke-linejoin="miter" stroke-linecap="square"/>
            </template>
            <!-- RCT icon (endo file) -->
            <template v-if="c.icon === 'rct'">
              <rect x="7" y="3" width="4" height="6" rx="0.5" fill="#fff"/>
              <path d="M8.5 9 L9.5 9 L9.2 16 L8.8 16 Z" fill="#fff"/>
            </template>
            <!-- Implant icon (screw) -->
            <template v-if="c.icon === 'implant'">
              <path d="M7.5 3 L10.5 3 L10 15 L8 15 Z"
                    fill="none" stroke="#fff" stroke-width="1" stroke-linejoin="round"/>
              <line x1="7" y1="6" x2="11" y2="6" stroke="#fff" stroke-width="0.8" stroke-linecap="round"/>
              <line x1="7.3" y1="9" x2="10.7" y2="9" stroke="#fff" stroke-width="0.8" stroke-linecap="round"/>
              <line x1="7.6" y1="12" x2="10.4" y2="12" stroke="#fff" stroke-width="0.8" stroke-linecap="round"/>
              <path d="M8 15 L9 17 L10 15" fill="none" stroke="#fff" stroke-width="1" stroke-linejoin="round"/>
            </template>
            <!-- FPD icon (bridge connector) -->
            <template v-if="c.icon === 'fpd'">
              <line x1="2" y1="9" x2="16" y2="9" stroke="#fff" stroke-width="1.5" stroke-linecap="round"/>
              <circle cx="3" cy="9" r="1.5" fill="#fff"/>
              <circle cx="15" cy="9" r="1.5" fill="#fff"/>
            </template>
            <!-- X for missing -->
            <template v-if="c.key === 'missing'">
              <line x1="4" y1="4" x2="14" y2="14" stroke="rgba(255,255,255,0.8)" stroke-width="2"/>
              <line x1="14" y1="4" x2="4" y2="14" stroke="rgba(255,255,255,0.8)" stroke-width="2"/>
            </template>
          </svg>
          <span class="swatch-label">{{ c.label }}</span>
        </button>
        <!-- Clear (edit mode only) -->
        <button v-if="!readonly" type="button"
                class="condition-swatch condition-swatch-clear"
                :class="{ active: activeCondition === null }"
                @click="activeCondition = null">
          <svg width="18" height="18" viewBox="0 0 18 18" class="legend-swatch" aria-label="Clear">
            <circle cx="9" cy="9" r="8" fill="none" stroke="currentColor" stroke-width="1.5" stroke-dasharray="3,2"/>
          </svg>
          <span class="swatch-label">Clear</span>
        </button>
      </div>
      <div v-if="!readonly" class="form-hint mt-2">
        Surface conditions apply per surface. Tooth conditions (crown, missing, RCT, implant, FPD) apply to the whole tooth. Click again to clear.
        <span class="d-none d-md-inline">Long-press or right-click a tooth to zoom in.</span>
        <span class="d-md-none">Long-press a tooth to zoom in for easier targeting.</span>
      </div>
    </div>

    <!--
      FDI Four-Quadrant Odontogram
      ┌─────────────────────┬─────────────────────┐
      │  Q1: 55→51 / 18→11  │  Q2: 61→65 / 21→28  │  ← upper
      ├─────────────────────┼─────────────────────┤
      │  Q4: 85→81 / 48→41  │  Q3: 71→75 / 31→38  │  ← lower
      └─────────────────────┴─────────────────────┘
    -->
    <div class="dental-chart-wrap">
    <div class="dental-chart-grid">

      <!-- ── Q1: upper right ──────────────────────────────────────────── -->
      <div class="quadrant quadrant-q1">
        <div class="quadrant-label">Upper right (Q1)</div>
        <!-- Deciduous row (numbers above, teeth below) -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q1_DEC" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
          </div>
        </div>
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q1_PERM" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
          </div>
        </div>
      </div>

      <!-- ── Q2: upper left ───────────────────────────────────────────── -->
      <div class="quadrant quadrant-q2">
        <div class="quadrant-label">Upper left (Q2)</div>
        <!-- Deciduous row -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q2_DEC" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
          </div>
        </div>
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q2_PERM" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
          </div>
        </div>
      </div>

      <!-- ── Q4: lower right ──────────────────────────────────────────── -->
      <div class="quadrant quadrant-q4">
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q4_PERM" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <!-- Deciduous row -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q4_DEC" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <div class="quadrant-label quadrant-label-bottom">Lower right (Q4)</div>
      </div>

      <!-- ── Q3: lower left ───────────────────────────────────────────── -->
      <div class="quadrant quadrant-q3">
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q3_PERM" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <!-- Deciduous row -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q3_DEC" :key="n" class="tooth-cell"
               @contextmenu.prevent="openZoom(n)"
               @touchstart="startLongPress(n, $event)" @touchend="cancelLongPress" @touchmove="cancelLongPress">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" :highlight-all="isWholeToothCondition" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <div class="quadrant-label quadrant-label-bottom">Lower left (Q3)</div>
      </div>

    </div><!-- /dental-chart-grid -->
    </div><!-- /dental-chart-wrap -->

    <!-- Undo/Redo toolbar (edit mode only) -->
    <div v-if="!readonly" class="d-flex align-items-center gap-2 mt-3">
      <button type="button" class="btn btn-sm btn-ghost-secondary"
              :disabled="!canUndo" @click="undo" title="Undo (Ctrl+Z)">
        <i class="icon ti ti-arrow-back-up me-1"></i>Undo
      </button>
      <button type="button" class="btn btn-sm btn-ghost-secondary"
              :disabled="!canRedo" @click="redo" title="Redo (Ctrl+Shift+Z)">
        <i class="icon ti ti-arrow-forward-up me-1"></i>Redo
      </button>
      <span v-if="canUndo" class="text-secondary small ms-1">
        {{ undoStack.length }} change{{ undoStack.length === 1 ? '' : 's' }}
      </span>
    </div>

    <!-- Notes -->
    <div class="mt-4">
      <label class="form-label" for="chart-notes">Chart notes</label>
      <textarea class="form-control" id="chart-notes" rows="3"
                :value="notes" @input="$emit('update:notes', $event.target.value)"
                :readonly="readonly"
                placeholder="Clinical observations, treatment notes…"></textarea>
    </div>

    <!-- ── Tooth Zoom Modal ──────────────────────────────────────────────── -->
    <AppModal v-model="zoomOpen" id="tooth-zoom-modal" :title="`Tooth ${zoomTooth}`" size="sm">
      <div class="d-flex flex-column align-items-center">
        <!-- Enlarged tooth SVG -->
        <div class="tooth-zoom-svg mb-3">
          <ToothSvg :tooth="zoomTooth" :surfaces="chart[zoomTooth] || {}"
                    @click-surface="onZoomSurface($event)" :readonly="readonly" />
        </div>
        <!-- Surface labels with current conditions -->
        <div class="w-100">
          <table class="table table-sm table-vcenter mb-0">
            <tbody>
              <tr v-for="s in SURFACE_LABELS" :key="s.key">
                <td class="text-secondary" style="width:40%">{{ s.label }} ({{ s.key }})</td>
                <td>
                  <span v-if="zoomToothSurfaces[s.key]"
                        class="badge"
                        :class="`bg-${conditionColor(zoomToothSurfaces[s.key])}-lt`">
                    {{ conditionLabel(zoomToothSurfaces[s.key]) }}
                  </span>
                  <span v-else class="text-secondary">—</span>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
      <template #footer-actions>
        <button type="button" class="btn btn-primary" @click="zoomOpen = false">Done</button>
      </template>
    </AppModal>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onBeforeUnmount } from 'vue'
import ToothSvg from './ToothSvg.vue'
import AppModal from '@/components/ui/AppModal.vue'

const props = defineProps({
  chart:      { type: Object,  required: true },
  notes:      { type: String,  default: ''    },
  readonly:   { type: Boolean, default: false },
})
const emit = defineEmits(['update:notes'])

// ── FDI tooth numbers ─────────────────────────────────────────────────────────
// Permanent — displayed right-to-left within each quadrant (toward midline)
const Q1_PERM = [18, 17, 16, 15, 14, 13, 12, 11]  // upper right
const Q2_PERM = [21, 22, 23, 24, 25, 26, 27, 28]  // upper left
const Q3_PERM = [31, 32, 33, 34, 35, 36, 37, 38]  // lower left
const Q4_PERM = [48, 47, 46, 45, 44, 43, 42, 41]  // lower right

// Deciduous
const Q1_DEC = [55, 54, 53, 52, 51]  // upper right
const Q2_DEC = [61, 62, 63, 64, 65]  // upper left
const Q3_DEC = [71, 72, 73, 74, 75]  // lower left
const Q4_DEC = [85, 84, 83, 82, 81]  // lower right

// ── Conditions ────────────────────────────────────────────────────────────────
const CONDITIONS = [
  // ── Destructive / needs attention (red group) ─────────────────────────────
  { key: 'caries',    label: 'Caries',    color: 'red',      scope: 'surface', pattern: 'url(#legend-hatch)',  badge: null },
  { key: 'fractured', label: 'Fractured', color: 'pink',     scope: 'surface', pattern: null,                  badge: null, icon: 'crack' },
  { key: 'observe',   label: 'Observe',   color: 'orange',   scope: 'surface', pattern: 'url(#legend-dots)',   badge: null },
  // ── Restorative / treatment done (blue group) ─────────────────────────────
  { key: 'restored',  label: 'Restored',  color: 'blue',     scope: 'surface', pattern: null,                  badge: null },
  { key: 'crown',     label: 'Crown',     color: 'azure',    scope: 'tooth',   pattern: null,                  badge: null, icon: 'crown' },
  { key: 'rct',       label: 'RCT',       color: 'indigo',   scope: 'tooth',   pattern: null,                  badge: null, icon: 'rct', hint: 'Root canal treated' },
  { key: 'veneer',    label: 'Veneer',    color: 'cyan',     scope: 'surface', pattern: 'url(#legend-vlines)', badge: null },
  { key: 'sealant',   label: 'Sealant',   color: 'teal',     scope: 'surface', pattern: 'url(#legend-hlines)', badge: null },
  { key: 'onlay_inlay', label: 'Onlay/Inlay', color: 'purple', scope: 'surface', pattern: 'url(#legend-squares)', badge: null },
  // ── Structural / neutral ──────────────────────────────────────────────────
  { key: 'missing',   label: 'Missing',   color: 'gray-500', scope: 'tooth',   pattern: null,                  badge: null },
  { key: 'implant',   label: 'Implant',   color: 'green',    scope: 'tooth',   pattern: null,                  badge: null, icon: 'implant' },
  { key: 'fpd',       label: 'FPD',       color: 'yellow',   scope: 'tooth',   pattern: 'url(#legend-hdash)',  badge: null, icon: 'fpd', hint: 'Fixed partial denture' },
]

const SURFACES = ['O', 'B', 'L', 'M', 'D']

const SURFACE_LABELS = [
  { key: 'O', label: 'Occlusal' },
  { key: 'B', label: 'Buccal' },
  { key: 'L', label: 'Lingual' },
  { key: 'M', label: 'Mesial' },
  { key: 'D', label: 'Distal' },
]

// ── State ─────────────────────────────────────────────────────────────────────
const activeCondition = ref('caries')

// Whether the active condition applies to the whole tooth (for hover highlight)
const isWholeToothCondition = computed(() => {
  if (!activeCondition.value) return false
  const condDef = CONDITIONS.find(c => c.key === activeCondition.value)
  return condDef?.scope === 'tooth'
})

// ── Undo/Redo ─────────────────────────────────────────────────────────────────
const MAX_HISTORY = 50
const undoStack = ref([])  // Array of JSON snapshots (before each change)
const redoStack = ref([])

const canUndo = computed(() => undoStack.value.length > 0)
const canRedo = computed(() => redoStack.value.length > 0)

function pushUndo() {
  undoStack.value.push(JSON.stringify(props.chart))
  if (undoStack.value.length > MAX_HISTORY) undoStack.value.shift()
  // Any new action clears the redo stack
  redoStack.value = []
}

function undo() {
  if (!canUndo.value) return
  // Save current state to redo
  redoStack.value.push(JSON.stringify(props.chart))
  // Restore previous state
  const prev = JSON.parse(undoStack.value.pop())
  Object.keys(props.chart).forEach(k => delete props.chart[k])
  Object.assign(props.chart, prev)
}

function redo() {
  if (!canRedo.value) return
  // Save current state to undo
  undoStack.value.push(JSON.stringify(props.chart))
  // Restore redo state
  const next = JSON.parse(redoStack.value.pop())
  Object.keys(props.chart).forEach(k => delete props.chart[k])
  Object.assign(props.chart, next)
}

// Keyboard shortcuts for undo/redo
function onKeydown(e) {
  if (props.readonly) return
  const isMeta = e.metaKey || e.ctrlKey
  if (isMeta && e.key === 'z' && !e.shiftKey) {
    e.preventDefault()
    undo()
  } else if (isMeta && e.key === 'z' && e.shiftKey) {
    e.preventDefault()
    redo()
  } else if (isMeta && e.key === 'y') {
    e.preventDefault()
    redo()
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onBeforeUnmount(() => window.removeEventListener('keydown', onKeydown))

// ── Tooth Zoom Modal ──────────────────────────────────────────────────────────
const zoomOpen  = ref(false)
const zoomTooth = ref(11)

// Long-press detection for mobile (500ms threshold)
let longPressTimer = null

function startLongPress(tooth, event) {
  if (props.readonly) return
  longPressTimer = setTimeout(() => {
    openZoom(tooth)
    // Prevent the subsequent click from firing
    event.target.addEventListener('click', preventClick, { once: true, capture: true })
  }, 500)
}

function cancelLongPress() {
  if (longPressTimer) {
    clearTimeout(longPressTimer)
    longPressTimer = null
  }
}

function preventClick(e) {
  e.stopPropagation()
  e.preventDefault()
}

function openZoom(tooth) {
  if (props.readonly) return
  zoomTooth.value = tooth
  zoomOpen.value  = true
}

const zoomToothSurfaces = computed(() => props.chart[zoomTooth.value] || {})

function onZoomSurface(surface) {
  onSurface(zoomTooth.value, surface)
}

function conditionColor(key) {
  const c = CONDITIONS.find(x => x.key === key)
  return c ? c.color : 'secondary'
}

function conditionLabel(key) {
  const c = CONDITIONS.find(x => x.key === key)
  return c ? c.label : key
}

// ── Surface click ─────────────────────────────────────────────────────────────
function onSurface(tooth, surface) {
  if (props.readonly) return

  const cond = activeCondition.value

  if (cond === null) {
    // Eraser — clear only the clicked surface, not the whole tooth
    if (!props.chart[tooth]) return
    pushUndo()
    delete props.chart[tooth][surface]
    if (Object.keys(props.chart[tooth]).length === 0) delete props.chart[tooth]
    return
  }

  const condDef = CONDITIONS.find(c => c.key === cond)

  if (condDef?.scope === 'tooth') {
    const alreadySet = props.chart[tooth] && Object.values(props.chart[tooth]).includes(cond)
    if (alreadySet) {
      // Toggle off — remove whole-tooth condition
      pushUndo()
      delete props.chart[tooth]
    } else {
      // Check if tooth has existing surface-level data that would be overwritten
      const hasExistingSurfaces = props.chart[tooth] && Object.keys(props.chart[tooth]).length > 0
      if (hasExistingSurfaces) {
        const existingConditions = [...new Set(Object.values(props.chart[tooth]))]
          .map(k => conditionLabel(k))
          .join(', ')
        if (!window.confirm(
          `Tooth ${tooth} has existing conditions (${existingConditions}). ` +
          `Applying "${condDef.label}" will replace all surface data. Continue?`
        )) {
          return
        }
      }
      pushUndo()
      props.chart[tooth] = {}
      for (const s of SURFACES) props.chart[tooth][s] = cond
    }
  } else {
    pushUndo()
    if (isToothCondition(tooth)) delete props.chart[tooth]
    if (!props.chart[tooth]) props.chart[tooth] = {}
    if (props.chart[tooth][surface] === cond) {
      delete props.chart[tooth][surface]
      if (Object.keys(props.chart[tooth]).length === 0) delete props.chart[tooth]
    } else {
      props.chart[tooth][surface] = cond
    }
  }
}

function isToothCondition(tooth) {
  if (!props.chart[tooth]) return false
  const vals = Object.values(props.chart[tooth])
  return vals.length > 0 && vals.every(v => CONDITIONS.find(c => c.scope === 'tooth' && c.key === v))
}
</script>

<style scoped>
/* ── Scroll wrapper for mobile ───────────────────────────────────────────── */
.dental-chart-wrap {
  overflow-x: auto;
  -webkit-overflow-scrolling: touch;
}

/* ── Four-quadrant grid ───────────────────────────────────────────────────── */
.dental-chart-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  grid-template-rows: auto auto;
  min-width: 760px; /* prevents collapse before scroll kicks in */
}

.quadrant {
  padding: 6px 8px;
  position: relative;
}

/* Vertical midline: right border on Q1 and Q4 */
.quadrant-q1,
.quadrant-q4 {
  border-right: 2px solid var(--tblr-border-color);
}

/* Horizontal midline: bottom border on Q1 and Q2 */
.quadrant-q1,
.quadrant-q2 {
  border-bottom: 2px solid var(--tblr-border-color);
  padding-bottom: 8px;
}

.quadrant-q4,
.quadrant-q3 {
  padding-top: 8px;
}

/* Q1/Q4: teeth flow right→left (toward midline = right edge of quadrant) */
.quadrant-q1 .tooth-row,
.quadrant-q4 .tooth-row {
  justify-content: flex-end;
}

/* Q2/Q3: teeth flow left→right (toward midline = left edge of quadrant) */
.quadrant-q2 .tooth-row,
.quadrant-q3 .tooth-row {
  justify-content: flex-start;
}

/* ── Quadrant labels ─────────────────────────────────────────────────────── */
.quadrant-label {
  font-size: 9px;
  font-weight: var(--tblr-font-weight-medium);
  text-transform: uppercase;
  letter-spacing: .04em;
  color: var(--tblr-secondary);
  margin-bottom: 4px;
  text-align: right; /* Q1: label right-aligned toward midline */
}

.quadrant-q2 .quadrant-label {
  text-align: left;
}

.quadrant-label-bottom {
  margin-bottom: 0;
  margin-top: 4px;
  text-align: right;
}

.quadrant-q3 .quadrant-label-bottom {
  text-align: left;
}

/* ── Tooth rows ──────────────────────────────────────────────────────────── */
.tooth-row {
  display: flex;
  gap: 2px;
  margin-bottom: 2px;
}

.tooth-row-deciduous {
  opacity: 0.8;
}

/* ── Tooth cells ─────────────────────────────────────────────────────────── */
.tooth-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  width: 48px;
  flex-shrink: 0;
}

.tooth-row-deciduous .tooth-cell {
  width: 40px;
}

.tooth-num {
  font-size: 9px;
  color: var(--tblr-secondary);
  line-height: 1.2;
  text-align: center;
  width: 100%;
}

.tooth-num-top    { margin-bottom: 1px; }
.tooth-num-bottom { margin-top: 1px; }

/* ── Tooth zoom modal ────────────────────────────────────────────────────── */
.tooth-zoom-svg {
  width: 160px;
  height: 160px;
}

/* ── Legend / Condition picker ─────────────────────────────────────────── */
.condition-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
  gap: 6px;
}

.condition-swatch {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px 4px 4px;
  border-radius: 999px;
  border: 1px solid var(--tblr-border-color);
  background: var(--tblr-bg-surface);
  cursor: pointer;
  transition: border-color 0.15s, background-color 0.15s;
}

.condition-swatch:hover:not(:disabled):not(.active) {
  background: var(--tblr-bg-surface-secondary);
}

.condition-swatch.active {
  background: var(--tblr-primary-lt);
}

.condition-swatch.readonly {
  cursor: default;
  pointer-events: none;
}

.condition-swatch:disabled {
  opacity: 1;
}

.swatch-label {
  font-size: 0.75rem;
  color: var(--tblr-secondary);
}

.condition-swatch.active .swatch-label {
  color: var(--tblr-body-color);
  font-weight: 500;
}

.legend-swatch {
  flex-shrink: 0;
}

.condition-swatch-clear {
  color: var(--tblr-border-color);
}

.condition-swatch-clear.active {
  color: var(--tblr-primary);
}
</style>
