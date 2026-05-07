<template>
  <div class="page page-center">
    <div class="container container-tight py-4">
      <div class="text-center mb-4">
        <RouterLink to="/" class="navbar-brand d-inline-flex align-items-center gap-2">
          <ToothIcon style="stroke: var(--tblr-primary);" width="36" height="36" aria-hidden="true" />
          <span class="fs-3 fw-bold text-body">{{ APP_NAME }}</span>
        </RouterLink>
      </div>

      <form class="card card-md" @submit.prevent="handleSubmit" autocomplete="off" novalidate>
        <div class="card-body">
          <h2 class="card-title text-center mb-4">Forgot password</h2>
          <p class="text-secondary mb-4">Enter your email address and we'll send you a link to reset your password.</p>

          <div v-if="sent" class="alert alert-success" role="alert">
            <div class="alert-icon"><i class="icon ti ti-check"></i></div>
            <div>If an account with that email exists, a reset link has been sent. Check your inbox.</div>
          </div>

          <div v-if="error" class="alert alert-danger" role="alert">
            <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
            <div>{{ error }}</div>
          </div>

          <template v-if="!sent">
            <div class="mb-3">
              <label class="form-label" for="reset-email">Email address</label>
              <input
                type="email"
                id="reset-email"
                class="form-control"
                :class="{ 'is-invalid': emailError }"
                placeholder="you@example.com"
                v-model="email"
                required
              />
              <div v-if="emailError" class="invalid-feedback">{{ emailError }}</div>
            </div>
            <div class="form-footer">
              <button type="submit" class="btn btn-primary w-100" :disabled="loading">
                <span v-if="loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                <i v-else class="icon ti ti-mail me-1"></i>
                Send Reset Link
              </button>
            </div>
          </template>
        </div>
      </form>

      <div class="text-center text-secondary mt-3">
        Forget it, <RouterLink to="/sign-in">send me back</RouterLink> to the sign in screen.
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import { RouterLink } from 'vue-router'
import ToothIcon from '@/components/icons/ToothIcon.vue'
import { APP_NAME } from '@/config/app'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()

const email      = ref('')
const sent       = ref(false)
const error      = ref('')
const emailError = ref('')
const loading    = ref(false)

function validate() {
  emailError.value = ''
  if (!email.value.trim()) {
    emailError.value = 'Email address is required.'
    return false
  }
  if (!email.value.includes('@')) {
    emailError.value = 'Please enter a valid email address.'
    return false
  }
  return true
}

async function handleSubmit() {
  error.value = ''
  if (!validate()) return

  loading.value = true
  try {
    await auth.forgotPassword(email.value.trim())
    sent.value = true
  } catch (err) {
    if (err.message?.toLowerCase().includes('network') || err.message?.startsWith('HTTP')) {
      error.value = 'Cannot reach the server. Please check your connection.'
    } else {
      // Generic success message even on unexpected errors — don't leak info
      sent.value = true
    }
  } finally {
    loading.value = false
  }
}
</script>
