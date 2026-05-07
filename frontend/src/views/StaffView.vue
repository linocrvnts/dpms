<template>
  <PageHeader title="Staff" pretitle="Team">
    <template #actions>
      <button class="btn btn-primary" @click="openInvite">
        <i class="icon ti ti-user-plus me-1"></i> Add Staff Member
      </button>
    </template>
  </PageHeader>

  <div class="page-body">
    <div class="container-xl">

      <!-- Success alert -->
      <div v-if="saved" class="alert alert-success alert-dismissible mb-4" role="alert">
        <div class="alert-icon"><i class="icon ti ti-check"></i></div>
        <div>
          <h4 class="alert-heading">Staff updated</h4>
          <div class="alert-description">{{ savedMessage }}</div>
        </div>
        <a class="btn-close" @click="saved = false" aria-label="close"></a>
      </div>

      <!-- Loading -->
      <div v-if="loading" class="card">
        <div class="card-body text-center text-secondary py-5">
          <div class="spinner-border spinner-border-sm me-2" role="status"></div>
          Loading staff…
        </div>
      </div>

      <!-- Empty -->
      <div v-else-if="staff.length === 0" class="empty py-5">
        <div class="empty-icon">
          <i class="ti ti-users" style="font-size:3rem;"></i>
        </div>
        <p class="empty-title">No staff found</p>
        <p class="empty-subtitle text-secondary">
          Add your first staff member to get started.
        </p>
        <div class="empty-action">
          <button class="btn btn-primary" @click="openInvite">
            <i class="icon ti ti-user-plus me-1"></i> Add Staff
          </button>
        </div>
      </div>

      <!-- Grid -->
      <div v-else class="row row-cards">
        <div v-for="member in paginated" :key="member.id" class="col-md-6 col-lg-4">
          <div class="card" :class="{ 'opacity-50': !member.isActive }">
            <div class="card-body p-4 text-center">
              <UserAvatar
                :thumbnail-url="member.avatarThumbnailUrl"
                :original-url="member.avatarUrl"
                :name="fullName(member)"
                size="xl"
                extra-class="mb-3"
              />
              <h3 class="m-0 mb-1">{{ fullName(member) }}</h3>
              <div class="text-secondary">{{ member.specialization ?? roleLabel(member.role) }}</div>
              <div class="mt-2 mb-3 d-flex flex-wrap gap-1 justify-content-center">
                <span :class="`badge bg-${roleBadgeColor(member.role)}-lt`">
                  {{ roleLabel(member.role) }}
                </span>
                <span v-if="member.branchName" class="badge bg-secondary-lt">
                  {{ member.branchName }}
                </span>
                <span v-if="!member.isActive" class="badge bg-danger-lt">Inactive</span>
                <span v-if="hasPendingInvite(member)" class="badge bg-yellow-lt">Pending Invite</span>
              </div>
              <div v-if="member.yearsExperience" class="text-secondary small">
                {{ member.yearsExperience }} yr{{ member.yearsExperience !== 1 ? 's' : '' }} experience
              </div>
            </div>
            <div class="d-flex">
              <a href="#" class="card-btn" @click.prevent="openEdit(member)">
                <i class="icon ti ti-edit me-2"></i>Edit
              </a>
              <a v-if="hasPendingInvite(member)" href="#" class="card-btn"
                 @click.prevent="resendInvite(member)">
                <i class="icon ti ti-mail-forward me-2"></i>Resend Invite
              </a>
              <a v-if="hasPendingInvite(member)" href="#" class="card-btn text-warning"
                 @click.prevent="revokeInvite(member)">
                <i class="icon ti ti-user-x me-2"></i>Revoke Invite
              </a>
              <a v-if="member.isActive && !hasPendingInvite(member)" href="#" class="card-btn text-danger"
                 @click.prevent="toggleActive(member)">
                <i class="icon ti ti-user-off me-2"></i>Deactivate
              </a>
              <a v-if="!member.isActive" href="#" class="card-btn text-success"
                 @click.prevent="toggleActive(member)">
                <i class="icon ti ti-user-check me-2"></i>Reactivate
              </a>
            </div>
          </div>
        </div>
      </div>

      <!-- Pagination -->
      <div v-if="staff.length > 0" class="d-flex mt-4">
        <p class="m-0 text-secondary me-auto align-self-center">
          Showing <strong>{{ paginated.length }}</strong> of <strong>{{ staff.length }}</strong> staff members
        </p>
        <AppPagination
          :current-page="currentPage"
          :total-pages="totalPages"
          :page-numbers="pageNumbers"
          @prev="prev"
          @next="next"
          @go-to="goTo"
        />
      </div>

    </div>
  </div>

  <!-- ── Invite modal ──────────────────────────────────────────────────── -->
  <AppModal id="modal-invite-staff" title="Add Staff Member" v-model="showInviteModal">
    <div v-if="inviteError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ inviteError }}</div>
      <a class="btn-close" @click="inviteError = ''" aria-label="close"></a>
    </div>

    <form id="invite-form" @submit.prevent="saveInvite">
      <div class="row g-3">
        <div class="col-md-6">
          <label class="form-label required" for="inv-first-name">First name</label>
          <input type="text" class="form-control" id="inv-first-name"
                 v-model="inviteForm.firstName" placeholder="First name" />
        </div>
        <div class="col-md-6">
          <label class="form-label required" for="inv-last-name">Last name</label>
          <input type="text" class="form-control" id="inv-last-name"
                 v-model="inviteForm.lastName" placeholder="Last name" />
        </div>
        <div class="col-md-6">
          <label class="form-label required" for="inv-email">Email address</label>
          <input type="email" class="form-control" id="inv-email"
                 v-model="inviteForm.email" :placeholder="emailPlaceholder" />
        </div>
        <div class="col-md-6">
          <label class="form-label required" for="inv-role">Role</label>
          <select class="form-select" id="inv-role" v-model="inviteForm.role">
            <option value="dentist">Dentist</option>
            <option value="staff">Staff</option>
            <option v-if="isOwner" value="admin">Admin (Manager)</option>
          </select>
        </div>
        <div class="col-md-6">
          <label class="form-label" for="inv-specialization">Specialization / Job title</label>
          <input type="text" class="form-control" id="inv-specialization"
                 v-model="inviteForm.specialization"
                 placeholder="e.g. Dental Assistant, Receptionist" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="inv-branch">Primary Branch</label>
          <select class="form-select" id="inv-branch" v-model="inviteForm.branchId">
            <option :value="null">— No fixed branch —</option>
            <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
          </select>
        </div>

      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="invite-form" class="btn btn-primary" :disabled="inviteLoading">
        <span v-if="inviteLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
        <i v-else class="icon ti ti-user-plus me-1"></i>
        Add Staff Member
      </button>
    </template>
  </AppModal>

  <!-- ── Edit modal ────────────────────────────────────────────────────── -->
  <AppModal id="modal-edit-staff" title="Edit Staff Member" v-model="showEditModal">
    <div v-if="editError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ editError }}</div>
      <a class="btn-close" @click="editError = ''" aria-label="close"></a>
    </div>

    <form id="edit-form" @submit.prevent="saveEdit">
      <div class="row g-3">
        <div class="col-12">
          <label class="form-label" for="edit-specialization">Specialization / Job title</label>
          <input type="text" class="form-control" id="edit-specialization"
                 v-model="editForm.specialization"
                 placeholder="e.g. General Dentistry, Dental Assistant" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="edit-phone">Mobile number</label>
          <input type="tel" class="form-control" id="edit-phone"
                 :value="editPhone.rawValue.value"
                 @input="editPhone.onInput"
                 :placeholder="phonePlaceholder" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="edit-experience">Years of experience</label>
          <input type="number" class="form-control" id="edit-experience"
                 v-model.number="editForm.yearsExperience" min="0" placeholder="0" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="edit-branch">Primary Branch</label>
          <select class="form-select" id="edit-branch" v-model="editForm.branchId">
            <option :value="null">— No fixed branch —</option>
            <option v-for="b in branches" :key="b.id" :value="b.id">{{ b.name }}</option>
          </select>
          <small class="form-hint">Leave blank if this staff member rotates across branches.</small>
        </div>
        <div class="col-12">
          <label class="form-label" for="edit-bio">Bio</label>
          <textarea class="form-control" id="edit-bio" rows="3"
                    v-model="editForm.bio" placeholder="Brief professional bio…"></textarea>
        </div>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="edit-form" class="btn btn-primary" :disabled="editLoading">
        <span v-if="editLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
        Save Changes
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, computed, onMounted } from 'vue'
import { useAuthStore } from '@/stores/auth'
import { useBranchesStore } from '@/stores/branches'
import { usePhoneInput } from '@/composables/usePhoneInput'
import { usePagination } from '@/composables/usePagination'
import { gql } from '@/lib/gqlClient'
import PageHeader from '@/components/ui/PageHeader.vue'
import AppModal from '@/components/ui/AppModal.vue'
import AppPagination from '@/components/ui/AppPagination.vue'
import UserAvatar from '@/components/ui/UserAvatar.vue'

const auth        = useAuthStore()
const branchStore = useBranchesStore()
const isOwner     = computed(() => auth.user?.role === 'owner')

// ── GraphQL ───────────────────────────────────────────────────
const STAFF_QUERY = `
  query {
    staff(activeOnly: false) {
      id firstName lastName email role
      specialization phone bio yearsExperience
      branchId branchName isActive avatarUrl avatarThumbnailUrl
      hasPendingInvite createdAt
    }
  }
`

const INVITE_MUTATION = `
  mutation InviteUser($input: InviteUserInput!) {
    inviteUser(input: $input) {
      user { id firstName lastName email role isActive createdAt }
      inviteLink
    }
  }
`

const RESEND_INVITE_MUTATION = `
  mutation ResendInvite($userId: UUID!) {
    resendInvite(userId: $userId) {
      user { id firstName lastName email role isActive createdAt }
      inviteLink
    }
  }
`

const REVOKE_INVITE_MUTATION = `
  mutation RevokeInvite($userId: UUID!) {
    revokeInvite(userId: $userId)
  }
`

const UPDATE_STAFF_MUTATION = `
  mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
    updateStaff(id: $id, input: $input) {
      id firstName lastName email role
      specialization phone bio yearsExperience
      branchId branchName isActive
      avatarUrl avatarThumbnailUrl
      hasPendingInvite createdAt
    }
  }
`

// ── State ─────────────────────────────────────────────────────
const staff   = ref([])
const loading = ref(false)
const saved   = ref(false)
const savedMessage = ref('')

const { currentPage, totalPages, paginated, pageNumbers, prev, next, goTo } =
  usePagination(staff, 9)

const branches = computed(() => branchStore.branches)

// ── Pending invite tracking ───────────────────────────────────
const pendingInviteIds = reactive(new Set())

function hasPendingInvite(member) {
  return member.isActive && pendingInviteIds.has(member.id)
}

// ── Load ──────────────────────────────────────────────────────
onMounted(async () => {
  loading.value = true
  try {
    const [staffData] = await Promise.all([
      gql(STAFF_QUERY),
      branchStore.fetchBranches(false),
    ])
    staff.value = staffData.staff
    // Initialize pending invite tracking from server data
    for (const member of staffData.staff) {
      if (member.hasPendingInvite) {
        pendingInviteIds.add(member.id)
      }
    }
  } catch {
    // Non-fatal
  } finally {
    loading.value = false
  }
})

// ── Invite ────────────────────────────────────────────────────
const showInviteModal = ref(false)
const inviteLoading   = ref(false)
const inviteError     = ref('')

const inviteForm = reactive({
  firstName:      '',
  lastName:       '',
  email:          '',
  role:           'staff',
  specialization: '',
  branchId:       null,
})

const emailPlaceholder = import.meta.env.VITE_EMAIL_PLACEHOLDER || 'you@example.com'
const phonePlaceholder = import.meta.env.VITE_PHONE_PLACEHOLDER || '0900 000 0000'

function openInvite() {
  Object.assign(inviteForm, {
    firstName: '', lastName: '', email: '',
    role: 'staff', specialization: '', branchId: null,
  })
  inviteError.value = ''
  saved.value       = false
  showInviteModal.value = true
}

async function saveInvite() {
  inviteError.value = ''
  if (!inviteForm.firstName.trim() || !inviteForm.lastName.trim()) {
    inviteError.value = 'First and last name are required.'; return
  }
  if (!inviteForm.email.trim()) {
    inviteError.value = 'Email is required.'; return
  }

  inviteLoading.value = true
  try {
    const data = await gql(INVITE_MUTATION, {
      input: {
        firstName: inviteForm.firstName.trim(),
        lastName:  inviteForm.lastName.trim(),
        email:     inviteForm.email.trim(),
        role:      inviteForm.role,
      },
    })

    const newUser = data.inviteUser.user

    // If specialization or branch was provided, set it via updateStaff
    if (inviteForm.specialization.trim() || inviteForm.branchId) {
      const updated = await gql(UPDATE_STAFF_MUTATION, {
        id: newUser.id,
        input: {
          specialization: inviteForm.specialization.trim() || null,
          branchId:       inviteForm.branchId || null,
        },
      })
      staff.value.push({ ...updated.updateStaff, invitePending: true })
    } else {
      staff.value.push({
        ...newUser,
        specialization: null, phone: null, bio: null,
        yearsExperience: null, branchId: null, branchName: null,
        invitePending: true,
      })
    }
    pendingInviteIds.add(newUser.id)

    showInviteModal.value = false
    savedMessage.value    = 'Invitation sent. The user will receive an email to set their password.'
    saved.value           = true
  } catch (err) {
    inviteError.value = err.message ?? 'Failed to invite. Please try again.'
  } finally {
    inviteLoading.value = false
  }
}

// ── Edit ──────────────────────────────────────────────────────
const showEditModal = ref(false)
const editLoading   = ref(false)
const editError     = ref('')
const editingId     = ref(null)
const editPhone     = usePhoneInput('')

const editForm = reactive({
  specialization:  '',
  yearsExperience: null,
  branchId:        null,
  bio:             '',
})

function openEdit(member) {
  editingId.value = member.id
  Object.assign(editForm, {
    specialization:  member.specialization ?? '',
    yearsExperience: member.yearsExperience ?? null,
    branchId:        member.branchId ?? null,
    bio:             member.bio ?? '',
  })
  editPhone.setValue(member.phone ?? '')
  editError.value     = ''
  saved.value         = false
  showEditModal.value = true
}

async function saveEdit() {
  editError.value = ''
  editLoading.value = true
  try {
    const data = await gql(UPDATE_STAFF_MUTATION, {
      id: editingId.value,
      input: {
        specialization:  editForm.specialization.trim() || null,
        phone:           editPhone.payload.value || null,
        bio:             editForm.bio.trim() || null,
        yearsExperience: editForm.yearsExperience || null,
        branchId:        editForm.branchId || null,
      },
    })
    const idx = staff.value.findIndex(m => m.id === editingId.value)
    if (idx !== -1) staff.value[idx] = data.updateStaff
    showEditModal.value = false
    savedMessage.value  = 'Staff profile updated.'
    saved.value         = true
  } catch (err) {
    editError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    editLoading.value = false
  }
}

// ── Deactivate / Reactivate ───────────────────────────────────
async function toggleActive(member) {
  try {
    const data = await gql(UPDATE_STAFF_MUTATION, {
      id: member.id,
      input: { isActive: !member.isActive },
    })
    const idx = staff.value.findIndex(m => m.id === member.id)
    if (idx !== -1) staff.value[idx] = data.updateStaff
    savedMessage.value = member.isActive
      ? `${fullName(member)} has been deactivated.`
      : `${fullName(member)} has been reactivated.`
    saved.value = true
  } catch {
    // Non-fatal — could show a toast here
  }
}

// ── Resend Invite ─────────────────────────────────────────────
async function resendInvite(member) {
  try {
    await gql(RESEND_INVITE_MUTATION, { userId: member.id })
    savedMessage.value = 'Invitation resent. A new email has been sent.'
    saved.value = true
  } catch {
    // Non-fatal
  }
}

// ── Revoke Invite ─────────────────────────────────────────────
async function revokeInvite(member) {
  if (!window.confirm(`Revoke the invitation for ${fullName(member)}? This will deactivate their account.`)) {
    return
  }
  try {
    await gql(REVOKE_INVITE_MUTATION, { userId: member.id })
    const idx = staff.value.findIndex(m => m.id === member.id)
    if (idx !== -1) {
      staff.value[idx] = { ...staff.value[idx], isActive: false }
    }
    pendingInviteIds.delete(member.id)
    savedMessage.value = 'Invitation revoked.'
    saved.value = true
  } catch {
    // Non-fatal
  }
}

// ── Display helpers ───────────────────────────────────────────
function fullName(m) {
  const name = `${m.firstName} ${m.lastName}`.trim()
  return m.role === 'dentist' || m.role === 'owner' ? `Dr. ${name}` : name
}

function initials(m) {
  return `${m.firstName?.[0] ?? ''}${m.lastName?.[0] ?? ''}`.toUpperCase()
}

const ROLE_META = {
  owner:   { label: 'Owner',   color: '#d63939', badge: 'red'    },
  admin:   { label: 'Manager', color: '#f76707', badge: 'orange' },
  dentist: { label: 'Dentist', color: '#066fd1', badge: 'blue'   },
  staff:   { label: 'Staff',   color: '#2fb344', badge: 'green'  },
}

function roleLabel(role)      { return ROLE_META[role]?.label ?? role }
function roleColor(role)      { return ROLE_META[role]?.color ?? '#6c757d' }
function roleBadgeColor(role) { return ROLE_META[role]?.badge ?? 'secondary' }
</script>
