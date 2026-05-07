<template>
  <div>
    <!-- Legend — readonly mode only -->
    <div v-if="readonly" class="d-flex flex-wrap gap-2 mb-4">
      <div v-for="c in CONDITIONS" :key="c.key"
           class="d-flex align-items-center gap-2">
        <span class="legend" :style="{ background: `var(--tblr-${c.color})` }"></span>
        <span class="text-secondary small">{{ c.label }}</span>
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
          <div v-for="n in Q1_DEC" :key="n" class="tooth-cell">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
          </div>
        </div>
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q1_PERM" :key="n" class="tooth-cell">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
          </div>
        </div>
      </div>

      <!-- ── Q2: upper left ───────────────────────────────────────────── -->
      <div class="quadrant quadrant-q2">
        <div class="quadrant-label">Upper left (Q2)</div>
        <!-- Deciduous row -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q2_DEC" :key="n" class="tooth-cell">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
          </div>
        </div>
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q2_PERM" :key="n" class="tooth-cell">
            <div class="tooth-num tooth-num-top">{{ n }}</div>
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
          </div>
        </div>
      </div>

      <!-- ── Q4: lower right ──────────────────────────────────────────── -->
      <div class="quadrant quadrant-q4">
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q4_PERM" :key="n" class="tooth-cell">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <!-- Deciduous row -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q4_DEC" :key="n" class="tooth-cell">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <div class="quadrant-label quadrant-label-bottom">Lower right (Q4)</div>
      </div>

      <!-- ── Q3: lower left ───────────────────────────────────────────── -->
      <div class="quadrant quadrant-q3">
        <!-- Permanent row -->
        <div class="tooth-row tooth-row-permanent">
          <div v-for="n in Q3_PERM" :key="n" class="tooth-cell">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <!-- Deciduous row -->
        <div class="tooth-row tooth-row-deciduous">
          <div v-for="n in Q3_DEC" :key="n" class="tooth-cell">
            <ToothSvg :tooth="n" :surfaces="chart[n] || {}"
                      @click-surface="onSurface(n, $event)" :readonly="readonly" />
            <div class="tooth-num tooth-num-bottom">{{ n }}</div>
          </div>
        </div>
        <div class="quadrant-label quadrant-label-bottom">Lower left (Q3)</div>
      </div>

    </div><!-- /dental-chart-grid -->
    </div><!-- /dental-chart-wrap -->

    <!-- Active condition picker -->
    <div v-if="!readonly" class="mt-4">
      <div class="subheader mb-2">Active condition</div>
      <div class="d-flex flex-wrap gap-2">
        <button v-for="c in CONDITIONS" :key="c.key"
                type="button"
                class="btn btn-sm"
                :class="activeCondition === c.key ? `btn-${c.color}` : 'btn-ghost-secondary'"
                :title="c.hint || undefined"
                @click="activeCondition = c.key">
          <span class="legend me-1"
                :style="{
                  background: `var(--tblr-${c.color})`,
                  border: activeCondition === c.key ? 'none' : undefined
                }"></span>
          {{ c.label }}
        </button>
        <button type="button"
                class="btn btn-sm"
                :class="activeCondition === null ? 'btn-danger' : 'btn-ghost-secondary'"
                @click="activeCondition = null">
          <i class="icon ti ti-eraser me-1"></i>Eraser
        </button>
      </div>
      <div class="form-hint mt-2">
        Surface conditions (decay, filled, etc.) apply per surface. Tooth conditions (crown, missing, RCT, implant, bridge) apply to the whole tooth. Click again to clear.
      </div>
    </div>

    <!-- Notes -->
    <div class="mt-4">
      <label class="form-label" for="chart-notes">Chart notes</label>
      <textarea class="form-control" id="chart-notes" rows="3"
                :value="notes" @input="$emit('update:notes', $event.target.value)"
                :readonly="readonly"
                placeholder="Clinical observations, treatment notes…"></textarea>
    </div>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import ToothSvg from './ToothSvg.vue'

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
  { key: 'decay',     label: 'Decay',     color: 'red',    scope: 'surface' },
  { key: 'fractured', label: 'Fractured', color: 'pink',   scope: 'surface' },
  { key: 'watch',     label: 'Watch',     color: 'orange', scope: 'surface' },
  // ── Restorative / treatment done (blue group) ─────────────────────────────
  { key: 'filled',    label: 'Filled',    color: 'blue',   scope: 'surface' },
  { key: 'crown',     label: 'Crown',     color: 'azure',  scope: 'tooth'   },
  { key: 'rct',       label: 'RCT',       color: 'indigo', scope: 'tooth',   hint: 'Root canal treated' },
  { key: 'veneer',    label: 'Veneer',    color: 'cyan',   scope: 'surface' },
  { key: 'sealant',   label: 'Sealant',   color: 'teal',   scope: 'surface' },
  // ── Structural / neutral ──────────────────────────────────────────────────
  { key: 'missing',   label: 'Missing',   color: 'gray-500', scope: 'tooth' },
  { key: 'implant',   label: 'Implant',   color: 'green',  scope: 'tooth'   },
  { key: 'bridge',    label: 'Bridge',    color: 'yellow', scope: 'tooth'   },
]

const SURFACES = ['O', 'B', 'L', 'M', 'D']

// ── State ─────────────────────────────────────────────────────────────────────
const activeCondition = ref('decay')

// ── Surface click ─────────────────────────────────────────────────────────────
function onSurface(tooth, surface) {
  if (props.readonly) return

  const cond = activeCondition.value

  if (cond === null) {
    delete props.chart[tooth]
    return
  }

  const condDef = CONDITIONS.find(c => c.key === cond)

  if (condDef?.scope === 'tooth') {
    const alreadySet = props.chart[tooth] && Object.values(props.chart[tooth]).includes(cond)
    if (alreadySet) {
      delete props.chart[tooth]
    } else {
      props.chart[tooth] = {}
      for (const s of SURFACES) props.chart[tooth][s] = cond
    }
  } else {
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
</style>
