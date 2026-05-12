<template>
  <span :class="`badge bg-${colorMap[status] ?? 'secondary'}-lt`">{{ status }}</span>
</template>

<script setup>
defineProps({ status: { type: String, required: true } })

const colorMap = {
  Confirmed:     'success',
  Completed:     'success',
  Active:        'success',
  Paid:          'success',
  'In Stock':    'success',
  Pending:       'warning',
  Inactive:      'warning',
  'Low Stock':   'warning',
  Cancelled:     'danger',
  Overdue:       'danger',
  'Out of Stock':'danger',
}
</script>
