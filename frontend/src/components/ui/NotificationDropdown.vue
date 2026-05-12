<template>
  <div class="card mb-0">
    <div class="card-header"><h3 class="card-title">Notifications</h3></div>
    <div class="list-group list-group-flush list-group-hoverable">
      <div v-for="n in notifications" :key="n.id" class="list-group-item">
        <div class="row align-items-center">
          <div class="col-auto">
            <span :class="[`status-dot d-block bg-${n.color}`, { 'status-dot-animated': n.urgent }]"></span>
          </div>
          <div class="col text-truncate">
            <a href="#" class="text-body d-block">{{ n.title }}</a>
            <div class="d-block text-secondary text-truncate mt-n1">{{ n.body }}</div>
          </div>
          <div class="col-auto">
            <a href="#" class="list-group-item-actions"
               @click.prevent="$emit('dismiss', n.id)" aria-label="Dismiss">
              <i class="icon ti ti-x text-muted"></i>
            </a>
          </div>
        </div>
      </div>
      <div v-if="notifications.length === 0"
           class="list-group-item text-secondary text-center py-3">
        No new notifications
      </div>
    </div>
  </div>
</template>

<script setup>
defineProps({
  notifications: { type: Array, required: true },
})

defineEmits(['dismiss'])
</script>
