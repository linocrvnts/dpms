<template>
  <div class="time-picker" ref="rootRef">
    <!-- Trigger input -->
    <div class="input-icon" @click="toggle">
      <span class="input-icon-addon">
        <i class="icon ti ti-clock"></i>
      </span>
      <input
        type="text"
        class="form-control"
        :id="id"
        :value="displayValue"
        :placeholder="placeholder"
        :aria-label="ariaLabel || placeholder"
        readonly
        style="cursor:pointer;"
      />
    </div>

    <!-- Dropdown -->
    <div v-if="open" class="time-picker-dropdown" ref="dropdownRef">
        <div class="d-flex align-items-center gap-2 p-2">
          <!-- Hour -->
          <select class="form-select text-center"
                  :value="hour"
                  @change="onHourChange">
            <option v-for="h in HOURS" :key="h" :value="h">{{ h }}</option>
          </select>

          <span class="fw-bold text-secondary">:</span>

          <!-- Minute -->
          <select class="form-select text-center"
                  :value="minute"
                  @change="onMinuteChange">
            <option v-for="m in MINUTES" :key="m" :value="m">{{ m }}</option>
          </select>
        </div>
      </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'

const props = defineProps({
  modelValue:  { type: String, default: '' },
  placeholder: { type: String, default: 'Select time' },
  id:          { type: String, default: '' },
  ariaLabel:   { type: String, default: '' },
  step:        { type: Number, default: 15 }, // minute step
})

const emit = defineEmits(['update:modelValue'])

// ── Options ───────────────────────────────────────────────────────────────────
const HOURS = Array.from({ length: 24 }, (_, i) => String(i).padStart(2, '0'))
const MINUTES = computed(() => {
  const steps = []
  for (let m = 0; m < 60; m += props.step) {
    steps.push(String(m).padStart(2, '0'))
  }
  return steps
})

// ── State ─────────────────────────────────────────────────────────────────────
const open        = ref(false)
const rootRef     = ref(null)
const dropdownRef = ref(null)

// Parse current value
const hour = computed(() => {
  if (!props.modelValue) return '08'
  return props.modelValue.split(':')[0]?.padStart(2, '0') ?? '08'
})

const minute = computed(() => {
  if (!props.modelValue) return '00'
  const raw = props.modelValue.split(':')[1] ?? '00'
  // Snap to nearest step
  const m = parseInt(raw)
  const snapped = Math.round(m / props.step) * props.step
  return String(Math.min(snapped, 60 - props.step)).padStart(2, '0')
})

const displayValue = computed(() => {
  if (!props.modelValue) return ''
  return `${hour.value}:${minute.value}`
})

// ── Handlers ──────────────────────────────────────────────────────────────────
function toggle() {
  open.value = !open.value
}

function onHourChange(e) {
  emit('update:modelValue', `${e.target.value}:${minute.value}`)
}

function onMinuteChange(e) {
  emit('update:modelValue', `${hour.value}:${e.target.value}`)
}

// Close on outside click
function onClickOutside(e) {
  if (rootRef.value && !rootRef.value.contains(e.target)) {
    open.value = false
  }
}

onMounted(() => document.addEventListener('mousedown', onClickOutside))
onUnmounted(() => document.removeEventListener('mousedown', onClickOutside))
</script>

<style scoped>
.time-picker {
  position: relative;
}

.time-picker-dropdown {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  z-index: 1050;
  background: var(--tblr-bg-surface);
  border: var(--tblr-border-width) solid var(--tblr-border-color);
  border-radius: var(--tblr-border-radius);
  box-shadow: var(--tblr-shadow-lg, 0 4px 16px rgba(0,0,0,.12));
  min-width: 240px;
}

</style>
