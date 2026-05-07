<template>
  <div class="patient-photo-upload text-center">
    <!-- Preview -->
    <div class="d-inline-block position-relative mb-2"
         @click="triggerFileInput"
         role="button"
         tabindex="0"
         aria-label="Upload patient photo"
         @keydown.enter.prevent="triggerFileInput">

      <!-- Image preview -->
      <span v-if="previewUrl && !imageLoadFailed"
            class="avatar avatar-xl avatar-rounded"
            :style="{ backgroundImage: `url(${previewUrl})` }">
      </span>
      <!-- Initials fallback -->
      <span v-else
            class="avatar avatar-xl avatar-rounded"
            :style="{ backgroundColor: avatarColor, color: '#fff', fontSize: '1.5rem', fontWeight: 600 }">
        {{ computedInitials }}
      </span>

      <!-- Hidden img to detect load failures (presigned URL expired, thumbnail not ready, etc.) -->
      <img v-if="previewUrl" :src="previewUrl" class="d-none"
           @error="onImageError" @load="imageLoadFailed = false" />

      <!-- Hover overlay (hidden during upload) -->
      <div v-if="!isUploading" class="photo-upload-overlay">
        <i class="ti ti-camera"></i>
      </div>

      <!-- Progress overlay -->
      <div v-if="isUploading" class="photo-upload-progress">
        <div class="spinner-border spinner-border-sm text-white" role="status"></div>
        <small class="text-white mt-1">{{ uploadProgress }}%</small>
      </div>
    </div>

    <!-- Actions -->
    <div class="d-flex justify-content-center gap-1">
      <button v-if="previewUrl && !isUploading" type="button"
              class="btn btn-sm btn-ghost-danger"
              @click="removePhoto">
        <i class="icon ti ti-x me-1"></i>Remove
      </button>
    </div>

    <!-- Error -->
    <div v-if="errorMsg" class="text-danger small mt-1">{{ errorMsg }}</div>

    <!-- Hint -->
    <div v-if="!previewUrl && !errorMsg" class="text-secondary small mt-1">
      Click to upload
    </div>

    <!-- Hidden file input -->
    <input type="file" ref="fileInputRef"
           accept="image/jpeg,image/png,image/webp"
           class="d-none"
           @change="onFileSelected" />
  </div>
</template>

<script setup>
import { ref, computed, watch, onUnmounted } from 'vue'
import { usePatientAssets } from '@/composables/usePatientAssets'

const { handleAsset403 } = usePatientAssets()

const props = defineProps({
  /** Preferred image URL — typically the thumbnail (for edit mode). */
  initialUrl:  { type: String, default: null },
  /** Fallback image URL — typically the original (for edit mode). Used when initialUrl fails. */
  fallbackUrl: { type: String, default: null },
  /** Patient first name (for initials fallback) */
  firstName:  { type: String, default: '' },
  /** Patient last name (for initials fallback) */
  lastName:   { type: String, default: '' },
  /** Disable interaction */
  disabled:   { type: Boolean, default: false },
  /** Whether an upload is currently in progress (driven by parent). */
  isUploading:    { type: Boolean, default: false },
  /** Upload progress percentage 0–100 (driven by parent). */
  uploadProgress: { type: Number, default: 0 },
})

const emit = defineEmits([
  /** Emits the selected File object, or null on remove */
  'update:file',
  /** Emits when user clicks Remove on an existing (server-side) photo */
  'remove',
])

const fileInputRef = ref(null)
const errorMsg     = ref('')
const selectedFile = ref(null)
const previewUrl   = ref(props.initialUrl ?? null)
const imageLoadFailed = ref(false)
// Tracks whether we've already fallen back from thumbnail to original
const triedFallback   = ref(false)
// Tracks whether we've already retried after re-issuing signed cookies
const triedCookieRetry = ref(false)

const ALLOWED_TYPES = ['image/jpeg', 'image/png', 'image/webp']
const MAX_SIZE = 10 * 1024 * 1024 // 10 MB

// ── Initials fallback ─────────────────────────────────────────────────────────
const computedInitials = computed(() => {
  const f = props.firstName?.trim()?.[0] ?? ''
  const l = props.lastName?.trim()?.[0] ?? ''
  return (f + l).toUpperCase() || '?'
})

const AVATAR_COLORS = ['#066fd1', '#2fb344', '#ae3ec9', '#f76707', '#d63939', '#be185d', '#4263eb']
const avatarColor = computed(() => {
  // Use only the first letter of each name so the color stays stable while typing
  const f = props.firstName?.trim()?.[0] ?? ''
  const l = props.lastName?.trim()?.[0] ?? ''
  const key = f + l
  if (!key) return AVATAR_COLORS[0]
  const idx = [...key].reduce((s, c) => s + c.charCodeAt(0), 0) % AVATAR_COLORS.length
  return AVATAR_COLORS[idx]
})

// ── Image error fallback chain ────────────────────────────────────────────────
// Chain: thumbnail → original → re-issue cookies + retry → initials
async function onImageError() {
  if (!triedFallback.value && props.fallbackUrl && previewUrl.value !== props.fallbackUrl) {
    // Thumbnail (or initial URL) failed — try the fallback (original) URL
    triedFallback.value = true
    previewUrl.value    = props.fallbackUrl
    imageLoadFailed.value = false
  } else if (!triedCookieRetry.value) {
    // Both URLs failed — might be expired signed cookies (403).
    // Re-issue cookies once and retry the preferred URL.
    triedCookieRetry.value = true
    const reissued = await handleAsset403()
    if (reissued) {
      // Force image reload by appending a cache-buster
      const baseUrl = props.initialUrl ?? props.fallbackUrl
      if (baseUrl) {
        triedFallback.value = false
        const sep = baseUrl.includes('?') ? '&' : '?'
        previewUrl.value = `${baseUrl}${sep}_r=${Date.now()}`
        imageLoadFailed.value = false
        return
      }
    }
    // Re-issue failed or no URL — show initials
    imageLoadFailed.value = true
  } else {
    // Already retried cookies — show initials
    imageLoadFailed.value = true
  }
}

// ── File handling ─────────────────────────────────────────────────────────────
function triggerFileInput() {
  if (props.disabled || props.isUploading) return
  fileInputRef.value?.click()
}

function onFileSelected(e) {
  errorMsg.value = ''
  const file = e.target.files?.[0]
  if (!file) return

  // Reset input so the same file can be re-selected
  if (fileInputRef.value) fileInputRef.value.value = ''

  // Validate type
  if (!ALLOWED_TYPES.includes(file.type)) {
    errorMsg.value = 'Use JPEG, PNG, or WebP'
    return
  }

  // Validate size
  if (file.size > MAX_SIZE) {
    errorMsg.value = 'Max 10 MB'
    return
  }

  // Revoke previous object URL to prevent memory leak
  if (previewUrl.value && previewUrl.value.startsWith('blob:')) {
    URL.revokeObjectURL(previewUrl.value)
  }

  selectedFile.value = file
  previewUrl.value   = URL.createObjectURL(file)
  imageLoadFailed.value = false
  emit('update:file', file)
}

function removePhoto() {
  const hadServerPhoto = !!(props.initialUrl || props.fallbackUrl) && !selectedFile.value
  if (previewUrl.value && previewUrl.value.startsWith('blob:')) {
    URL.revokeObjectURL(previewUrl.value)
  }
  selectedFile.value = null
  previewUrl.value   = null
  errorMsg.value     = ''
  emit('update:file', null)
  // If removing a server-side photo (not just a locally-selected file), emit remove
  if (hadServerPhoto) {
    emit('remove')
  }
}

// Clean up object URLs on unmount
onUnmounted(() => {
  if (previewUrl.value && previewUrl.value.startsWith('blob:')) {
    URL.revokeObjectURL(previewUrl.value)
  }
})

// Clear error after a few seconds
watch(errorMsg, (v) => {
  if (v) setTimeout(() => { errorMsg.value = '' }, 5000)
})

// Update preview reactively when backend URLs change (e.g. after upload + refetch)
watch(() => [props.initialUrl, props.fallbackUrl], ([url, fallback]) => {
  if (!selectedFile.value) {
    previewUrl.value      = url ?? fallback ?? null
    imageLoadFailed.value = false
    triedFallback.value   = false
    triedCookieRetry.value = false
  }
})
</script>

<style scoped>
.patient-photo-upload {
  min-width: 120px;
}

.photo-upload-overlay {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.45);
  display: flex;
  align-items: center;
  justify-content: center;
  opacity: 0;
  transition: opacity 0.15s ease;
  color: #fff;
  font-size: 1.25rem;
  cursor: pointer;
}

.patient-photo-upload [role="button"]:hover .photo-upload-overlay,
.patient-photo-upload [role="button"]:focus-visible .photo-upload-overlay {
  opacity: 1;
}

.photo-upload-progress {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.6);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
}
</style>
