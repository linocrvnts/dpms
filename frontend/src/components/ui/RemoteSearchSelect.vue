<template>
  <div ref="containerRef" class="position-relative">
    <!-- Input -->
    <div class="input-group input-group-flat" :class="{ 'is-invalid': !!error }">
      <span class="input-group-text">
        <i v-if="hydrating" class="spinner-border spinner-border-sm"></i>
        <i v-else-if="hydrationFailed" class="icon ti ti-alert-triangle text-warning"></i>
        <i v-else class="icon ti ti-search"></i>
      </span>

      <!-- Free-text display (click to re-open) -->
      <input
        v-if="isFreeTextActive && !isOpen"
        type="text"
        class="form-control"
        :class="{ 'is-invalid': !!error }"
        :id="inputId"
        :value="freeText"
        :disabled="disabled"
        readonly
        @click="onFreeTextClick"
      />

      <!-- Selected display (click to re-open) -->
      <input
        v-else-if="hasSelection && !isOpen"
        type="text"
        class="form-control"
        :class="{ 'is-invalid': !!error }"
        :id="inputId"
        :value="displayLabel"
        :disabled="disabled"
        readonly
        @click="onSelectedClick"
      />

      <!-- Search input -->
      <input
        v-else
        ref="inputRef"
        type="text"
        class="form-control"
        :class="{ 'is-invalid': !!error }"
        :id="inputId"
        :placeholder="placeholder"
        :disabled="disabled"
        :value="searchQuery"
        @input="onInput"
        @focus="onFocus"
        role="combobox"
        :aria-expanded="isOpen"
        aria-controls="rss-listbox"
        :aria-activedescendant="focusedIndex >= 0 ? `rss-option-${focusedIndex}` : undefined"
        aria-autocomplete="list"
        autocomplete="off"
      />

      <!-- Unverified badge -->
      <span v-if="isFreeTextActive && !isOpen" class="input-group-text">
        <span class="badge bg-orange-lt">Unverified</span>
      </span>

      <!-- Clear button -->
      <span
        v-if="clearable && (hasSelection || isFreeTextActive) && !disabled"
        class="input-group-text cursor-pointer"
        @click.stop="onClear"
        role="button"
        aria-label="Clear selection"
      >
        <i class="icon ti ti-x"></i>
      </span>
    </div>

    <!-- Validation error -->
    <div v-if="error" class="invalid-feedback d-block">{{ error }}</div>

    <!-- Dropdown -->
    <div
      v-if="isOpen"
      ref="dropdownRef"
      class="dropdown-menu show w-100"
      style="position: absolute; top: 100%; left: 0; z-index: 1050; max-height: 280px; overflow-y: auto;"
      @scroll="onDropdownScroll"
    >
      <!-- Loading -->
      <div v-if="remote.loading.value" class="text-center text-secondary py-3">
        <div class="spinner-border spinner-border-sm me-2" role="status"></div>
        Searching…
      </div>

      <!-- Error -->
      <div v-else-if="remote.error.value" class="text-center py-3">
        <div class="text-danger small">{{ remote.error.value }}</div>
        <a href="#" class="small" @click.prevent="remote.retry()">Retry</a>
      </div>

      <!-- Results -->
      <template v-else-if="remote.results.value.length > 0">
        <div id="rss-listbox" role="listbox">
          <a
            v-for="(item, index) in remote.results.value"
            :key="getItemValue(item)"
            :id="`rss-option-${index}`"
            href="#"
            class="dropdown-item"
            :class="{ active: index === focusedIndex }"
            role="option"
            :aria-selected="index === focusedIndex"
            @click.prevent="onSelect(item)"
            @mouseenter="focusedIndex = index"
          >
            <slot name="option" :item="item" :label="getItemLabel(item)">
              {{ getItemLabel(item) }}
            </slot>
          </a>
        </div>

        <!-- Load more -->
        <div v-if="remote.loadingMore.value" class="text-center text-secondary py-2">
          <div class="spinner-border spinner-border-sm" role="status"></div>
        </div>
        <div v-else-if="remote.hasMore.value" class="text-center py-2">
          <button type="button" class="btn btn-sm btn-ghost-secondary"
                  @click.prevent="remote.loadMore()">
            Load more
          </button>
        </div>
      </template>

      <!-- Empty -->
      <div v-else-if="searchQuery.length >= minChars" class="text-center text-secondary py-3">
        <slot name="empty" :query="searchQuery">
          No results found for "{{ searchQuery }}".
        </slot>
        <!-- Free-text creation: tappable button + keyboard hint -->
        <button
          v-if="allowFreeText && searchQuery.trim().length >= minFreeTextChars"
          type="button"
          class="btn btn-outline-warning w-100 mt-2"
          style="min-height: 44px;"
          @click.prevent="activateFreeText"
          :aria-label="`Add ${searchQuery.trim()} as unverified patient`"
        >
          <i class="icon ti ti-user-plus me-1"></i>Add "{{ searchQuery.trim() }}" as unverified patient
        </button>
        <div v-else-if="allowFreeText && searchQuery.trim().length > 0 && searchQuery.trim().length < minFreeTextChars" class="mt-2 small text-muted">
          Type at least {{ minFreeTextChars }} characters to add as unverified patient.
        </div>
      </div>

      <!-- Prompt -->
      <div v-else class="text-center text-secondary py-3">
        Type at least {{ minChars }} characters to search.
      </div>

      <!-- aria-live region for screen readers -->
      <div class="visually-hidden" aria-live="polite">
        <template v-if="!remote.loading.value && remote.results.value.length > 0">
          {{ remote.results.value.length }} results found.
        </template>
        <template v-else-if="!remote.loading.value && remote.results.value.length === 0 && searchQuery.length >= minChars && allowFreeText && searchQuery.trim().length >= minFreeTextChars">
          No results found. Tap the button or press Enter to add {{ searchQuery.trim() }} as unverified patient.
        </template>
      </div>
    </div>

    <!-- Optional phone input (visible only in free-text mode) -->
    <div v-if="allowFreeText && isFreeTextActive && !isOpen" class="mt-2">
      <div class="input-group input-group-flat">
        <span class="input-group-text">
          <i class="icon ti ti-phone"></i>
        </span>
        <input
          type="text"
          class="form-control"
          placeholder="+63 900 000 0000"
          :disabled="disabled"
          :value="phoneRaw"
          @input="onPhoneInput"
        />
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue'
import { useRemoteSearch } from '@/composables/useRemoteSearch'
import { usePhoneInput } from '@/composables/usePhoneInput'

const props = defineProps({
  modelValue:    { type: String,   default: null },
  searchFn:      { type: Function, required: true },
  fetchFn:       { type: Function, default: undefined },
  labelField:    { type: String,   default: 'name' },
  valueField:    { type: String,   default: 'id' },
  labelFn:       { type: Function, default: undefined },
  placeholder:   { type: String,   default: 'Search…' },
  minChars:      { type: Number,   default: 2 },
  debounceMs:    { type: Number,   default: 300 },
  pageSize:      { type: Number,   default: 20 },
  disabled:      { type: Boolean,  default: false },
  clearable:     { type: Boolean,  default: true },
  error:         { type: String,   default: '' },
  inputId:       { type: String,   default: undefined },
  allowFreeText:    { type: Boolean,  default: false },
  freeText:         { type: String,   default: null },
  freeTextPhone:    { type: String,   default: null },
  minFreeTextChars: { type: Number,   default: 3 },
})

const emit = defineEmits([
  'update:modelValue',
  'update:freeText',
  'update:freeTextPhone',
  'select',
  'clear',
  'freeTextCreated',
])

// ── Composable ──────────────────────────────────────────────────────────────
const remote = useRemoteSearch({
  searchFn:   props.searchFn,
  fetchFn:    props.fetchFn,
  minChars:   props.minChars,
  debounceMs: props.debounceMs,
  pageSize:   props.pageSize,
})

// ── Phone input (free-text mode) ────────────────────────────────────────────
const phone = usePhoneInput(props.freeTextPhone || '')
const phoneRaw = computed(() => phone.rawValue.value)

function onPhoneInput(e) {
  phone.onInput(e)
  emit('update:freeTextPhone', phone.payload.value || null)
}

// Sync phone when freeTextPhone prop changes externally
watch(() => props.freeTextPhone, (val) => {
  const newFormatted = val || ''
  if (phone.payload.value !== val) {
    phone.rawValue.value = newFormatted
  }
})

// ── Refs ────────────────────────────────────────────────────────────────────
const containerRef = ref(null)
const inputRef     = ref(null)
const dropdownRef  = ref(null)
const isOpen       = ref(false)
const focusedIndex = ref(-1)
const searchQuery  = ref('')

// ── Free-text state ─────────────────────────────────────────────────────────
const isFreeTextActive = computed(() =>
  props.allowFreeText && props.freeText != null && props.freeText.trim() !== ''
)

// ── Derived ─────────────────────────────────────────────────────────────────
const hydrating = computed(() => remote.hydrating.value)

const hydrationFailed = computed(() =>
  props.modelValue != null && !remote.selectedItem.value && !remote.hydrating.value
)

const hasSelection = computed(() => props.modelValue != null && displayLabel.value != null)

const displayLabel = computed(() => {
  const item = remote.selectedItem.value
  if (!item) {
    // Fallback: show raw modelValue if set but not hydrated
    return props.modelValue || null
  }
  return getItemLabel(item)
})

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

// ── Input handling ──────────────────────────────────────────────────────────
function onInput(e) {
  searchQuery.value = e.target.value
  remote.search(searchQuery.value)
  focusedIndex.value = -1
  if (!isOpen.value) isOpen.value = true
}

function onFocus() {
  if (!isOpen.value && !hasSelection.value && !isFreeTextActive.value) {
    isOpen.value = true
  }
}

function onSelectedClick() {
  if (props.disabled) return
  // Clear display and start fresh search
  searchQuery.value = ''
  remote.reset()
  isOpen.value = true
  nextTick(() => inputRef.value?.focus())
}

function onFreeTextClick() {
  if (props.disabled) return
  // Re-open search, pre-fill with the free-text value
  searchQuery.value = props.freeText || ''
  emit('update:freeText', null)
  emit('update:freeTextPhone', null)
  remote.reset()
  isOpen.value = true
  if (searchQuery.value.length >= props.minChars) {
    remote.search(searchQuery.value)
  }
  nextTick(() => inputRef.value?.focus())
}

// ── Selection ───────────────────────────────────────────────────────────────
function onSelect(item) {
  const value = getItemValue(item)
  remote.selectedItem.value = item
  emit('update:modelValue', String(value))
  emit('select', item)
  // Clear free-text when a selection is made
  if (props.allowFreeText) {
    emit('update:freeText', null)
    emit('update:freeTextPhone', null)
  }
  isOpen.value = false
  searchQuery.value = ''
  focusedIndex.value = -1
}

function onClear() {
  remote.selectedItem.value = null
  remote.reset()
  searchQuery.value = ''
  emit('update:modelValue', null)
  if (props.allowFreeText) {
    emit('update:freeText', null)
    emit('update:freeTextPhone', null)
  }
  emit('clear')
  isOpen.value = false
}

// ── Dropdown close → free-text fallback ─────────────────────────────────────
function onDropdownClose() {
  if (!props.allowFreeText) return
  // If dropdown closes without a selection and there's typed text, enter free-text mode
  const trimmed = searchQuery.value.trim()
  if (trimmed && !hasSelection.value) {
    emit('update:freeText', trimmed)
    emit('update:modelValue', null)
    searchQuery.value = ''
  }
}

// ── Activate free-text mode (Enter on empty results) ────────────────────────
function activateFreeText() {
  const trimmed = searchQuery.value.trim()
  emit('update:freeText', trimmed)
  emit('update:modelValue', null)
  emit('freeTextCreated', trimmed)
  searchQuery.value = ''
  isOpen.value = false
  focusedIndex.value = -1
}

// ── Infinite scroll ─────────────────────────────────────────────────────────
function onDropdownScroll(e) {
  const el = e.target
  if (!remote.hasMore.value || remote.loadingMore.value || remote.loading.value) return
  if (el.scrollTop + el.clientHeight >= el.scrollHeight - 50) {
    remote.loadMore()
  }
}

// ── Click outside ───────────────────────────────────────────────────────────
function onClickOutside(e) {
  if (containerRef.value && !containerRef.value.contains(e.target)) {
    if (isOpen.value) {
      onDropdownClose()
      isOpen.value = false
    }
  }
}

onMounted(() => document.addEventListener('pointerdown', onClickOutside, true))
onUnmounted(() => document.removeEventListener('pointerdown', onClickOutside, true))

// ── Hydration (edit mode) ───────────────────────────────────────────────────
onMounted(() => {
  // Skip hydration if free-text is set (unresolved unverified patient edit mode)
  if (props.allowFreeText && props.freeText) return
  if (props.modelValue) {
    remote.hydrate(props.modelValue)
  }
})

watch(() => props.modelValue, (newVal, oldVal) => {
  if (newVal === oldVal) return
  if (newVal) {
    remote.hydrate(newVal)
  } else {
    remote.selectedItem.value = null
  }
})

// ── Keyboard navigation ─────────────────────────────────────────────────────

// Auto-focus first result when results arrive so Enter selects immediately
watch(() => remote.results.value.length, (len) => {
  if (isOpen.value && len > 0 && focusedIndex.value === -1) {
    focusedIndex.value = 0
  }
})

function scrollFocusedIntoView() {
  if (focusedIndex.value < 0) return
  const el = document.getElementById(`rss-option-${focusedIndex.value}`)
  if (el) el.scrollIntoView({ block: 'nearest' })
}

function onKeydown(e) {
  if (!isOpen.value) return

  const len = remote.results.value.length
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    focusedIndex.value = Math.min(focusedIndex.value + 1, len - 1)
    nextTick(scrollFocusedIntoView)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    focusedIndex.value = Math.max(focusedIndex.value - 1, 0)
    nextTick(scrollFocusedIntoView)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    if (focusedIndex.value >= 0 && focusedIndex.value < len) {
      // Select highlighted result
      onSelect(remote.results.value[focusedIndex.value])
    } else if (len > 0 && focusedIndex.value === -1) {
      // No item focused but results exist — select the first one
      onSelect(remote.results.value[0])
    } else if (
      props.allowFreeText &&
      len === 0 &&
      !remote.loading.value &&
      searchQuery.value.trim().length >= props.minFreeTextChars
    ) {
      // No results, free-text allowed, meets minimum length — create unverified
      activateFreeText()
    }
  } else if (e.key === 'Escape') {
    onDropdownClose()
    isOpen.value = false
  } else if (e.key === 'Tab') {
    onDropdownClose()
    isOpen.value = false
  }
}

onMounted(() => {
  containerRef.value?.addEventListener('keydown', onKeydown)
})
onUnmounted(() => {
  containerRef.value?.removeEventListener('keydown', onKeydown)
})
</script>
