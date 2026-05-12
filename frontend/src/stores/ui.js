import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { gql } from '@/lib/gqlClient'

const NOTIFICATIONS_QUERY = `
  query {
    notifications {
      id type title body color isUrgent isRead createdAt
    }
  }
`

const DISMISS_MUTATION = `
  mutation DismissNotification($id: UUID!) {
    dismissNotification(id: $id)
  }
`

const DISMISS_ALL_MUTATION = `
  mutation {
    dismissAllNotifications
  }
`

export const useUiStore = defineStore('ui', () => {
  // ── Theme ──────────────────────────────────────────────────
  const theme = ref(localStorage.getItem('tabler-theme') ?? 'light')
  const isDark = computed(() => theme.value === 'dark')

  function setTheme(t) {
    theme.value = t
    localStorage.setItem('tabler-theme', t)
    if (t === 'dark') {
      document.documentElement.setAttribute('data-bs-theme', 'dark')
    } else {
      document.documentElement.removeAttribute('data-bs-theme')
    }
  }

  if (theme.value === 'dark') {
    document.documentElement.setAttribute('data-bs-theme', 'dark')
  }

  // ── Notifications ──────────────────────────────────────────
  const notifications = ref([])

  async function fetchNotifications() {
    try {
      const data = await gql(NOTIFICATIONS_QUERY)
      notifications.value = data.notifications
    } catch {
      // Non-fatal — bell stays empty
    }
  }

  async function dismissNotification(id) {
    // Optimistic update — remove immediately
    notifications.value = notifications.value.filter(n => n.id !== id)
    try {
      await gql(DISMISS_MUTATION, { id })
    } catch {
      // If it fails, re-fetch to restore correct state
      await fetchNotifications()
    }
  }

  async function dismissAllNotifications() {
    notifications.value = []
    try {
      await gql(DISMISS_ALL_MUTATION)
    } catch {
      await fetchNotifications()
    }
  }

  return {
    theme, isDark, setTheme,
    notifications, fetchNotifications,
    dismissNotification, dismissAllNotifications,
  }
})
