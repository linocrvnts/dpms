import { ref } from 'vue'
import { gql } from '@/lib/gqlClient'

/**
 * Reusable composable for uploading files via S3 presigned URLs.
 *
 * Usage:
 *   const { isUploading, progress, error, uploadedKey, upload, abort, reset } = useFileUpload()
 *
 *   await upload(file, 'attachment', patientId)
 *   // or
 *   await upload(file, 'avatar')
 */

const INITIATE_UPLOAD = `
  mutation InitiateUpload($input: InitiateUploadInput!) {
    initiateUpload(input: $input) {
      key
      url
      partUrls
      uploadId
      partCount
    }
  }
`

export function useFileUpload() {
  const isUploading  = ref(false)
  const progress     = ref(0)
  const error        = ref(null)
  const uploadedKey  = ref(null)

  /** @type {XMLHttpRequest|null} */
  let activeXhr = null
  let aborted   = false

  /**
   * Upload a file to S3 via presigned URL.
   *
   * @param {File}    file      - The file to upload
   * @param {string}  purpose   - Upload purpose: "attachment" or "avatar"
   * @param {string?} targetId  - Target entity ID (patient_id for attachments, user_id for avatars). Optional.
   */
  async function upload(file, purpose, targetId = null) {
    // Reset state
    isUploading.value = true
    progress.value    = 0
    error.value       = null
    uploadedKey.value = null
    aborted           = false

    try {
      // 1. Call initiateUpload mutation
      const data = await gql(INITIATE_UPLOAD, {
        input: {
          purpose,
          fileName:    file.name,
          fileSize:    file.size,
          contentType: file.type || 'application/octet-stream',
          targetId:    targetId || undefined,
        },
      })

      const session = data.initiateUpload

      // 2. Single-part upload (presigned PUT)
      if (session.url) {
        await uploadSinglePart(file, session.url, session.key)
        return
      }

      // 3. Multipart — stubbed for Task 9
      if (session.partUrls && session.partUrls.length > 0) {
        error.value = 'Large file upload not yet supported'
        return
      }

      error.value = 'Unexpected upload session response'
    } catch (e) {
      if (!aborted) {
        error.value = e.message || 'Upload failed'
      }
    } finally {
      isUploading.value = false
      activeXhr         = null
    }
  }

  /**
   * PUT the file to a presigned S3 URL using XMLHttpRequest (for progress tracking).
   * @param {File}   file - The file to upload
   * @param {string} url  - Presigned PUT URL
   * @param {string} key  - S3 object key (set on success)
   */
  function uploadSinglePart(file, url, key) {
    return new Promise((resolve, reject) => {
      const xhr = new XMLHttpRequest()
      activeXhr = xhr

      xhr.upload.onprogress = (e) => {
        if (e.lengthComputable) {
          progress.value = Math.round((e.loaded / e.total) * 100)
        }
      }

      xhr.onload = () => {
        if (xhr.status >= 200 && xhr.status < 300) {
          progress.value    = 100
          uploadedKey.value = key
          resolve()
        } else {
          reject(new Error(`Upload failed with status ${xhr.status}`))
        }
      }

      xhr.onerror = () => {
        reject(new Error('Network error during upload'))
      }

      xhr.onabort = () => {
        // Don't reject — abort() handles state
        resolve()
      }

      xhr.open('PUT', url)
      xhr.setRequestHeader('Content-Type', file.type || 'application/octet-stream')
      xhr.send(file)
    })
  }

  /** Cancel an in-flight upload. */
  function abort() {
    aborted = true
    if (activeXhr) {
      activeXhr.abort()
      activeXhr = null
    }
    isUploading.value = false
    error.value       = null
  }

  /** Clear all state for the next upload. */
  function reset() {
    isUploading.value = false
    progress.value    = 0
    error.value       = null
    uploadedKey.value = null
    activeXhr         = null
    aborted           = false
  }

  return { isUploading, progress, error, uploadedKey, upload, abort, reset }
}
