<template>
  <div class="card">
    <div class="card-header">
      <h3 class="card-title">Notes</h3>
      <div class="card-options">
        <button class="btn btn-primary btn-sm" @click="showAddForm = !showAddForm">
          <i class="icon ti ti-plus me-1"></i> Add Note
        </button>
      </div>
    </div>

    <!-- ── Error alert ───────────────────────────────────────────────── -->
    <div v-if="saveError" class="card-body py-3">
      <div class="alert alert-danger alert-dismissible mb-0" role="alert">
        <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
        <div>{{ saveError }}</div>
        <a class="btn-close" @click="saveError = ''" aria-label="close"></a>
      </div>
    </div>

    <!-- ── Inline create form ────────────────────────────────────────── -->
    <div v-if="showAddForm" class="card-body">
      <div class="mb-2">
        <textarea
          class="form-control"
          rows="4"
          v-model="newContent"
          placeholder="Write a note…"
          maxlength="5000"
        ></textarea>
        <div v-if="newContent.length > 4500" class="form-hint text-end">
          {{ newContent.length }} / 5,000
        </div>
      </div>
      <div class="d-flex gap-2">
        <button
          class="btn btn-primary btn-sm"
          :disabled="!newContent.trim() || saving"
          @click="doCreate"
        >
          <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
          Save
        </button>
        <button class="btn btn-ghost-secondary btn-sm" @click="cancelCreate">
          Cancel
        </button>
      </div>
    </div>

    <!-- ── Loading state ─────────────────────────────────────────────── -->
    <div v-if="loading" class="card-body text-center text-secondary py-5">
      <div class="spinner-border spinner-border-sm me-2" role="status"></div>
      Loading notes…
    </div>

    <!-- ── Empty state ───────────────────────────────────────────────── -->
    <div v-else-if="notes.length === 0" class="card-body text-center text-secondary py-5">
      No notes yet.
    </div>

    <!-- ── Notes list ────────────────────────────────────────────────── -->
    <template v-else>
      <div v-for="note in notes" :key="note.id" class="card-body">
        <!-- ── Edit mode ───────────────────────────────────────────── -->
        <template v-if="editingNoteId === note.id">
          <div class="mb-2">
            <textarea
              class="form-control"
              rows="4"
              v-model="editContent"
              maxlength="5000"
            ></textarea>
            <div v-if="editContent.length > 4500" class="form-hint text-end">
              {{ editContent.length }} / 5,000
            </div>
          </div>
          <div class="d-flex gap-2">
            <button
              class="btn btn-primary btn-sm"
              :disabled="!editContent.trim() || saving"
              @click="doUpdate(note.id)"
            >
              <span v-if="saving" class="spinner-border spinner-border-sm me-2" role="status"></span>
              Save
            </button>
            <button class="btn btn-ghost-secondary btn-sm" @click="cancelEdit">
              Cancel
            </button>
          </div>
        </template>

        <!-- ── Read mode ───────────────────────────────────────────── -->
        <template v-else>
          <div class="d-flex align-items-start">
            <div class="flex-fill" style="white-space: pre-wrap;">{{ note.content }}</div>
            <div class="ms-2 d-flex gap-1 flex-shrink-0">
              <button
                class="btn btn-sm btn-ghost-secondary"
                title="Edit"
                @click="startEdit(note)"
              >
                <i class="icon ti ti-edit"></i>
              </button>
              <button
                v-if="canDelete(note)"
                class="btn btn-sm btn-ghost-danger"
                title="Delete"
                @click="confirmDelete(note)"
              >
                <i class="icon ti ti-trash"></i>
              </button>
            </div>
          </div>
          <div class="mt-2 text-secondary small">
            <span>{{ note.createdByName ?? 'Unknown' }}</span>
            <span class="mx-1">·</span>
            <span>{{ formatDate(note.createdAt) }}</span>
            <template v-if="note.updatedBy && note.updatedBy !== note.createdBy">
              <span class="mx-1">·</span>
              <span>edited by {{ note.updatedByName ?? 'Unknown' }} on {{ formatDate(note.updatedAt) }}</span>
            </template>
          </div>
        </template>
      </div>
    </template>
  </div>

  <!-- ── Delete confirmation modal ─────────────────────────────────────── -->
  <AppModal v-model="showDeleteModal" id="delete-note-modal" title="Delete Note" size="sm">
    <p>Are you sure you want to delete this note?</p>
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
import AppModal from '@/components/ui/AppModal.vue'
import { gql } from '@/lib/gqlClient'
import { useAuthStore } from '@/stores/auth'

const props = defineProps({
  patientId: { type: String, required: true },
})

const auth = useAuthStore()

// ── State ─────────────────────────────────────────────────────────────────────
const loading        = ref(false)
const notes          = ref([])
const saveError      = ref('')

// Create
const showAddForm    = ref(false)
const newContent     = ref('')
const saving         = ref(false)

// Edit
const editingNoteId  = ref(null)
const editContent    = ref('')

// Delete
const showDeleteModal = ref(false)
const deletingNote    = ref(null)
const deleting        = ref(false)

// ── GraphQL ───────────────────────────────────────────────────────────────────
const NOTES_QUERY = `
  query PatientNotes($patientId: UUID!) {
    patientNotes(patientId: $patientId) {
      id patientId content
      createdBy createdByName
      updatedBy updatedByName
      createdAt updatedAt
    }
  }
`

const CREATE_NOTE = `
  mutation CreatePatientNote($input: CreatePatientNoteInput!) {
    createPatientNote(input: $input) {
      id patientId content
      createdBy createdByName
      updatedBy updatedByName
      createdAt updatedAt
    }
  }
`

const UPDATE_NOTE = `
  mutation UpdatePatientNote($id: UUID!, $input: UpdatePatientNoteInput!) {
    updatePatientNote(id: $id, input: $input) {
      id patientId content
      createdBy createdByName
      updatedBy updatedByName
      createdAt updatedAt
    }
  }
`

const DELETE_NOTE = `
  mutation DeletePatientNote($id: UUID!) {
    deletePatientNote(id: $id)
  }
`

// ── Load notes ────────────────────────────────────────────────────────────────
async function loadNotes() {
  loading.value = true
  try {
    const data = await gql(NOTES_QUERY, { patientId: props.patientId })
    notes.value = data.patientNotes ?? []
  } catch (e) {
    console.error('loadNotes error:', e.message)
    notes.value = []
  } finally {
    loading.value = false
  }
}

onMounted(loadNotes)

// ── Create ────────────────────────────────────────────────────────────────────
async function doCreate() {
  if (!newContent.value.trim()) return
  saving.value = true
  saveError.value = ''
  try {
    const data = await gql(CREATE_NOTE, {
      input: { patientId: props.patientId, content: newContent.value },
    })
    notes.value.unshift(data.createPatientNote)
    showAddForm.value = false
    newContent.value = ''
  } catch (e) {
    saveError.value = e.message || 'Failed to save note'
  } finally {
    saving.value = false
  }
}

function cancelCreate() {
  showAddForm.value = false
  newContent.value = ''
}

// ── Edit ──────────────────────────────────────────────────────────────────────
function startEdit(note) {
  editingNoteId.value = note.id
  editContent.value = note.content
}

function cancelEdit() {
  editingNoteId.value = null
  editContent.value = ''
}

async function doUpdate(noteId) {
  if (!editContent.value.trim()) return
  saving.value = true
  saveError.value = ''
  try {
    const data = await gql(UPDATE_NOTE, {
      id: noteId,
      input: { content: editContent.value },
    })
    const idx = notes.value.findIndex((n) => n.id === noteId)
    if (idx !== -1) notes.value[idx] = data.updatePatientNote
    editingNoteId.value = null
    editContent.value = ''
  } catch (e) {
    saveError.value = e.message || 'Failed to update note'
  } finally {
    saving.value = false
  }
}

// ── Delete ────────────────────────────────────────────────────────────────────
function canDelete(note) {
  if (!auth.user) return false
  const role = auth.user.role
  if (role === 'admin' || role === 'owner') return true
  return note.createdBy === auth.user.id
}

function confirmDelete(note) {
  deletingNote.value = note
  showDeleteModal.value = true
}

async function doDelete() {
  if (!deletingNote.value) return
  deleting.value = true
  saveError.value = ''
  try {
    await gql(DELETE_NOTE, { id: deletingNote.value.id })
    notes.value = notes.value.filter((n) => n.id !== deletingNote.value.id)
    showDeleteModal.value = false
    deletingNote.value = null
  } catch (e) {
    showDeleteModal.value = false
    if (e.code === 'FORBIDDEN') {
      saveError.value = 'You do not have permission to delete this note.'
    } else {
      saveError.value = e.message || 'Failed to delete note'
    }
  } finally {
    deleting.value = false
  }
}

// ── Formatters ────────────────────────────────────────────────────────────────
function formatDate(iso) {
  if (!iso) return '—'
  return new Date(iso).toLocaleDateString('en-PH', {
    month: 'short', day: 'numeric', year: 'numeric',
  })
}
</script>
