<template>
  <ul class="pagination m-0 ms-auto">
    <!-- Previous -->
    <li class="page-item" :class="{ disabled: currentPage === 1 }">
      <a
        class="page-link"
        href="#"
        aria-label="Previous"
        @click.prevent="$emit('prev')"
      >
        <i class="icon ti ti-chevron-left"></i>
      </a>
    </li>

    <!-- First page + ellipsis -->
    <template v-if="pageNumbers[0] > 1">
      <li class="page-item">
        <a class="page-link" href="#" @click.prevent="$emit('go-to', 1)">1</a>
      </li>
      <li v-if="pageNumbers[0] > 2" class="page-item disabled">
        <span class="page-link">&hellip;</span>
      </li>
    </template>

    <!-- Page numbers -->
    <li
      v-for="n in pageNumbers"
      :key="n"
      class="page-item"
      :class="{ active: n === currentPage }"
    >
      <a class="page-link" href="#" @click.prevent="$emit('go-to', n)">{{ n }}</a>
    </li>

    <!-- Ellipsis + last page -->
    <template v-if="pageNumbers[pageNumbers.length - 1] < totalPages">
      <li v-if="pageNumbers[pageNumbers.length - 1] < totalPages - 1" class="page-item disabled">
        <span class="page-link">&hellip;</span>
      </li>
      <li class="page-item">
        <a class="page-link" href="#" @click.prevent="$emit('go-to', totalPages)">{{ totalPages }}</a>
      </li>
    </template>

    <!-- Next -->
    <li class="page-item" :class="{ disabled: currentPage === totalPages }">
      <a
        class="page-link"
        href="#"
        aria-label="Next"
        @click.prevent="$emit('next')"
      >
        <i class="icon ti ti-chevron-right"></i>
      </a>
    </li>
  </ul>
</template>

<script setup>
defineProps({
  currentPage: { type: Number, required: true },
  totalPages:  { type: Number, required: true },
  pageNumbers: { type: Array,  required: true },
})

defineEmits(['prev', 'next', 'go-to'])
</script>
