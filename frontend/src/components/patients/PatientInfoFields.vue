<template>
  <!-- Personal information -->
  <div class="card mb-4">
    <div class="card-header"><h3 class="card-title">Personal Information</h3></div>
    <div class="card-body">
      <div class="d-flex flex-column flex-lg-row gap-4">
        <!-- Form fields (left) -->
        <div class="flex-fill">
          <div class="row g-3">
        <!-- Row 1: Names (required first + last, optional middle) -->
        <div class="col-md-4">
          <label class="form-label required" for="pt-first-name">First name</label>
          <input type="text" class="form-control" id="pt-first-name"
                 v-model="form.firstName" placeholder="First name"
                 :class="{ 'is-invalid': v.firstName }" />
          <div v-if="v.firstName" class="invalid-feedback">{{ v.firstName }}</div>
        </div>
        <div class="col-md-4">
          <label class="form-label" for="pt-middle-name">Middle name</label>
          <input type="text" class="form-control" id="pt-middle-name"
                 v-model="form.middleName" placeholder="Middle name" />
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="pt-last-name">Last name</label>
          <input type="text" class="form-control" id="pt-last-name"
                 v-model="form.lastName" placeholder="Last name"
                 :class="{ 'is-invalid': v.lastName }" />
          <div v-if="v.lastName" class="invalid-feedback">{{ v.lastName }}</div>
        </div>

        <!-- Row 2: Required demographics + civil status -->
        <div class="col-md-4">
          <label class="form-label required" for="pt-dob">Date of birth</label>
          <AppDatePicker v-model="form.dateOfBirth" id="pt-dob" placeholder="Select date of birth" />
          <div v-if="v.dateOfBirth" class="text-danger small mt-1">{{ v.dateOfBirth }}</div>
        </div>
        <div class="col-md-4">
          <label class="form-label required" for="pt-gender">Sex</label>
          <select class="form-select" id="pt-gender" v-model="form.gender"
                  :class="{ 'is-invalid': v.gender }">
            <option value="">Select…</option>
            <option value="MALE">Male</option>
            <option value="FEMALE">Female</option>
            <option value="OTHER">Other</option>
          </select>
          <div v-if="v.gender" class="invalid-feedback">{{ v.gender }}</div>
        </div>
        <div class="col-md-4">
          <label class="form-label" for="pt-civil-status">Civil status</label>
          <select class="form-select" id="pt-civil-status" v-model="form.civilStatus">
            <option value="">Select…</option>
            <option value="SINGLE">Single</option>
            <option value="MARRIED">Married</option>
            <option value="WIDOWED">Widowed</option>
            <option value="SEPARATED">Separated</option>
            <option value="DIVORCED">Divorced</option>
            <option value="ANNULLED">Annulled</option>
          </select>
        </div>

        <!-- Row 3: Optional identity fields -->
        <div class="col-md-4">
          <label class="form-label" for="pt-nickname">Nickname</label>
          <input type="text" class="form-control" id="pt-nickname"
                 v-model="form.nickname" placeholder="Nickname" />
        </div>
        <div class="col-md-4">
          <label class="form-label" for="pt-suffix">Suffix</label>
          <input type="text" class="form-control" id="pt-suffix"
                 v-model="form.suffix" placeholder="e.g. Jr., Sr., III" />
        </div>
        <div class="col-md-4">
          <label class="form-label" for="pt-nationality">Nationality</label>
          <input type="text" class="form-control" id="pt-nationality"
                 v-model="form.nationality" placeholder="e.g. Filipino" />
        </div>

        <!-- Row 4: Lowest priority -->
        <div class="col-md-4">
          <label class="form-label" for="pt-religion">Religion</label>
          <input type="text" class="form-control" id="pt-religion"
                 v-model="form.religion" placeholder="e.g. Catholic" />
        </div>
          </div>
        </div>

        <!-- Patient photo (right on desktop, top on mobile) -->
        <div class="d-flex flex-column align-items-center order-first order-lg-last flex-shrink-0">
          <PatientPhotoUpload
            :first-name="form.firstName"
            :last-name="form.lastName"
            :initial-url="photoThumbnailUrl || photoUrl"
            :fallback-url="photoUrl"
            :is-uploading="isPhotoUploading"
            :upload-progress="photoUploadProgress"
            @update:file="$emit('update:photoFile', $event)"
            @remove="$emit('removePhoto')"
          />
        </div>
      </div>
    </div>
  </div>

  <!-- ── Row: Contact + Emergency Contact (recommended) ──────────── -->
  <div class="row g-4 mb-4">
    <!-- Contact -->
    <div class="col-lg-6 d-flex">
      <div class="card w-100">
        <div class="card-header">
          <h3 class="card-title">Contact</h3>
          <div class="card-options"><span class="text-warning small">Recommended</span></div>
        </div>
        <div class="card-body">
          <div class="row g-3">
            <div class="col-12">
              <label class="form-label" for="pt-address">Address</label>
              <input type="text" class="form-control" id="pt-address"
                     v-model="form.address" placeholder="Street, City, Province" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-phone">Mobile number</label>
              <input type="tel" class="form-control" id="pt-phone"
                     :value="phoneInput.rawValue.value" @input="phoneInput.onInput"
                     :placeholder="phonePlaceholder" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-email">Email address</label>
              <input type="email" class="form-control" id="pt-email"
                     v-model="form.email" :placeholder="emailPlaceholder" />
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Emergency contact -->
    <div class="col-lg-6 d-flex">
      <div class="card w-100">
        <div class="card-header">
          <h3 class="card-title">Emergency Contact</h3>
          <div class="card-options"><span class="text-warning small">Recommended</span></div>
        </div>
        <div class="card-body">
          <div class="row g-3">
            <div class="col-12">
              <label class="form-label" for="pt-ec-name">Name</label>
              <input type="text" class="form-control" id="pt-ec-name"
                     v-model="form.emergencyContactName" placeholder="Full name" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-ec-relationship">Relationship</label>
              <input type="text" class="form-control" id="pt-ec-relationship"
                     v-model="form.emergencyContactRelationship"
                     placeholder="e.g. Spouse, Parent, Sibling" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-ec-phone">Phone number</label>
              <input type="tel" class="form-control" id="pt-ec-phone"
                     :value="ecPhoneInput.rawValue.value" @input="ecPhoneInput.onInput"
                     :placeholder="phonePlaceholder" />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- ── Row: Others + Referred By (optional) ─────────────────────── -->
  <div class="row g-4 mb-4">
    <!-- Others -->
    <div class="col-lg-6 d-flex">
      <div class="card w-100">
        <div class="card-header">
          <h3 class="card-title">Others</h3>
          <div class="card-options"><span class="text-secondary small">Optional</span></div>
        </div>
        <div class="card-body">
          <div class="row g-3">
            <div class="col-md-6">
              <label class="form-label" for="pt-school">School</label>
              <input type="text" class="form-control" id="pt-school"
                     v-model="form.school" placeholder="School or university" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-company">Company</label>
              <input type="text" class="form-control" id="pt-company"
                     v-model="form.company" placeholder="Employer or company" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-occupation">Occupation</label>
              <input type="text" class="form-control" id="pt-occupation"
                     v-model="form.occupation" placeholder="Job title or occupation" />
            </div>
            <div class="col-md-6">
              <label class="form-label" for="pt-office-phone">Office number</label>
              <input type="tel" class="form-control" id="pt-office-phone"
                     :value="officePhoneInput.rawValue.value" @input="officePhoneInput.onInput"
                     :placeholder="phonePlaceholder" />
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Referred by -->
    <div class="col-lg-6 d-flex">
      <div class="card w-100">
        <div class="card-header">
          <h3 class="card-title">Referred By</h3>
          <div class="card-options"><span class="text-secondary small">Optional</span></div>
        </div>
        <div class="card-body">
          <div class="row g-3">
            <div class="col-12">
              <label class="form-label" for="pt-ref-name">Name</label>
              <input type="text" class="form-control" id="pt-ref-name"
                     v-model="form.referredByName" placeholder="Referrer's name" />
            </div>
            <div class="col-12">
              <label class="form-label" for="pt-ref-phone">Phone number</label>
              <input type="tel" class="form-control" id="pt-ref-phone"
                     :value="refPhoneInput.rawValue.value" @input="refPhoneInput.onInput"
                     :placeholder="phonePlaceholder" />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import AppDatePicker from '@/components/ui/AppDatePicker.vue'
import PatientPhotoUpload from '@/components/patients/PatientPhotoUpload.vue'

defineProps({
  form:              { type: Object, required: true },
  v:                 { type: Object, required: true },
  phoneInput:        { type: Object, required: true },
  officePhoneInput:  { type: Object, required: true },
  ecPhoneInput:      { type: Object, required: true },
  refPhoneInput:     { type: Object, required: true },
  phonePlaceholder:  { type: String, default: '+63 900 000 0000' },
  emailPlaceholder:  { type: String, default: 'you@example.com' },
  photoUrl:          { type: String, default: null },
  photoThumbnailUrl: { type: String, default: null },
  isPhotoUploading:    { type: Boolean, default: false },
  photoUploadProgress: { type: Number, default: 0 },
})

defineEmits(['update:photoFile', 'removePhoto'])
</script>
