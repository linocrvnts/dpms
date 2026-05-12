<template>
  <div class="page">
    <AppSidebar />
    <div class="page-wrapper">
      <PageNavbar />
      <RouterView />
      <AppFooter />
    </div>
  </div>
</template>

<script setup>
import { onMounted, onUnmounted } from 'vue'
import { RouterView, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { useUiStore } from '@/stores/ui'
import { useInactivityTimer } from '@/composables/useInactivityTimer'
import AppSidebar from '@/components/layout/AppSidebar.vue'
import PageNavbar from '@/components/layout/PageNavbar.vue'
import AppFooter from '@/components/layout/AppFooter.vue'

const auth   = useAuthStore()
const ui     = useUiStore()
const router = useRouter()

// Load notifications on mount and refresh every 2 minutes
let notifInterval = null

onMounted(() => {
  ui.fetchNotifications()
  notifInterval = setInterval(ui.fetchNotifications, 2 * 60 * 1000)
})

onUnmounted(() => {
  clearInterval(notifInterval)
})

// Auto-logout after 30 minutes of inactivity.
const INACTIVITY_MS = 30 * 60 * 1000

async function handleInactivityTimeout() {
  await auth.logout()
  router.push({ name: 'sign-in' })
}

const { start, stop } = useInactivityTimer(INACTIVITY_MS, handleInactivityTimeout)

onMounted(start)
onUnmounted(stop)
</script>
