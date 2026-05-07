<template>
  <div class="page-header d-print-none" aria-label="Page header">
    <div class="container-xl">
      <div class="row g-2 align-items-center">
        <div class="col">
          <div v-if="pretitle || $slots.pretitle" class="page-pretitle">
            <slot name="pretitle">{{ pretitle }}</slot>
          </div>
          <h2 class="page-title">{{ title }}</h2>
          <div v-if="subtitle" class="text-secondary mt-1">{{ subtitle }}</div>
        </div>
        <div v-if="$slots.actions" class="col-auto ms-auto d-print-none">
          <slot name="actions" />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
defineProps({
  title:    { type: String, required: true },
  pretitle: { type: String, default: '' },
  subtitle: { type: String, default: '' },
})
</script>
