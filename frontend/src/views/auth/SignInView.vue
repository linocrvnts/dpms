<template>
  <div class="row g-0 flex-fill">
    <!-- Left: form -->
    <div class="col-12 col-lg-6 col-xl-5 border-top-wide border-primary d-flex flex-column justify-content-center">
      <div class="container container-tight my-5 px-lg-5">

        <!-- Logo -->
        <div class="text-center mb-4">
          <RouterLink to="/" tabindex="-1" class="navbar-brand d-inline-flex align-items-center gap-2">
            <LogoIcon width="36" height="36" id="signin-top" aria-hidden="true" />
            <span class="fs-3 fw-bold text-body">{{ APP_NAME }}</span>
          </RouterLink>
        </div>

        <h2 class="h2 text-center mb-4">Welcome back</h2>

        <div class="card card-md">
          <div class="card-body">
            <form @submit.prevent="handleSubmit" autocomplete="off" novalidate>

              <div v-if="infoMessage" class="alert alert-success alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>{{ infoMessage }}</div>
                <a class="btn-close" @click="infoMessage = ''" aria-label="close"></a>
              </div>

              <div v-if="error" class="alert alert-danger mb-3" role="alert">
                {{ error }}
              </div>

              <div class="mb-3">
                <label class="form-label" for="email">Email address</label>
                <input
                  type="email"
                  id="email"
                  class="form-control"
                  autocomplete="username"
                  v-model="form.email"
                  required
                />
              </div>

              <div class="mb-2">
                <label class="form-label" for="password">
                  Password
                  <span class="form-label-description">
                    <RouterLink to="/forgot-password" tabindex="-1">Forgot password?</RouterLink>
                  </span>
                </label>
                <div class="input-group input-group-flat">
                  <input
                    :type="showPassword ? 'text' : 'password'"
                    id="password"
                    class="form-control"
                    autocomplete="current-password"
                    v-model="form.password"
                    required
                  />
                  <span class="input-group-text">
                    <a
                      href="#"
                      class="link-secondary"
                      tabindex="-1"
                      title="Show / hide password"
                      @click.prevent="showPassword = !showPassword"
                    >
                      <i :class="`icon ti ti-eye${showPassword ? '-off' : ''}`"></i>
                    </a>
                  </span>
                </div>
              </div>

              <div class="form-footer">
                <button type="submit" class="btn btn-primary w-100" :disabled="loading">
                  <span v-if="loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-login me-1"></i>
                  Sign in
                </button>
              </div>
            </form>
          </div>
        </div>
      </div>
    </div>

    <!-- Right: cover panel -->
    <div class="col-12 col-lg-6 col-xl-7 d-none d-lg-flex cover-panel align-items-center justify-content-center">
      <div class="text-center px-5">
        <LogoIcon width="120" height="120" id="signin-hero" color="#ffffff" class="mb-4" aria-hidden="true" />

        <h1 class="display-6 fw-bold mb-3">Your patients deserve<br>the brightest smiles.</h1>
        <p class="lead mb-4">
          Manage appointments, patient records, billing, and your entire clinic — all in one place.
        </p>

        <div class="row g-3 text-start mt-2">
          <div v-for="f in features" :key="f.icon" class="col-6">
            <div class="d-flex align-items-start gap-2">
              <i :class="`icon ti ti-${f.icon} fs-3 flex-shrink-0`"></i>
              <div>
                <div class="fw-semibold">{{ f.title }}</div>
                <div class="small">{{ f.desc }}</div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive } from 'vue'
import { RouterLink, useRouter, useRoute } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import LogoIcon from '@/components/icons/LogoIcon.vue'
import { APP_NAME } from '@/config/app'

const auth   = useAuthStore()
const router = useRouter()
const route  = useRoute()

const form = reactive({ email: '', password: '' })
const showPassword = ref(false)
const loading      = ref(false)
const error        = ref('')

// Show a contextual message when redirected after password change
const infoMessage = ref(
  route.query.reason === 'password-changed'
    ? 'Password changed successfully. Please sign in with your new password.'
    : ''
)

const features = [
  { icon: 'calendar-check', title: 'Smart Scheduling',  desc: 'Reduce no-shows with automated reminders' },
  { icon: 'file-text',      title: 'Patient Records',   desc: 'Full dental history at your fingertips'   },
  { icon: 'receipt',        title: 'Easy Billing',      desc: 'Invoices, insurance claims, payments'     },
  { icon: 'chart-line',     title: 'Analytics',         desc: 'Track revenue and clinic performance'     },
]

async function handleSubmit() {
  error.value   = ''
  loading.value = true
  try {
    await auth.login({ email: form.email, password: form.password })
    router.push({ name: 'dashboard' })
  } catch (err) {
    // Map known backend error codes to friendly messages
    if (err.code === 'UNAUTHORIZED') {
      error.value = 'Invalid email or password.'
    } else if (err.message?.toLowerCase().includes('network') || err.message?.startsWith('HTTP')) {
      error.value = 'Cannot reach the server. Please check your connection.'
    } else {
      error.value = err.message ?? 'Something went wrong. Please try again.'
    }
  } finally {
    loading.value = false
  }
}
</script>
