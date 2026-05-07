<template>
  <!-- Backdrop first so modal stacks on top -->
  <Transition name="backdrop-fade">
    <div v-if="modelValue" class="modal-backdrop show"></div>
  </Transition>

  <Transition name="modal-fade">
    <div
      v-if="modelValue"
      class="modal modal-blur show d-block"
      :id="id"
      tabindex="-1"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="`${id}-title`"
      @click.self="$emit('update:modelValue', false)"
    >
      <div :class="`modal-dialog modal-${size} modal-dialog-centered`" role="document">
        <div class="modal-content">
          <div class="modal-header">
            <h5 class="modal-title" :id="`${id}-title`">{{ title }}</h5>
            <button
              type="button"
              class="btn-close"
              aria-label="Close"
              @click="$emit('update:modelValue', false)"
            ></button>
          </div>
          <div class="modal-body">
            <slot />
          </div>
          <div class="modal-footer">
            <button
              type="button"
              class="btn me-auto"
              @click="$emit('update:modelValue', false)"
            >
              Cancel
            </button>
            <slot name="footer-actions" />
          </div>
        </div>
      </div>
    </div>
  </Transition>
</template>

<script setup>
import { onMounted, onUnmounted } from 'vue'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  id:         { type: String,  required: true  },
  title:      { type: String,  required: true  },
  size:       { type: String,  default: 'lg'   },
})

const emit = defineEmits(['update:modelValue'])

function onKeydown(e) {
  if (e.key === 'Escape' && props.modelValue) {
    emit('update:modelValue', false)
  }
}

onMounted(()   => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<style scoped>
.modal-fade-enter-active,
.modal-fade-leave-active {
  transition: opacity 0.15s ease;
}
.modal-fade-enter-from,
.modal-fade-leave-to {
  opacity: 0;
}

.backdrop-fade-enter-active,
.backdrop-fade-leave-active {
  transition: opacity 0.15s ease;
}
.backdrop-fade-enter-from,
.backdrop-fade-leave-to {
  opacity: 0;
}
</style>
