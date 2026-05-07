<template>
  <div ref="containerRef" class="position-relative">
    <!-- Collapsed: show selected value -->
    <div
      v-if="!isOpen"
      class="input-group input-group-flat cursor-pointer"
      :class="{ 'is-invalid': !!error }"
      @click="open"
    >
      <span class="input-group-text">
        <i class="icon ti ti-search"></i>
      </span>
      <input
        type="text"
        class="form-control"
        :class="{ 'is-invalid': !!error }"
        :id="inputId"
        :value="displayLabel"
        :placeholder="placeholder"
        :disabled="disabled"
        readonly
        role="combobox"
        :aria-expanded="false"
        aria-autocomplete="list"
      />
      <span
        v-if="clearable && modelValue && !disabled"
        class="input-group-text cursor-pointer"
        @click.stop="onClear"
        role="button"
        aria-label="Clear selection"
      >
        <i class="icon ti ti-x"></i>
      </span>
    </div>

    <!-- Expanded: search input + dropdown -->
    <template v-else>
      <div class="input-group input-group-flat" :class="{ 'is-invalid': !!error }">
        <span class="input-group-text">
          <i class="icon ti ti-search"></i>
        </span>
        <input
          ref="inputRef"
          type="text"
          class="form-control"
          :class="{ 'is-invalid': !!error }"
          :id="inputId"
          :placeholder="searchPlaceholder"
          :disabled="disabled"
          v-model="searchQuery"
          role="combobox"
          :aria-expanded="true"
          aria-controls="lss-listbox"
          :aria-activedescendant="flatIndex >= 0 ? `lss-option-${flatIndex}` : undefined"
          aria-autocomplete="list"
          autocomplete="off"
        />
      </div>

      <div
        ref="dropdownRef"
        class="dropdown-menu show w-100"
        style="position: absolute; top: 100%; left: 0; z-index: 1050; max-height: 280px; overflow-y: auto;"
      >
        <div id="lss-listbox" role="listbox">
          <template v-for="(group, gi) in groups" :key="group.label">
            <!-- Group separator (skip for first group) -->
            <div v-if="gi > 0" class="dropdown-divider"></div>
            <!-- Group header -->
            <div
              class="px-3 pt-1 pb-1 text-muted"
              style="font-size: 0.675rem; letter-spacing: 0.04em; text-transform: uppercase; user-select: none;"
              role="presentation"
            >{{ group.label }}</div>
            <!-- Group items -->
            <a
              v-for="entry in group.entries"
              :key="getItemValue(entry.item)"
              :id="`lss-option-${entry.flatIdx}`"
              href="#"
              class="dropdown-item"
              :class="{ active: entry.flatIdx === flatIndex }"
              style="min-height: 38px; padding-left: 1.25rem;"
              role="option"
              :aria-selected="entry.flatIdx === flatIndex"
              @click.prevent="onSelect(entry.item)"
              @mouseenter="flatIndex = entry.flatIdx"
            >
              <slot name="option" :item="entry.item" :label="getItemLabel(entry.item)">
                {{ getItemLabel(entry.item) }}
              </slot>
            </a>
          </template>
        </div>

        <!-- Empty -->
        <div v-if="flatItems.length === 0" class="text-center text-secondary py-3">
          No matches for "{{ searchQuery }}".
        </div>

        <!-- aria-live region -->
        <div class="visually-hidden" aria-live="polite">
          {{ flatItems.length }} results available.
        </div>
      </div>
    </template>

    <!-- Validation error -->
    <div v-if="error" class="invalid-feedback d-block">{{ error }}</div>
  </div>
</template>

<script setup>
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue'

const props = defineProps({
  modelValue:        { type: [String, Number, null], default: null },
  options:           { type: Array,    required: true },
  labelField:        { type: String,   default: 'name' },
  valueField:        { type: String,   default: 'id' },
  groupField:        { type: String,   default: '' },
  labelFn:           { type: Function, default: undefined },
  placeholder:       { type: String,   default: 'Select…' },
  searchPlaceholder: { type: String,   default: 'Type to search…' },
  disabled:          { type: Boolean,  default: false },
  clearable:         { type: Boolean,  default: true },
  error:             { type: String,   default: '' },
  inputId:           { type: String,   default: undefined },
  recentIds:         { type: Array,    default: () => [] },
  recentLabel:       { type: String,   default: 'Recent' },
  groupOrder:        { type: Array,    default: () => [] },
})

const emit = defineEmits(['update:modelValue', 'select', 'clear'])

// ── Refs ────────────────────────────────────────────────────────────────────
const containerRef = ref(null)
const inputRef     = ref(null)
const dropdownRef  = ref(null)
const isOpen       = ref(false)
const flatIndex    = ref(0)
const searchQuery  = ref('')

// ── Label / Value helpers ───────────────────────────────────────────────────
function getItemLabel(item) {
  if (props.labelFn) return props.labelFn(item)
  const label = item[props.labelField]
  if (label != null && label !== '') return String(label)
  return String(item[props.valueField] ?? '')
}

function getItemValue(item) {
  return item[props.valueField] ?? item
}

// ── Display label for collapsed state ───────────────────────────────────────
const displayLabel = computed(() => {
  if (props.modelValue == null || props.modelValue === '') return ''
  const item = props.options.find(o => String(getItemValue(o)) === String(props.modelValue))
  return item ? getItemLabel(item) : ''
})

// ── Filtered options ────────────────────────────────────────────────────────
const filtered = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  if (!q) return props.options
  return props.options.filter(item => getItemLabel(item).toLowerCase().includes(q))
})

// ── Grouped + flat list ─────────────────────────────────────────────────────
// groups: [{ label, entries: [{ item, flatIdx }] }]
// flatItems: [item, item, …] — for keyboard navigation by index
const groups = computed(() => {
  const items = filtered.value
  const result = []
  let idx = 0

  // Recent section
  if (props.recentIds.length > 0) {
    const recentSet = new Set(props.recentIds.map(String))
    const recentItems = props.recentIds
      .map(id => items.find(o => String(getItemValue(o)) === String(id)))
      .filter(Boolean)
    if (recentItems.length > 0) {
      const entries = recentItems.map(item => ({ item, flatIdx: idx++ }))
      result.push({ label: props.recentLabel, entries })
    }
  }

  // Category groups
  if (props.groupField) {
    const recentSet = new Set(
      result.length > 0 ? result[0].entries.map(e => String(getItemValue(e.item))) : []
    )
    const buckets = new Map()
    for (const item of items) {
      if (recentSet.has(String(getItemValue(item)))) continue
      const cat = item[props.groupField] || 'Other'
      if (!buckets.has(cat)) buckets.set(cat, [])
      buckets.get(cat).push(item)
    }

    // Sort categories: use groupOrder if provided, then alphabetical for the rest
    const orderedKeys = []
    if (props.groupOrder.length > 0) {
      for (const key of props.groupOrder) {
        if (buckets.has(key)) orderedKeys.push(key)
      }
      for (const key of buckets.keys()) {
        if (!orderedKeys.includes(key)) orderedKeys.push(key)
      }
    } else {
      orderedKeys.push(...[...buckets.keys()].sort())
    }

    for (const cat of orderedKeys) {
      const catItems = buckets.get(cat)
      if (!catItems || catItems.length === 0) continue
      // Sort items within category alphabetically by label
      catItems.sort((a, b) => getItemLabel(a).localeCompare(getItemLabel(b)))
      const entries = catItems.map(item => ({ item, flatIdx: idx++ }))
      result.push({ label: cat, entries })
    }
  } else {
    // No grouping — single flat group
    const recentSet = new Set(
      result.length > 0 ? result[0].entries.map(e => String(getItemValue(e.item))) : []
    )
    const remaining = items.filter(item => !recentSet.has(String(getItemValue(item))))
    if (remaining.length > 0) {
      const entries = remaining.map(item => ({ item, flatIdx: idx++ }))
      result.push({ label: 'All', entries })
    }
  }

  return result
})

const flatItems = computed(() => {
  const list = []
  for (const group of groups.value) {
    for (const entry of group.entries) {
      list.push(entry.item)
    }
  }
  return list
})

// Reset focused index when list changes
watch(flatItems, (list) => {
  flatIndex.value = list.length > 0 ? 0 : -1
})

// ── Open / Close ────────────────────────────────────────────────────────────
function open() {
  if (props.disabled) return
  searchQuery.value = ''
  isOpen.value = true
  flatIndex.value = 0
  nextTick(() => inputRef.value?.focus())
}

function close() {
  isOpen.value = false
  searchQuery.value = ''
  flatIndex.value = 0
}

// ── Selection ───────────────────────────────────────────────────────────────
function onSelect(item) {
  const value = getItemValue(item)
  emit('update:modelValue', String(value))
  emit('select', item)
  close()
}

function onClear() {
  emit('update:modelValue', '')
  emit('clear')
  close()
}

// ── Click outside ───────────────────────────────────────────────────────────
function onClickOutside(e) {
  if (containerRef.value && !containerRef.value.contains(e.target)) {
    if (isOpen.value) close()
  }
}

onMounted(() => document.addEventListener('pointerdown', onClickOutside, true))
onUnmounted(() => document.removeEventListener('pointerdown', onClickOutside, true))

// ── Keyboard navigation ─────────────────────────────────────────────────────
function scrollFocusedIntoView() {
  if (flatIndex.value < 0) return
  const el = document.getElementById(`lss-option-${flatIndex.value}`)
  if (el) el.scrollIntoView({ block: 'nearest' })
}

function onKeydown(e) {
  if (!isOpen.value) {
    if (['Enter', ' ', 'ArrowDown'].includes(e.key)) {
      e.preventDefault()
      open()
    }
    return
  }

  const len = flatItems.value.length
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    flatIndex.value = Math.min(flatIndex.value + 1, len - 1)
    nextTick(scrollFocusedIntoView)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    flatIndex.value = Math.max(flatIndex.value - 1, 0)
    nextTick(scrollFocusedIntoView)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    if (flatIndex.value >= 0 && flatIndex.value < len) {
      onSelect(flatItems.value[flatIndex.value])
    }
  } else if (e.key === 'Escape') {
    e.preventDefault()
    close()
  } else if (e.key === 'Tab') {
    close()
  }
}

onMounted(() => {
  containerRef.value?.addEventListener('keydown', onKeydown)
})
onUnmounted(() => {
  containerRef.value?.removeEventListener('keydown', onKeydown)
})
</script>
