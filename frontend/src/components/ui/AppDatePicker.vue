<template>
  <div class="input-icon">
    <span class="input-icon-addon">
      <i class="icon ti ti-calendar"></i>
    </span>
    <input
      ref="inputRef"
      type="text"
      class="form-control"
      :placeholder="placeholder"
      :id="id"
      :aria-label="ariaLabel || placeholder"
      readonly
    />
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted, watch } from 'vue'
import Litepicker from 'litepicker'

const props = defineProps({
  modelValue: { type: String, default: '' },
  placeholder: { type: String, default: 'Select a date' },
  id:          { type: String, default: '' },
  ariaLabel:   { type: String, default: '' },
  format:      { type: String, default: 'YYYY-MM-DD' },
})

const emit    = defineEmits(['update:modelValue'])
const inputRef = ref(null)
let picker     = null

onMounted(() => {
  picker = new Litepicker({
    element:    inputRef.value,
    format:     props.format,
    singleMode: true,
    autoApply:  true,
    // Year/month dropdowns — essential for date-of-birth fields
    // where users need to jump back decades quickly.
    dropdowns: {
      minYear:  1920,
      maxYear:  new Date().getFullYear(),
      months:   true,
      years:    'desc',
    },
    setup(p) {
      p.on('selected', (date) => {
        emit('update:modelValue', date.format(props.format))
      })
    },
  })

  // Sync initial value
  if (props.modelValue) {
    picker.setDate(props.modelValue)
  }
})

// Keep picker in sync if modelValue changes externally
watch(() => props.modelValue, (val) => {
  if (picker && val !== picker.getDate()?.format(props.format)) {
    val ? picker.setDate(val) : picker.clearSelection()
  }
})

onUnmounted(() => {
  picker?.destroy()
})
</script>
