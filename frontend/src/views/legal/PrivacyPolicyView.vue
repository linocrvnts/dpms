<template>
  <div class="page">
    <div class="container-narrow py-4">

      <!-- Header -->
      <div class="text-center mb-4">
        <RouterLink to="/sign-in" class="navbar-brand d-inline-flex align-items-center gap-2 mb-3">
          <LogoIcon width="36" height="36" id="privacy-top" aria-hidden="true" />
          <span class="fs-3 fw-bold text-body">{{ APP_NAME }}</span>
        </RouterLink>
      </div>

      <!-- Loading -->
      <div v-if="loading" class="card card-body text-center text-secondary py-5">
        <div class="spinner-border spinner-border-sm me-2" role="status"></div>
        Loading privacy policy…
      </div>

      <!-- Error -->
      <div v-else-if="error" class="card card-body text-center text-secondary py-5">
        <div><i class="ti ti-alert-triangle" style="font-size:3rem;opacity:.3;"></i></div>
        <div class="mt-2">{{ error }}</div>
        <button class="btn btn-ghost-secondary mt-3" @click="loadData">Retry</button>
      </div>

      <!-- Content -->
      <template v-else>
        <div class="card">
          <div class="card-header">
            <div>
              <h1 class="card-title">{{ notice?.title || 'Privacy Policy' }}</h1>
              <div class="text-secondary" v-if="notice">
                Version {{ notice.version }}
                <span v-if="notice.publishedAt"> · Effective {{ formatDate(notice.publishedAt) }}</span>
              </div>
            </div>
          </div>
          <div class="card-body">

            <!-- Published notice body -->
            <div v-if="notice" class="privacy-notice-body" v-html="renderNoticeBody(notice.body)"></div>

          </div>

          <!-- Processing purposes (dynamic from backend, flush with card edges) -->
          <template v-if="purposes.length">
            <div class="card-body border-top">
              <h2 class="h3 mb-3">Data Processing Purposes</h2>
              <p class="text-secondary mb-0">
                The following table details how we process your personal information, the lawful basis for each purpose,
                data categories involved, retention periods, and who may receive your data.
              </p>
            </div>

            <div class="table-responsive border-top">
              <table class="table table-vcenter table-sm card-table">
                <thead>
                  <tr>
                    <th>Purpose</th>
                    <th>Lawful Basis</th>
                    <th>Data Categories</th>
                    <th>Retention</th>
                    <th>Recipients</th>
                    <th>Consent Required</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="p in purposes" :key="p.id">
                    <td>
                      <div class="fw-semibold">{{ p.name }}</div>
                      <div class="text-secondary small">{{ p.description }}</div>
                    </td>
                    <td><span class="badge bg-blue-lt">{{ formatLawfulBasis(p.lawfulBasis) }}</span></td>
                    <td>
                      <span v-for="(cat, i) in p.dataCategories" :key="cat" class="small">
                        {{ formatCategory(cat) }}<span v-if="i < p.dataCategories.length - 1">, </span>
                      </span>
                    </td>
                    <td>{{ p.retentionDays ? formatRetention(p.retentionDays) : 'Duration of care' }}</td>
                    <td>
                      <span v-for="(r, i) in p.sharingRecipients" :key="r" class="small">
                        {{ formatRecipient(r) }}<span v-if="i < p.sharingRecipients.length - 1">, </span>
                      </span>
                    </td>
                    <td>
                      <span v-if="p.consentRequired" class="badge bg-yellow-lt">Yes</span>
                      <span v-else class="badge bg-green-lt">No</span>
                      <div v-if="p.withdrawalAllowed" class="text-secondary small mt-1">Withdrawal allowed</div>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>

          <div class="card-body border-top">
            <!-- Your rights section -->
            <h2 class="h3 mb-3">Your Rights Under RA 10173</h2>
            <p>As a data subject, you have the following rights:</p>
            <div class="row g-3">
              <div class="col-md-6" v-for="right in dataSubjectRights" :key="right.title">
                <div class="d-flex align-items-start gap-2">
                  <i :class="`icon ti ti-${right.icon} text-primary flex-shrink-0`"></i>
                  <div>
                    <div class="fw-semibold">{{ right.title }}</div>
                    <div class="text-secondary small">{{ right.description }}</div>
                  </div>
                </div>
              </div>
            </div>
            <p class="mt-3 text-secondary">
              To exercise any of these rights, please contact our Data Protection Officer at the clinic reception
              or through our official communication channels. We will respond within the timeframes prescribed by law.
            </p>
          </div>

          <!-- Data Storage table (flush with card edges) -->
          <div class="card-body border-top">
            <h2 class="h3 mb-3">Data Storage &amp; International Transfers</h2>
            <p class="mb-0">
              Your personal data is stored and processed exclusively within
              <strong>Amazon Web Services (AWS) Asia Pacific — Singapore (ap-southeast-1)</strong>.
              This region was selected for its proximity to the Philippines and compliance with applicable data protection standards.
            </p>
          </div>

          <div class="table-responsive border-top">
            <table class="table table-vcenter table-sm card-table">
              <thead>
                <tr>
                  <th>Service</th>
                  <th>Purpose</th>
                  <th>Location</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>Database (Amazon RDS)</td>
                  <td>Patient records, clinical data, billing</td>
                  <td>Singapore (ap-southeast-1)</td>
                </tr>
                <tr>
                  <td>File Storage (Amazon S3)</td>
                  <td>Patient files, x-rays, avatars</td>
                  <td>Singapore (ap-southeast-1)</td>
                </tr>
                <tr>
                  <td>Email (Amazon SES)</td>
                  <td>Transactional notifications</td>
                  <td>Singapore (ap-southeast-1)</td>
                </tr>
                <tr>
                  <td>CDN (CloudFront)</td>
                  <td>Static assets only (no personal data)</td>
                  <td>Global edge (no PII cached)</td>
                </tr>
              </tbody>
            </table>
          </div>

          <div class="card-body border-top">
            <p>
              <strong>Cloud service provider:</strong> Amazon Web Services, Inc. acts as a data processor
              under the AWS Data Processing Addendum. AWS maintains ISO 27001, ISO 27018, SOC 2, and
              HIPAA-eligible service certifications.
            </p>
            <p>
              No cross-border transfer of personal data occurs. All persistent data remains within the
              approved hosting region. Should this change in the future, we will update this policy and
              ensure appropriate safeguards (such as Standard Contractual Clauses) are in place.
            </p>
          </div>

          <div class="card-body border-top">
            <h2 class="h3 mb-3">Contact &amp; Escalation</h2>
            <p>
              For privacy-related concerns, data subject requests, or to report a potential data breach,
              contact our Data Protection Officer (DPO) at the clinic reception or through our official communication channels.
            </p>
            <p>
              If you believe your data privacy rights have been violated, you may file a complaint with the
              <strong>National Privacy Commission (NPC)</strong> of the Philippines:
            </p>
            <ul class="list-unstyled ms-3">
              <li><i class="icon ti ti-world me-1"></i> <a href="https://www.privacy.gov.ph" target="_blank" rel="noopener">www.privacy.gov.ph</a></li>
              <li><i class="icon ti ti-mail me-1"></i> complaints@privacy.gov.ph</li>
            </ul>
          </div>
          <div class="card-footer text-secondary text-center">
            <small v-if="notice">
              Privacy Notice v{{ notice.version }}
              <span v-if="notice.publishedAt"> · Published {{ formatDate(notice.publishedAt) }}</span>
            </small>
          </div>
        </div>

        <!-- Back link -->
        <div class="text-center mt-3">
          <RouterLink :to="isLoggedIn ? '/dashboard' : '/sign-in'" class="link-secondary">
            <i class="icon ti ti-arrow-left me-1"></i> {{ isLoggedIn ? 'Back to dashboard' : 'Back to sign in' }}
          </RouterLink>
        </div>
      </template>

    </div>
  </div>
</template>

<script setup>
import { onMounted, computed } from 'vue'
import { RouterLink } from 'vue-router'
import { storeToRefs } from 'pinia'
import { useAuthStore } from '@/stores/auth'
import { usePrivacyStore } from '@/stores/privacy'
import { APP_NAME } from '@/config/app'
import LogoIcon from '@/components/icons/LogoIcon.vue'

const authStore = useAuthStore()
const isLoggedIn = computed(() => authStore.isLoggedIn)

const store = usePrivacyStore()
const { notice, purposes, loading, error } = storeToRefs(store)

const dataSubjectRights = [
  { icon: 'info-circle', title: 'Right to Be Informed', description: 'Know how your data is collected, used, and shared.' },
  { icon: 'eye', title: 'Right to Access', description: 'Obtain a copy of your personal data we hold.' },
  { icon: 'pencil', title: 'Right to Correction', description: 'Request correction of inaccurate or incomplete data.' },
  { icon: 'trash', title: 'Right to Erasure', description: 'Request deletion of your data (subject to legal retention).' },
  { icon: 'hand-stop', title: 'Right to Object', description: 'Object to processing based on legitimate interest.' },
  { icon: 'lock', title: 'Right to Blocking', description: 'Suspend or restrict processing of your data.' },
  { icon: 'download', title: 'Right to Portability', description: 'Receive your data in a structured, machine-readable format.' },
  { icon: 'scale', title: 'Right to Damages', description: 'Claim compensation for damages from unauthorized processing.' },
]

function loadData() {
  store.fetchAll()
}

onMounted(loadData)

function formatDate(iso) {
  if (!iso) return ''
  return new Date(iso).toLocaleDateString('en-PH', { year: 'numeric', month: 'long', day: 'numeric' })
}

function formatLawfulBasis(basis) {
  const map = {
    CONSENT: 'Consent',
    CONTRACT: 'Contract',
    LEGAL_OBLIGATION: 'Legal Obligation',
    VITAL_INTEREST: 'Vital Interest',
    PUBLIC_AUTHORITY: 'Public Authority',
    LEGITIMATE_INTEREST: 'Legitimate Interest',
  }
  return map[basis] || basis
}

function formatCategory(cat) {
  return cat.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase())
}

function formatRecipient(r) {
  return r.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase())
}

function formatRetention(days) {
  if (days >= 365) {
    const years = Math.round(days / 365)
    return `${years} year${years > 1 ? 's' : ''}`
  }
  return `${days} days`
}

function renderNoticeBody(body) {
  if (!body) return ''
  // Convert plain text with numbered sections to basic HTML
  return body
    .split('\n\n')
    .map(paragraph => {
      // Headings: lines that are ALL CAPS or start with a number followed by a period
      if (/^\d+\.\s+[A-Z]/.test(paragraph)) {
        const [first, ...rest] = paragraph.split('\n')
        return `<h3 class="h4 mb-2">${first}</h3><p>${rest.join('<br>')}</p>`
      }
      if (/^[A-Z\s]{5,}$/.test(paragraph.split('\n')[0])) {
        return `<h3 class="h4 mb-2">${paragraph}</h3>`
      }
      return `<p>${paragraph.replace(/\n/g, '<br>')}</p>`
    })
    .join('')
}
</script>

<style scoped>
.container-narrow {
  max-width: 900px;
}
</style>
