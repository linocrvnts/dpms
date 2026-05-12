<template>
  <div class="card card-sm cursor-pointer" @click="$emit('expand')" role="button" tabindex="0"
       @keydown.enter.prevent="$emit('expand')">
    <div class="card-status-start bg-success"></div>
    <div class="card-body py-2 px-3 d-flex align-items-center">
      <div class="flex-fill">
        <div class="fw-medium">{{ formatTime(slot.startTime) }} – {{ formatTime(slot.endTime) }}</div>
        <div class="text-secondary small">{{ dateLabel }} · {{ duration }} min</div>
      </div>
      <i class="ti ti-chevron-down text-secondary"></i>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'

const props = defineProps({
  slot:     { type: Object, required: true },
  date:     { type: String, default: '' },
  duration: { type: Number, default: 30 },
})

defineEmits(['expand'])

const dateLabel = computed(() => {
  if (!props.date) return ''
  const d = new Date(props.date + 'T00:00:00')
  return d.toLocaleDateString('en-PH', { weekday: 'short', month: 'short', day: 'numeric', year: 'numeric' })
})

function formatTime(time) {
  if (!time) return ''
  const parts = time.split(':')
  const h = parseInt(parts[0])
  const m = (parts[1] ?? '00').padStart(2, '0')
  const ampm = h >= 12 ? 'PM' : 'AM'
  const h12  = h % 12 || 12
  return `${h12}:${m} ${ampm}`
}
</script>
