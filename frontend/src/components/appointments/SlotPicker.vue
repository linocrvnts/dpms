<template>
  <div class="slot-picker">
    <!-- Loading -->
    <div v-if="loading" class="text-center text-secondary py-3">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading slots…
    </div>

    <!-- Prerequisites not met -->
    <div v-else-if="!ready" class="text-center text-secondary py-3">
      <i class="ti ti-calendar-event" style="font-size:1.5rem;opacity:.3;"></i>
      <div class="mt-1 small">Select a date and branch to see available time slots.</div>
    </div>

    <!-- Empty -->
    <div v-else-if="!slots || slots.length === 0" class="text-center text-secondary py-3">
      <i class="ti ti-calendar-off" style="font-size:1.5rem;opacity:.3;"></i>
      <div class="mt-1 small">No available slots. Try a different date or duration.</div>
    </div>

    <!-- Single continuous slot grid -->
    <template v-else>
      <!-- Legend (only when non-available states exist) -->
      <div v-if="hasStateVariants" class="d-flex flex-wrap gap-3 mb-2 small text-secondary">
        <span><span class="badge bg-secondary-lt">&nbsp;</span> Available</span>
        <span v-if="hasNearConflict"><span class="badge bg-warning-lt">&nbsp;</span> Tight</span>
        <span v-if="hasConflicting"><span class="badge bg-danger-lt">&nbsp;</span> Overlapping</span>
        <span class="ms-auto fst-italic">Overlapping times can still be booked.</span>
      </div>

      <div class="slot-scroll">
        <template v-for="item in flatItems" :key="item.id">
          <!-- Period label row -->
          <div v-if="item.type === 'label'" class="slot-label">
            <i class="ti" :class="item.icon" style="font-size:.85rem;opacity:.45;"></i>
            <span>{{ item.text }}</span>
          </div>
          <!-- Slot button -->
          <button
            v-else
            type="button"
            class="btn btn-sm slot-btn"
            :class="slotClass(item.slot)"
            @click="select(item.slot)"
          >
            {{ formatTime(item.slot.startTime) }}
          </button>
        </template>
      </div>

      <!-- Inline overlap info when a conflicting slot is selected -->
      <div v-if="selectedOverlapInfo" class="alert alert-info mt-2 mb-0 py-2 px-3" role="alert">
        <div class="d-flex align-items-start gap-2">
          <i class="ti ti-info-circle mt-1" style="flex-shrink:0;"></i>
          <div class="small">{{ selectedOverlapInfo }}</div>
        </div>
      </div>
    </template>
  </div>
</template>

<script setup>
import { computed } from 'vue'

const props = defineProps({
  slots:      { type: Array, default: () => [] },
  modelValue: { type: Object, default: null },
  loading:    { type: Boolean, default: false },
  ready:      { type: Boolean, default: false },
})

const emit = defineEmits(['update:modelValue'])

const hasNearConflict  = computed(() => props.slots.some(s => s.state === 'near_conflict'))
const hasConflicting   = computed(() => props.slots.some(s => s.state === 'conflicting'))
const hasStateVariants = computed(() => hasNearConflict.value || hasConflicting.value)

const PERIODS = [
  { key: 'morning',   label: 'Morning',   icon: 'ti-sunrise',  min: 0,  max: 11 },
  { key: 'afternoon', label: 'Afternoon', icon: 'ti-sun',      min: 12, max: 16 },
  { key: 'evening',   label: 'Evening',   icon: 'ti-moon',     min: 17, max: 23 },
]

const flatItems = computed(() => {
  if (!props.slots || props.slots.length === 0) return []

  const items = []
  const emitted = new Set()
  let periodIdx = 0

  for (const slot of props.slots) {
    const hour = parseInt(slot.startTime.split(':')[0])

    while (periodIdx < PERIODS.length && hour > PERIODS[periodIdx].max) {
      periodIdx++
    }

    if (periodIdx < PERIODS.length && !emitted.has(periodIdx)) {
      if (hour >= PERIODS[periodIdx].min && hour <= PERIODS[periodIdx].max) {
        const p = PERIODS[periodIdx]
        items.push({ type: 'label', id: `label-${p.key}`, text: p.label, icon: p.icon })
        emitted.add(periodIdx)
      }
    }

    items.push({ type: 'slot', id: `slot-${slot.startTime}`, slot })
  }

  return items
})

/** Informational message when the selected slot overlaps existing appointments. */
const selectedOverlapInfo = computed(() => {
  if (!props.modelValue) return null
  const slot = props.slots.find(
    s => s.startTime === props.modelValue.startTime && s.endTime === props.modelValue.endTime
  )
  if (!slot) return null
  if (slot.state === 'conflicting') {
    const names = (slot.overlaps ?? [])
      .map(o => [o.patientName, o.dentistName].filter(Boolean).join(' — '))
      .join(', ')
    return names
      ? `Overlaps with: ${names}. This is shown for awareness — the booking will proceed normally.`
      : 'This time overlaps with another appointment. Shown for awareness only.'
  }
  if (slot.state === 'near_conflict') {
    return 'This slot is close to an adjacent appointment. Shown for awareness only.'
  }
  return null
})

function isSelected(slot) {
  return props.modelValue
    && props.modelValue.startTime === slot.startTime
    && props.modelValue.endTime === slot.endTime
}

function slotClass(slot) {
  if (isSelected(slot)) return 'btn-primary'
  if (slot.state === 'conflicting') return 'btn-outline-danger'
  if (slot.state === 'near_conflict') return 'btn-outline-warning'
  return 'btn-outline-secondary'
}

/**
 * Format a time string ("HH:MM" or "HH:MM:SS") to 12-hour display.
 */
function formatTime(time) {
  if (!time) return ''
  const parts = time.split(':')
  const h = parseInt(parts[0])
  const m = (parts[1] ?? '00').padStart(2, '0')
  const ampm = h >= 12 ? 'PM' : 'AM'
  const h12 = h % 12 || 12
  return `${h12}:${m} ${ampm}`
}

function select(slot) {
  emit('update:modelValue', { startTime: slot.startTime, endTime: slot.endTime })
}
</script>

<style scoped>
.slot-scroll {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(90px, 1fr));
  gap: 0.3rem;
  max-height: 280px;
  overflow-y: auto;
  padding: 0.25rem 0;
}

.slot-label {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  gap: 0.3rem;
  font-size: 0.75rem;
  font-weight: 500;
  color: var(--tblr-secondary);
  padding: 0.15rem 0;
}

.slot-label:not(:first-child) {
  margin-top: 0.2rem;
}

.slot-btn {
  width: 100%;
  white-space: nowrap;
  text-align: center;
}
</style>
