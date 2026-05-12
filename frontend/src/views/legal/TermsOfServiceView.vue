<template>
  <div class="page">
    <div class="container-narrow py-4">

      <!-- Header -->
      <div class="text-center mb-4">
        <RouterLink to="/sign-in" class="navbar-brand d-inline-flex align-items-center gap-2 mb-3">
          <LogoIcon width="36" height="36" id="tos-top" aria-hidden="true" />
          <span class="fs-3 fw-bold text-body">{{ APP_NAME }}</span>
        </RouterLink>
      </div>

      <!-- Content -->
      <div class="card">
        <div class="card-header">
          <div>
            <h1 class="card-title">Terms of Service</h1>
            <div class="text-secondary">Last updated: January 2025</div>
          </div>
        </div>
        <div class="card-body">

          <section class="mb-4">
            <h2 class="h4 mb-2">1. Acceptance of Terms</h2>
            <p>
              By accessing or using the {{ APP_NAME }} platform ("Service"), you agree to be bound by these
              Terms of Service. If you do not agree to these terms, do not use the Service.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">2. Description of Service</h2>
            <p>
              {{ APP_NAME }} is a dental clinic management system that provides tools for appointment scheduling,
              patient records management, billing, treatment planning, and related clinical operations.
              The Service is intended for use by authorized clinic staff only.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">3. User Accounts</h2>
            <ul>
              <li>Access is granted by invitation from a clinic administrator.</li>
              <li>You are responsible for maintaining the confidentiality of your login credentials.</li>
              <li>You must notify the clinic administrator immediately of any unauthorized use of your account.</li>
              <li>Sharing accounts or credentials with unauthorized persons is strictly prohibited.</li>
            </ul>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">4. Acceptable Use</h2>
            <p>You agree to:</p>
            <ul>
              <li>Use the Service only for legitimate clinic operations.</li>
              <li>Access only patient records necessary for your role and duties.</li>
              <li>Comply with all applicable laws, including the Data Privacy Act of 2012 (RA 10173) and its Implementing Rules and Regulations.</li>
              <li>Maintain the confidentiality of all patient information accessed through the Service.</li>
              <li>Report any suspected data breaches or security incidents immediately.</li>
            </ul>
            <p>You agree NOT to:</p>
            <ul>
              <li>Access, copy, or export patient data for purposes unrelated to clinical care.</li>
              <li>Attempt to circumvent access controls or security measures.</li>
              <li>Share patient information with unauthorized third parties.</li>
              <li>Use the Service to store or transmit malicious software.</li>
            </ul>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">5. Data Privacy &amp; Confidentiality</h2>
            <p>
              The Service processes sensitive personal information and personal health information (PHI).
              All users are bound by the clinic's data privacy policies and applicable Philippine law.
              For details on how personal data is collected, used, and protected, see our
              <RouterLink to="/privacy-policy">Privacy Policy</RouterLink>.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">6. Intellectual Property</h2>
            <p>
              The Service, including its software, design, and documentation, is the property of the
              clinic and its licensors. You are granted a limited, non-transferable license to use the
              Service for its intended purpose during your authorized access period.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">7. Service Availability</h2>
            <p>
              We strive to maintain high availability but do not guarantee uninterrupted access.
              The Service may be temporarily unavailable for maintenance, updates, or due to
              circumstances beyond our control.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">8. Limitation of Liability</h2>
            <p>
              To the maximum extent permitted by law, the Service is provided "as is" without warranties
              of any kind. We shall not be liable for any indirect, incidental, or consequential damages
              arising from your use of the Service.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">9. Termination</h2>
            <p>
              Your access may be terminated at any time by a clinic administrator. Upon termination,
              your right to access the Service ceases immediately. Obligations regarding data
              confidentiality survive termination.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">10. Governing Law</h2>
            <p>
              These Terms are governed by the laws of the Republic of the Philippines. Any disputes
              shall be resolved in the courts of competent jurisdiction in the Philippines.
            </p>
          </section>

          <section class="mb-4">
            <h2 class="h4 mb-2">11. Changes to Terms</h2>
            <p>
              We may update these Terms from time to time. Continued use of the Service after changes
              constitutes acceptance of the revised Terms. Material changes will be communicated to
              active users.
            </p>
          </section>

          <section>
            <h2 class="h4 mb-2">12. Contact</h2>
            <p>
              For questions about these Terms, contact the clinic administrator or Data Protection Officer.
            </p>
          </section>

        </div>
      </div>

      <!-- Back link -->
      <div class="text-center mt-3">
        <RouterLink :to="isLoggedIn ? '/dashboard' : '/sign-in'" class="link-secondary">
          <i class="icon ti ti-arrow-left me-1"></i> {{ isLoggedIn ? 'Back to dashboard' : 'Back to sign in' }}
        </RouterLink>
      </div>

    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { APP_NAME } from '@/config/app'
import LogoIcon from '@/components/icons/LogoIcon.vue'

const authStore = useAuthStore()
const isLoggedIn = computed(() => authStore.isLoggedIn)
</script>

<style scoped>
.container-narrow {
  max-width: 900px;
}
</style>
