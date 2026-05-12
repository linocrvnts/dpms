<template>
  <div class="row g-0 flex-fill">
    <!-- Left: form -->
    <div class="col-12 col-lg-6 col-xl-5 border-top-wide border-primary d-flex flex-column justify-content-center">
      <div class="container container-tight my-5 px-lg-5">

        <!-- Logo -->
        <div class="text-center mb-4">
          <RouterLink to="/sign-in" tabindex="-1" class="navbar-brand d-inline-flex align-items-center gap-2">
            <ToothIcon style="stroke: var(--tblr-primary);" width="36" height="36" aria-hidden="true" />
            <span class="fs-3 fw-bold text-body">{{ APP_NAME }}</span>
          </RouterLink>
        </div>

        <!-- Error state: no token or API error -->
        <template v-if="tokenError">
          <div class="card card-md">
            <div class="card-body text-center py-5">
              <i class="icon ti ti-alert-triangle mb-3" style="font-size: 3rem; color: var(--tblr-danger);"></i>
              <h2 class="h2 mb-2">Invalid or expired invite link.</h2>
              <p class="text-secondary mb-4">
                This invitation link is no longer valid. It may have expired or already been used.
              </p>
              <RouterLink to="/sign-in" class="btn btn-primary">
                <i class="icon ti ti-login me-1"></i>
                Request a New Invite
              </RouterLink>
              <div class="mt-3">
                <small class="text-secondary">Contact your clinic administrator to receive a new invitation.</small>
              </div>
            </div>
          </div>
        </template>

        <!-- Success state -->
        <template v-else-if="success">
          <div class="card card-md">
            <div class="card-body text-center py-5">
              <i class="icon ti ti-circle-check mb-3" style="font-size: 3rem; color: var(--tblr-success);"></i>
              <h2 class="h2 mb-2">Account activated</h2>
              <p class="text-secondary">Redirecting to your dashboard…</p>
            </div>
          </div>
        </template>

        <!-- Verifying token -->
        <template v-else-if="verifying">
          <div class="card card-md">
            <div class="card-body text-center text-secondary py-5">
              <div class="spinner-border spinner-border-sm me-2" role="status"></div>
              Verifying your invite link…
            </div>
          </div>
        </template>

        <!-- Form state -->
        <template v-else>
          <h2 class="h2 text-center mb-4">Set your password</h2>

          <div class="card card-md">
            <div class="card-body">
              <form @submit.prevent="handleSubmit" autocomplete="off" novalidate>

                <p class="text-secondary text-center mb-4">
                  You've been invited to join {{ APP_NAME }}. Create a password to activate your account.
                </p>

                <!-- Password -->
                <div class="mb-2">
                  <label class="form-label required" for="invite-password">Password</label>
                  <div class="input-group input-group-flat">
                    <input
                      :type="showPassword ? 'text' : 'password'"
                      id="invite-password"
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
                        tabindex="-1"
                        title="Show / hide password"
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
                  <label class="form-label required" for="invite-confirm">Confirm password</label>
                  <input
                    type="password"
                    id="invite-confirm"
                    class="form-control"
                    :class="{ 'is-invalid': errors.confirm }"
                    placeholder="Repeat your password"
                    v-model="form.confirm"
                    required
                  />
                  <div v-if="errors.confirm" class="invalid-feedback">{{ errors.confirm }}</div>
                </div>

                <!-- Terms -->
                <div class="mb-3">
                  <label class="form-check">
                    <input type="checkbox" class="form-check-input" v-model="form.agreed" required />
                    <span class="form-check-label">
                      I agree to the <a href="/terms-of-service" target="_blank" rel="noopener noreferrer" tabindex="-1">Terms of Service</a> and <a href="/privacy-policy" target="_blank" rel="noopener noreferrer" tabindex="-1">Privacy Policy</a>.
                    </span>
                  </label>
                </div>

                <div class="form-footer">
                  <button type="submit" class="btn btn-primary w-100" :disabled="!canSubmit || loading">
                    <span v-if="loading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                    <i v-else class="icon ti ti-check me-1"></i>
                    Activate My Account
                  </button>
                </div>
              </form>
            </div>
          </div>
        </template>

      </div>
    </div>

    <!-- Right: cover panel -->
    <div class="col-12 col-lg-6 col-xl-7 d-none d-lg-flex cover-panel align-items-center justify-content-center">
      <div class="text-center px-5">
        <svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 24 24" fill="none"
             stroke-width="1" stroke-linecap="round" stroke-linejoin="round"
             class="mb-4" aria-hidden="true">
          <path d="M12 5c-1.5-2-4-2.5-6-1C3 6 2.5 9 4 11l8 10 8-10c1.5-2 1-5-2-7-2-1.5-4.5-1-6 1z"/>
          <path d="M9 11c0 2 1 4 3 5 2-1 3-3 3-5"/>
        </svg>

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
import { ref, reactive, computed, onMounted } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import ToothIcon from '@/components/icons/ToothIcon.vue'
import { APP_NAME } from '@/config/app'
import {
  PASSWORD_PLACEHOLDER,
  usePasswordStrength,
  validatePassword,
  isPasswordValid,
} from '@/composables/usePasswordPolicy'

const route  = useRoute()
const router = useRouter()
const auth   = useAuthStore()

// ── Token from URL ────────────────────────────────────────────
const token = computed(() => route.query.token || '')
const tokenMissing = computed(() => !token.value)

const showPassword = ref(false)
const loading      = ref(false)
const success      = ref(false)
const apiError     = ref(false)
const verifying    = ref(false)
const tokenExpired = ref(false)

// Show error state when token is missing, expired, or API returned an error
const tokenError = computed(() => tokenMissing.value || apiError.value || tokenExpired.value)

// Show loading while verifying token
const showForm = computed(() => !tokenError.value && !success.value && !verifying.value)

const form   = reactive({ password: '', confirm: '', agreed: false })
const errors = reactive({ password: '', confirm: '' })

// ── Password strength (shared) ────────────────────────────────
const passwordRef = computed(() => form.password)
const { strength, strengthLabel, strengthColor, strengthBarColor, strengthBarWidth } =
  usePasswordStrength(passwordRef)

// ── Cover panel features ──────────────────────────────────────
const features = [
  { icon: 'calendar-check', title: 'Smart Scheduling',  desc: 'Reduce no-shows with automated reminders' },
  { icon: 'file-text',      title: 'Patient Records',   desc: 'Full dental history at your fingertips'   },
  { icon: 'receipt',        title: 'Easy Billing',      desc: 'Invoices, insurance claims, payments'     },
  { icon: 'chart-line',     title: 'Analytics',         desc: 'Track revenue and clinic performance'     },
]

// ── Verify token on mount ─────────────────────────────────────
onMounted(async () => {
  if (!token.value) return
  verifying.value = true
  try {
    const valid = await auth.verifyInviteToken(token.value)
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

  // Password validation (shared policy)
  errors.password = validatePassword(form.password)
  if (errors.password) valid = false

  // Confirm match
  errors.confirm = form.confirm !== form.password ? 'Passwords do not match.' : ''
  if (errors.confirm) valid = false

  return valid
}

// Button enabled when password meets policy, confirm matches, and terms accepted
const canSubmit = computed(() =>
  isPasswordValid(form.password) &&
  form.confirm === form.password &&
  form.agreed
)

// ── Submit ────────────────────────────────────────────────────
async function handleSubmit() {
  if (!validate()) return

  loading.value = true
  try {
    await auth.acceptInvite(token.value, form.password)
    success.value = true
    // Short delay so user sees the success state, then redirect
    setTimeout(() => {
      router.push({ name: 'dashboard' })
    }, 800)
  } catch {
    apiError.value = true
  } finally {
    loading.value = false
  }
}
</script>
