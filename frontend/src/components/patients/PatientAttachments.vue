<template>
  <div class="card">
    <div class="card-header">
      <h3 class="card-title">Attachments</h3>
      <div class="card-options">
        <button class="btn btn-primary btn-sm" @click="showUploadArea = !showUploadArea">
          <i class="icon ti ti-upload me-1"></i> Upload File
        </button>
      </div>
    </div>

    <!-- ── Filter bar ──────────────────────────────────────────────────── -->
    <div class="card-body py-3">
      <div class="d-flex flex-wrap gap-2 align-items-center">
        <select class="form-select w-auto" v-model="categoryFilter" @change="loadAttachments">
          <option value="">All categories</option>
          <option value="xray">X-Ray</option>
          <option value="document">Document</option>
          <option value="photo">Photo</option>
          <option value="other">Other</option>
        </select>
        <div class="ms-auto d-flex align-items-center gap-2 text-secondary">
          Search:
          <div class="input-group input-group-flat w-auto">
            <span class="input-group-text"><i class="icon ti ti-search"></i></span>
            <input type="text" class="form-control" v-model="search"
                   placeholder="File name…" @input="onSearchInput" />
          </div>
        </div>
      </div>
    </div>

    <!-- ── Upload area ─────────────────────────────────────────────────── -->
    <div v-if="showUploadArea" class="card-body">
      <!-- Client-side validation error -->
      <div v-if="validationError" class="alert alert-danger alert-dismissible mb-3" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ validationError }}</div>
        <a class="btn-close" @click="validationError = ''" aria-label="close"></a>
      </div>

      <div class="row g-3">
        <div class="col-md-6">
          <label class="form-label">File</label>
          <input type="file" class="form-control" ref="fileInputRef"
                 accept="image/jpeg,image/png,image/webp,application/pdf"
                 @change="onFileSelected" />
          <div class="form-hint">JPEG, PNG, WebP, or PDF. Max 20 MB.</div>
        </div>
        <div class="col-md-3">
          <label class="form-label">Category</label>
          <select class="form-select" v-model="uploadCategory">
            <option value="xray">X-Ray</option>
            <option value="document">Document</option>
            <option value="photo">Photo</option>
            <option value="other">Other</option>
          </select>
        </div>
        <div class="col-md-3">
          <label class="form-label">Description</label>
          <input type="text" class="form-control" v-model="uploadDescription"
                 placeholder="Optional note…" />
        </div>
      </div>

      <!-- Progress bar -->
      <div v-if="uploader.isUploading.value" class="mt-3">
        <div class="progress">
          <div class="progress-bar" role="progressbar"
               :style="{ width: uploader.progress.value + '%' }"
               :aria-valuenow="uploader.progress.value" aria-valuemin="0" aria-valuemax="100">
            {{ uploader.progress.value }}%
          </div>
        </div>
      </div>

      <!-- Upload error -->
      <div v-if="uploader.error.value" class="alert alert-danger alert-dismissible mt-3 mb-0" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ uploader.error.value }}</div>
        <a class="btn-close" @click="uploader.reset()" aria-label="close"></a>
      </div>

      <!-- Upload actions -->
      <div class="mt-3 d-flex gap-2">
        <button class="btn btn-primary btn-sm"
                :disabled="!selectedFile || uploader.isUploading.value || saving"
                @click="doUpload">
          <span v-if="uploader.isUploading.value || saving"
                class="spinner-border spinner-border-sm me-2" role="status"></span>
          <i v-else class="icon ti ti-upload me-1"></i>
          Upload
        </button>
        <button v-if="uploader.isUploading.value" class="btn btn-ghost-secondary btn-sm"
                @click="uploader.abort()">
          Cancel
        </button>
        <button v-else class="btn btn-ghost-secondary btn-sm"
                @click="closeUploadArea">
          Close
        </button>
      </div>
    </div>

    <!-- ── Loading state ───────────────────────────────────────────────── -->
    <div v-if="loading" class="card-body text-center text-secondary py-5">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading attachments…
    </div>

    <!-- ── Empty state ─────────────────────────────────────────────────── -->
    <div v-else-if="attachments.length === 0" class="card-body text-center text-secondary py-5">
      No attachments yet.
    </div>

    <!-- ── Attachment list ──────────────────────────────────────────────── -->
    <div v-else class="table-responsive">
      <table class="table table-vcenter table-hover table-nowrap card-table">
        <thead>
          <tr>
            <th>File</th>
            <th>Category</th>
            <th>Size</th>
            <th>Uploaded</th>
            <th>By</th>
            <th class="w-1"></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="a in attachments" :key="a.id">
            <td>
              <div class="d-flex align-items-center">
                <span :class="`avatar avatar-sm bg-${catColor(a.category)}-lt me-2`">
                  <i :class="`ti ti-${catIcon(a.category)}`"></i>
                </span>
                <div>
                  <span class="text-truncate d-block" style="max-width:220px;">{{ a.fileName }}</span>
                  <span v-if="a.description" class="text-secondary small text-truncate d-block" style="max-width:220px;">{{ a.description }}</span>
                </div>
              </div>
            </td>
            <td><span :class="`badge bg-${catColor(a.category)}-lt`">{{ catLabel(a.category) }}</span></td>
            <td>{{ formatSize(a.fileSize) }}</td>
            <td>{{ formatDate(a.createdAt) }}</td>
            <td>{{ a.uploadedByName ?? '—' }}</td>
            <td>
              <TableDropdown>
                <a :href="a.url" target="_blank" class="dropdown-item">
                  <i class="ti ti-eye dropdown-item-icon"></i>View
                </a>
                <a :href="a.url" :download="a.fileName" class="dropdown-item">
                  <i class="ti ti-download dropdown-item-icon"></i>Download
                </a>
                <a href="#" class="dropdown-item text-danger" @click.prevent="confirmDelete(a)">
                  <i class="ti ti-trash dropdown-item-icon"></i>Delete
                </a>
              </TableDropdown>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>

  <!-- ── Delete confirmation modal ─────────────────────────────────────── -->
  <AppModal v-model="showDeleteModal" id="delete-attachment-modal" title="Delete Attachment" size="sm">
    <p>Are you sure you want to delete <strong>{{ deletingAttachment?.fileName }}</strong>?</p>
    <p class="text-secondary small mb-0">This action cannot be undone.</p>
    <template #footer-actions>
      <button class="btn btn-danger" :disabled="deleting" @click="doDelete">
        <span v-if="deleting" class="spinner-border spinner-border-sm me-2" role="status"></span>
        Delete
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import TableDropdown from '@/components/ui/TableDropdown.vue'
import AppModal from '@/components/ui/AppModal.vue'
import { useFileUpload } from '@/composables/useFileUpload'
import { gql } from '@/lib/gqlClient'

const props = defineProps({
  patientId: { type: String, required: true },
})

// ── Upload composable ─────────────────────────────────────────────────────────
const uploader = useFileUpload()

// ── State ─────────────────────────────────────────────────────────────────────
const loading       = ref(false)
const attachments   = ref([])
const categoryFilter = ref('')
const search        = ref('')

// Upload area
const showUploadArea   = ref(false)
const selectedFile     = ref(null)
const uploadCategory   = ref('other')
const uploadDescription = ref('')
const validationError  = ref('')
const saving           = ref(false)
const fileInputRef     = ref(null)

// Delete
const showDeleteModal    = ref(false)
const deletingAttachment = ref(null)
const deleting           = ref(false)

// ── Allowed types / max size (client-side mirror of backend) ──────────────────
const ALLOWED_TYPES = ['image/jpeg', 'image/png', 'image/webp', 'application/pdf']
const MAX_SIZE = 20 * 1024 * 1024 // 20 MB

// ── GraphQL ───────────────────────────────────────────────────────────────────
const ATTACHMENTS_QUERY = `
  query PatientAttachments($filter: PatientAttachmentFilter!) {
    patientAttachments(filter: $filter) {
      id patientId fileName contentType fileSize category
      description uploadedBy uploadedByName url createdAt
    }
  }
`

const ADD_ATTACHMENT = `
  mutation AddPatientAttachment($input: AddPatientAttachmentInput!) {
    addPatientAttachment(input: $input) {
      id fileName
    }
  }
`

const DELETE_ATTACHMENT = `
  mutation DeletePatientAttachment($id: UUID!) {
    deletePatientAttachment(id: $id)
  }
`

// ── Load attachments ──────────────────────────────────────────────────────────
async function loadAttachments() {
  loading.value = true
  try {
    const filter = { patientId: props.patientId }
    if (categoryFilter.value) filter.category = categoryFilter.value
    if (search.value.trim()) filter.search = search.value.trim()

    const data = await gql(ATTACHMENTS_QUERY, { filter })
    attachments.value = data.patientAttachments ?? []
  } catch (e) {
    console.error('loadAttachments error:', e.message)
    attachments.value = []
  } finally {
    loading.value = false
  }
}

let searchTimeout = null
function onSearchInput() {
  clearTimeout(searchTimeout)
  searchTimeout = setTimeout(loadAttachments, 300)
}

onMounted(loadAttachments)

// ── File selection + validation ───────────────────────────────────────────────
function onFileSelected(e) {
  validationError.value = ''
  const file = e.target.files?.[0]
  if (!file) { selectedFile.value = null; return }

  if (!ALLOWED_TYPES.includes(file.type)) {
    validationError.value = 'File type not allowed. Accepted: JPEG, PNG, WebP, PDF.'
    selectedFile.value = null
    return
  }
  if (file.size > MAX_SIZE) {
    validationError.value = 'File exceeds maximum size of 20 MB.'
    selectedFile.value = null
    return
  }

  selectedFile.value = file
}

// ── Upload flow ───────────────────────────────────────────────────────────────
async function doUpload() {
  if (!selectedFile.value) return
  validationError.value = ''

  // 1. Upload file to S3
  await uploader.upload(selectedFile.value, 'attachment', props.patientId)

  if (uploader.error.value || !uploader.uploadedKey.value) return

  // 2. Link to patient
  saving.value = true
  try {
    await gql(ADD_ATTACHMENT, {
      input: {
        patientId:   props.patientId,
        key:         uploader.uploadedKey.value,
        fileName:    selectedFile.value.name,
        contentType: selectedFile.value.type || 'application/octet-stream',
        fileSize:    selectedFile.value.size,
        category:    uploadCategory.value,
        description: uploadDescription.value.trim() || undefined,
      },
    })

    // 3. Reset and reload
    closeUploadArea()
    await loadAttachments()
  } catch (e) {
    uploader.error.value = e.message || 'Failed to save attachment'
  } finally {
    saving.value = false
  }
}

function closeUploadArea() {
  showUploadArea.value = false
  selectedFile.value = null
  uploadCategory.value = 'other'
  uploadDescription.value = ''
  validationError.value = ''
  uploader.reset()
  if (fileInputRef.value) fileInputRef.value.value = ''
}

// ── Delete flow ───────────────────────────────────────────────────────────────
function confirmDelete(a) {
  deletingAttachment.value = a
  showDeleteModal.value = true
}

async function doDelete() {
  if (!deletingAttachment.value) return
  deleting.value = true
  try {
    await gql(DELETE_ATTACHMENT, { id: deletingAttachment.value.id })
    showDeleteModal.value = false
    deletingAttachment.value = null
    await loadAttachments()
  } catch (e) {
    console.error('deleteAttachment error:', e.message)
  } finally {
    deleting.value = false
  }
}

// ── Category helpers ──────────────────────────────────────────────────────────
function catIcon(c) {
  switch (c) {
    case 'xray':     return 'bone'
    case 'document': return 'file-text'
    case 'photo':    return 'photo'
    default:         return 'paperclip'
  }
}
function catColor(c) {
  switch (c) {
    case 'xray':     return 'blue'
    case 'document': return 'green'
    case 'photo':    return 'purple'
    default:         return 'secondary'
  }
}
function catLabel(c) {
  switch (c) {
    case 'xray':     return 'X-Ray'
    case 'document': return 'Document'
    case 'photo':    return 'Photo'
    default:         return 'Other'
  }
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatSize(bytes) {
  if (bytes == null) return '—'
  if (bytes < 1024) return bytes + ' B'
  if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KB'
  return (bytes / (1024 * 1024)).toFixed(1) + ' MB'
}

function formatDate(iso) {
  if (!iso) return '—'
  return new Date(iso).toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}
</script>
