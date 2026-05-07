import { createRouter, createWebHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'

// Layouts
import AuthLayout from '@/layouts/AuthLayout.vue'
import DashboardLayout from '@/layouts/DashboardLayout.vue'

// Auth views
import SignInView from '@/views/auth/SignInView.vue'
import AcceptInviteView from '@/views/auth/AcceptInviteView.vue'
import ForgotPasswordView from '@/views/auth/ForgotPasswordView.vue'
import ResetPasswordView from '@/views/auth/ResetPasswordView.vue'

// Legal views (public)
import PrivacyPolicyView from '@/views/legal/PrivacyPolicyView.vue'
import TermsOfServiceView from '@/views/legal/TermsOfServiceView.vue'

// Dashboard views
import DashboardView from '@/views/DashboardView.vue'
import AppointmentsView from '@/views/AppointmentsView.vue'
import PatientsView from '@/views/PatientsView.vue'
import PatientAddView from '@/views/patients/PatientAddView.vue'
import PatientEditView from '@/views/patients/PatientEditView.vue'
import TreatmentsView from '@/views/TreatmentsView.vue'
import BillingView from '@/views/BillingView.vue'
import StaffView from '@/views/StaffView.vue'
import InventoryView from '@/views/InventoryView.vue'
import ReportsView from '@/views/ReportsView.vue'
import CashRegisterView from '@/views/CashRegisterView.vue'
import AttendanceView from '@/views/AttendanceView.vue'
import PayrollView from '@/views/PayrollView.vue'
import ActivityView from '@/views/ActivityView.vue'
import SettingsView from '@/views/SettingsView.vue'

const routes = [
  // Auth routes (no sidebar)
  {
    path: '/',
    component: AuthLayout,
    children: [
      { path: '',        redirect: '/sign-in' },
      { path: 'sign-in',          name: 'sign-in',          component: SignInView         },
      { path: 'accept-invite',    name: 'accept-invite',    component: AcceptInviteView   },
      { path: 'forgot-password',  name: 'forgot-password',  component: ForgotPasswordView },
      { path: 'reset-password',   name: 'reset-password',   component: ResetPasswordView  },
      { path: 'privacy-policy',   name: 'privacy-policy',   component: PrivacyPolicyView  },
      { path: 'terms-of-service', name: 'terms-of-service', component: TermsOfServiceView },
    ],
  },

  // Dashboard routes (with sidebar)
  {
    path: '/',
    component: DashboardLayout,
    meta: { requiresAuth: true },
    children: [
      { path: '',              redirect: '/dashboard' },
      { path: 'dashboard',    name: 'dashboard',    component: DashboardView    },
      { path: 'appointments', name: 'appointments', component: AppointmentsView },
      { path: 'patients',          name: 'patients',      component: PatientsView    },
      { path: 'patients/new',      name: 'patient-new',   component: PatientAddView  },
      { path: 'patients/:id/edit', name: 'patient-edit',  component: PatientEditView },
      { path: 'treatments',   name: 'treatments',   component: TreatmentsView   },
      { path: 'billing',      name: 'billing',      component: BillingView      },
      { path: 'staff',        name: 'staff',        component: StaffView,        meta: { requiresAuth: true, minRole: 'admin' } },
      { path: 'inventory',    name: 'inventory',    component: InventoryView    },
      { path: 'transfers',      redirect: '/inventory?tab=history'  },
      { path: 'batch-transfer', redirect: '/inventory?tab=transfer' },
      { path: 'reports',         name: 'reports',         component: ReportsView      },
      { path: 'cash-register',   name: 'cash-register',   component: CashRegisterView },
      { path: 'attendance',      name: 'attendance',       component: AttendanceView   },
      { path: 'payroll',         name: 'payroll',          component: PayrollView,      meta: { requiresAuth: true, minRole: 'admin' } },
      { path: 'activity',        name: 'activity',        component: ActivityView,     meta: { requiresAuth: true, minRole: 'admin' } },
      { path: 'settings',     name: 'settings',     component: SettingsView     },
    ],
  },

  // Catch-all
  { path: '/:pathMatch(.*)*', redirect: '/sign-in' },
]

const router = createRouter({
  history: createWebHistory(),
  routes,
  scrollBehavior: () => ({ top: 0 }),
})

// Track whether we've validated the session this page load.
// We only hit the server once per load — subsequent navigations
// within the same session use the in-memory user state.
let sessionValidated = false

router.beforeEach(async (to) => {
  const auth = useAuthStore()

  if (!to.meta.requiresAuth) {
    // Already logged in — redirect away from sign-in to dashboard
    if (to.name === 'sign-in' && auth.isLoggedIn) {
      return { name: 'dashboard' }
    }
    return
  }

  // Protected route — no local session at all → sign in
  if (!auth.isLoggedIn) {
    return { name: 'sign-in' }
  }

  // First navigation after page load: validate the token against the server.
  // This catches expired tokens that are still in localStorage.
  if (!sessionValidated) {
    sessionValidated = true
    await auth.fetchMe()

    // fetchMe clears the session if the token is invalid
    if (!auth.isLoggedIn) {
      return { name: 'sign-in' }
    }
  }

  // Role-based access control — redirect to dashboard if insufficient role
  const minRole = to.meta.minRole
  if (minRole) {
    const HIERARCHY = ['staff', 'dentist', 'admin', 'owner']
    const userLevel = HIERARCHY.indexOf(auth.user?.role)
    const required  = HIERARCHY.indexOf(minRole)
    if (userLevel < required) {
      return { name: 'dashboard' }
    }
  }
})

// Reset the validation flag when the user logs out so the next
// login + navigation triggers a fresh server check.
router.afterEach(() => {
  const auth = useAuthStore()
  if (!auth.isLoggedIn) {
    sessionValidated = false
  }
})

export default router
