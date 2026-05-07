<template>
  <div class="avatar-upload-wrapper d-inline-block position-relative"
       @click="triggerFileInput"
       role="button"
       tabindex="0"
       aria-label="Upload avatar"
       @keydown.enter.prevent="triggerFileInput">

    <!-- Current avatar or initials -->
    <span v-if="displayUrl"
          :class="`avatar avatar-${size} avatar-rounded`"
          :style="{ backgroundImage: `url(${displayUrl})` }">
    </span>
    <span v-else
          :class="`avatar avatar-${size} avatar-rounded`"
          style="background-color: var(--tblr-primary); color: #fff; font-weight: 600;">
      {{ initials }}
    </span>

    <!-- Hidden img to detect load failures (thumbnail not yet generated, etc.) -->
    <img v-if="displayUrl" :src="displayUrl" class="d-none"
         @error="onImageError" @load="imageFailed = false" />

    <!-- Hover overlay -->
    <div v-if="!uploader.isUploading.value" class="avatar-upload-overlay">
      <i class="ti ti-camera"></i>
    </div>

    <!-- Progress overlay -->
    <div v-if="uploader.isUploading.value" class="avatar-upload-progress">
      <div class="spinner-border spinner-border-sm text-white" role="status"></div>
      <small class="text-white mt-1">{{ uploader.progress.value }}%</small>
    </div>

    <!-- Hidden file input -->
    <input type="file" ref="fileInputRef"
           accept="image/jpeg,image/png,image/webp"
           class="d-none"
           @change="onFileSelected" />
  </div>

  <!-- Error (shown below avatar) -->
  <div v-if="errorMsg" class="text-danger small mt-1 text-center" style="max-width:120px;">
    {{ errorMsg }}
  </div>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { useFileUpload } from '@/composables/useFileUpload'

const props = defineProps({
  /** Preferred URL (thumbnail). */
  currentUrl:  { type: String, default: null },
  /** Fallback URL (original). Used when thumbnail fails to load. */
  fallbackUrl: { type: String, default: null },
  initials:    { type: String, default: 'U' },
  userId:      { type: String, default: null },
  size:        { type: String, default: 'xl' },
})

const emit = defineEmits(['uploaded'])

const uploader     = useFileUpload()
const fileInputRef = ref(null)
const errorMsg     = ref('')
const localPreview = ref(null)
const imageFailed  = ref(false)

/**
 * Resolved display URL with fallback chain:
 *   local preview → currentUrl (thumbnail) → fallbackUrl (original) → null (initials)
 */
const displayUrl = computed(() => {
  if (localPreview.value) return localPreview.value
  if (imageFailed.value) return props.fallbackUrl || null
  return props.currentUrl || props.fallbackUrl || null
})

function onImageError() {
  if (!imageFailed.value && props.fallbackUrl && displayUrl.value !== props.fallbackUrl) {
    // Currently showing thumbnail — fall back to original
    imageFailed.value = true
  } else {
    // Original also failed — show initials (displayUrl becomes null)
    imageFailed.value = true
    localPreview.value = null
  }
}

const ALLOWED_TYPES = ['image/jpeg', 'image/png', 'image/webp']
const MAX_SIZE = 10 * 1024 * 1024 // 10 MB

function triggerFileInput() {
  if (uploader.isUploading.value) return
  fileInputRef.value?.click()
}

async function onFileSelected(e) {
  errorMsg.value = ''
  const file = e.target.files?.[0]
  if (!file) return

  // Reset input so the same file can be re-selected
  if (fileInputRef.value) fileInputRef.value.value = ''

  // Client-side validation
  if (!ALLOWED_TYPES.includes(file.type)) {
    errorMsg.value = 'Use JPEG, PNG, or WebP'
    return
  }
  if (file.size > MAX_SIZE) {
    errorMsg.value = 'Max 10 MB'
    return
  }

  // Show local preview immediately so the avatar is never blank during upload
  if (localPreview.value) URL.revokeObjectURL(localPreview.value)
  localPreview.value = URL.createObjectURL(file)
  imageFailed.value  = false

  // Upload
  await uploader.upload(file, 'avatar', props.userId || undefined)

  if (uploader.error.value) {
    errorMsg.value = uploader.error.value
    // Clear local preview on failure
    if (localPreview.value) {
      URL.revokeObjectURL(localPreview.value)
      localPreview.value = null
    }
    return
  }

  if (uploader.uploadedKey.value) {
    emit('uploaded', uploader.uploadedKey.value)
    uploader.reset()
  }
}

// Reset image error state when URLs change
watch(() => [props.currentUrl, props.fallbackUrl], () => {
  imageFailed.value = false
  // Clear local preview when server URLs update (upload completed and refetched)
  if (localPreview.value && (props.currentUrl || props.fallbackUrl)) {
    URL.revokeObjectURL(localPreview.value)
    localPreview.value = null
  }
})

// Clear error after a few seconds
watch(errorMsg, (v) => {
  if (v) setTimeout(() => { errorMsg.value = '' }, 5000)
})
</script>

<style scoped>
.avatar-upload-wrapper {
  cursor: pointer;
}

.avatar-upload-overlay {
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
}

.avatar-upload-wrapper:hover .avatar-upload-overlay,
.avatar-upload-wrapper:focus-visible .avatar-upload-overlay {
  opacity: 1;
}

.avatar-upload-progress {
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
