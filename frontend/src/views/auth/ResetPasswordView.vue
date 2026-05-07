<template>
  <div class="page page-center">
    <div class="container container-tight py-4">

      <!-- Logo -->
      <div class="text-center mb-4">
        <RouterLink to="/sign-in" class="navbar-brand d-inline-flex align-items-center gap-2">
          <ToothIcon style="stroke: var(--tblr-primary);" width="36" height="36" aria-hidden="true" />
          <span class="fs-3 fw-bold text-body">{{ APP_NAME }}</span>
        </RouterLink>
      </div>

      <!-- Missing token -->
      <div v-if="!token" class="card card-md">
        <div class="card-body text-center py-5">
          <i class="icon ti ti-link-off" style="font-size:3rem;opacity:.3;"></i>
          <div class="mt-2 text-secondary">Invalid reset link. Please request a new one.</div>
          <RouterLink to="/forgot-password" class="btn btn-primary mt-3">
            Request New Link
          </RouterLink>
        </div>
      </div>

      <!-- Expired or invalid token -->
      <div v-else-if="tokenExpired" class="card card-md">
        <div class="card-body text-center py-5">
          <i class="icon ti ti-clock-off" style="font-size:3rem;color:var(--tblr-danger);"></i>
          <h2 class="mt-3 mb-2">Link expired</h2>
          <p class="text-secondary mb-4">This password reset link is no longer valid. It may have expired or already been used.</p>
          <RouterLink to="/forgot-password" class="btn btn-primary">
            Request New Link
          </RouterLink>
        </div>
      </div>

      <!-- Success -->
      <div v-else-if="success" class="card card-md">
        <div class="card-body text-center py-5">
          <i class="icon ti ti-circle-check text-success" style="font-size:3rem;"></i>
          <h2 class="mt-3 mb-2">Password reset</h2>
          <p class="text-secondary mb-4">Your password has been updated. You can now sign in with your new password.</p>
          <RouterLink to="/sign-in" class="btn btn-primary">
            Sign In
          </RouterLink>
        </div>
      </div>

      <!-- Verifying token -->
      <div v-else-if="verifying" class="card card-md">
        <div class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Verifying your reset link…
        </div>
      </div>

      <!-- Reset form -->
      <form v-else class="card card-md" @submit.prevent="handleSubmit" autocomplete="off" novalidate>
        <div class="card-body">
          <h2 class="card-title text-center mb-4">Reset your password</h2>
          <p class="text-secondary text-center mb-4">Enter your new password below.</p>

          <div v-if="error" class="alert alert-danger" role="alert">
            <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
            <div>{{ error }}</div>
          </div>

          <!-- New password -->
          <div class="mb-2">
            <label class="form-label required" for="reset-password">New password</label>
            <div class="input-group input-group-flat">
              <input
                :type="showPassword ? 'text' : 'password'"
                id="reset-password"
                class="form-control"
                :class="{ 'is-invalid': errors.password }"
                placeholder="At least 12 characters"
                v-model="form.password"
                required
              />
              <span class="input-group-text">
                <a
                  href="#"
                  class="link-secondary"
                  title="Show / hide password"
                  tabindex="-1"
                  @click.prevent="showPassword = !showPassword"
                >
                  <i :class="`icon ti ti-eye${showPassword ? '-off' : ''}`"></i>
                </a>
              </span>
            </div>
            <div v-if="errors.password" class="invalid-feedback d-block">{{ errors.password }}</div>
          </div>

          <!-- Password strength indicator -->
          <div class="mb-3">
            <div class="d-flex gap-1 mb-1">
              <div
                v-for="i in 4"
                :key="i"
                class="progress progress-sm flex-fill"
              >
                <div
                  class="progress-bar"
                  :class="strengthBarColor(i)"
                  :style="{ width: strengthBarWidth(i) }"
                  role="progressbar"
                ></div>
              </div>
            </div>
            <div class="d-flex justify-content-between">
              <small class="text-secondary">Password strength</small>
              <small :class="`text-${strengthColor}`">{{ strengthLabel }}</small>
            </div>
          </div>

          <!-- Confirm password -->
          <div class="mb-3">
            <label class="form-label required" for="reset-confirm">Confirm password</label>
            <input
              type="password"
              id="reset-confirm"
              class="form-control"
              :class="{ 'is-invalid': errors.confirm }"
              placeholder="Repeat your password"
              v-model="form.confirm"
              required
            />
            <div v-if="errors.confirm" class="invalid-feedback">{{ errors.confirm }}</div>
          </div>

          <div class="form-footer">
            <button type="submit" class="btn btn-primary w-100" :disabled="!canSubmit || loading">
              <span v-if="loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
              <i v-else class="icon ti ti-lock me-1"></i>
              Reset Password
            </button>
          </div>
        </div>
      </form>

      <div v-if="token && !success && !tokenExpired && !verifying" class="text-center text-secondary mt-3">
        Remember your password? <RouterLink to="/sign-in">Sign in</RouterLink>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import ToothIcon from '@/components/icons/ToothIcon.vue'
import { APP_NAME } from '@/config/app'
import { useAuthStore } from '@/stores/auth'
import {
  PASSWORD_PLACEHOLDER,
  usePasswordStrength,
  validatePassword,
  isPasswordValid,
} from '@/composables/usePasswordPolicy'

const route = useRoute()
const auth  = useAuthStore()

const token = computed(() => route.query.token || '')

const showPassword   = ref(false)
const loading        = ref(false)
const success        = ref(false)
const error          = ref('')
const verifying      = ref(false)
const tokenExpired   = ref(false)
const form           = reactive({ password: '', confirm: '' })
const errors         = reactive({ password: '', confirm: '' })

// ── Password strength (shared) ────────────────────────────────
const passwordRef = computed(() => form.password)
const { strength, strengthLabel, strengthColor, strengthBarColor, strengthBarWidth } =
  usePasswordStrength(passwordRef)

// ── Verify token on mount ─────────────────────────────────────
onMounted(async () => {
  if (!token.value) return
  verifying.value = true
  try {
    const valid = await auth.verifyResetToken(token.value)
    if (!valid) {
      tokenExpired.value = true
    }
  } catch {
    tokenExpired.value = true
  } finally {
    verifying.value = false
  }
})

// ── Validation ────────────────────────────────────────────────
function validate() {
  let valid = true
  errors.password = validatePassword(form.password)
  if (errors.password) valid = false

  errors.confirm = form.confirm !== form.password ? 'Passwords do not match.' : ''
  if (errors.confirm) valid = false

  return valid
}

const canSubmit = computed(() =>
  isPasswordValid(form.password) && form.confirm === form.password
)

async function handleSubmit() {
  error.value = ''
  if (!validate()) return

  loading.value = true
  try {
    await auth.resetPassword(token.value, form.password)
    success.value = true
  } catch (err) {
    if (err.message?.toLowerCase().includes('network') || err.message?.startsWith('HTTP')) {
      error.value = 'Cannot reach the server. Please check your connection.'
    } else if (err.code === 'BAD_REQUEST') {
      error.value = err.message || 'Invalid or expired reset link. Please request a new one.'
    } else {
      error.value = 'Something went wrong. Please try again or request a new reset link.'
    }
  } finally {
    loading.value = false
  }
}
</script>
