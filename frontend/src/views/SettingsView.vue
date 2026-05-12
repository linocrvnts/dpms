<template>
  <PageHeader title="Settings" pretitle="Account" />

  <div class="page-body">
    <div class="container-xl">
      <div class="row">

          <!-- Settings nav (desktop/tablet) -->
          <div class="col-md-3 d-none d-md-block">
            <div class="card">
              <div class="card-body">
                <div class="list-group list-group-transparent">
                  <a
                    v-for="tab in tabs"
                    :key="tab.id"
                    href="#"
                    class="list-group-item list-group-item-action d-flex align-items-center gap-2"
                    :class="{ active: activeTab === tab.id }"
                    @click.prevent="activeTab = tab.id"
                  >
                    <i :class="`icon ti ti-${tab.icon}`"></i>
                    <span class="flex-fill">{{ tab.label }}</span>
                  </a>
                </div>
              </div>
            </div>
          </div>

          <!-- Section selector (mobile only) -->
          <div class="col-12 d-md-none mb-3">
            <label class="form-label" for="settings-section-select">Section</label>
            <select
              id="settings-section-select"
              class="form-select"
              :value="activeTab"
              @change="activeTab = $event.target.value"
            >
              <option v-for="tab in tabs" :key="tab.id" :value="tab.id">
                {{ tab.label }}
              </option>
            </select>
          </div>

          <!-- Settings content -->
          <div class="col-md-9">
          <div class="card d-flex flex-column">

          <!-- ── Clinic Info ─────────────────────────────────────────────── -->
          <template v-if="activeTab === 'clinic'">
            <div class="card-header"><h3 class="card-title">Clinic Information</h3></div>
            <div class="card-body">

              <div v-if="clinicSaved" class="alert alert-success alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>
                  <h4 class="alert-heading">Clinic info updated</h4>
                  <div class="alert-description">Your clinic information has been saved successfully.</div>
                </div>
                <a class="btn-close" @click="clinicSaved = false" aria-label="close"></a>
              </div>
              <div v-if="clinicError" class="alert alert-danger alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
                <div>{{ clinicError }}</div>
                <a class="btn-close" @click="clinicError = ''" aria-label="close"></a>
              </div>

              <form id="clinic-form" @submit.prevent="saveClinic">
                <div class="row g-3">
                  <div class="col-md-6">
                    <label class="form-label required" for="clinic-name">Clinic name</label>
                    <input type="text" class="form-control" id="clinic-name" v-model="clinic.name" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="clinic-phone">Phone number</label>
                    <input type="tel" class="form-control" id="clinic-phone"
                           :value="clinicPhone.rawValue.value"
                           @input="clinicPhone.onInput"
                           :placeholder="phonePlaceholder" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="clinic-email">Email</label>
                    <input type="email" class="form-control" id="clinic-email"
                           v-model="clinic.email" :placeholder="emailPlaceholder" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="clinic-website">Website</label>
                    <input type="url" class="form-control" id="clinic-website"
                           v-model="clinic.website" :placeholder="websitePlaceholder" />
                  </div>
                  <div class="col-12">
                    <label class="form-label" for="clinic-bio">About</label>
                    <textarea class="form-control" id="clinic-bio" rows="3" v-model="clinic.bio"></textarea>
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="clinic-interval">Appointment slot interval</label>
                    <select class="form-select" id="clinic-interval"
                            v-model.number="clinic.appointmentIntervalMinutes">
                      <option :value="15">15 minutes</option>
                      <option :value="30">30 minutes</option>
                      <option :value="60">60 minutes</option>
                    </select>
                    <small class="form-hint">Controls the spacing between available appointment slots.</small>
                  </div>
                </div>
              </form>
            </div>
            <div class="card-footer">
              <div class="btn-list justify-content-end">
                <button type="submit" form="clinic-form" class="btn btn-primary"
                        :disabled="clinicLoading || !clinicIsDirty">
                  <span v-if="clinicLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-device-floppy me-1"></i>
                  Save Changes
                </button>
              </div>
            </div>
          </template>

          <!-- ── Branches ───────────────────────────────────────────────── -->
          <template v-else-if="activeTab === 'branches'">
            <div class="card-header">
              <h3 class="card-title">Branches</h3>
              <div class="card-options">
                <button class="btn btn-primary btn-sm" @click="openCreateBranch">
                  <i class="icon ti ti-plus me-1"></i> Add Branch
                </button>
              </div>
            </div>

            <div class="card-body" v-if="branchSaved">
              <div class="alert alert-success alert-dismissible mb-0" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>
                  <h4 class="alert-heading">Branch saved</h4>
                  <div class="alert-description">Branch information has been updated successfully.</div>
                </div>
                <a class="btn-close" @click="branchSaved = false" aria-label="close"></a>
              </div>
            </div>

            <div v-if="branchStore.loading" class="card-body text-center text-secondary py-4">
              <div class="spinner-border spinner-border-sm me-2" role="status"></div>
              Loading branches…
            </div>

            <div v-else-if="branchStore.branches.length === 0"
                 class="card-body text-center text-secondary py-5">
              <i class="icon ti ti-building" style="font-size:3rem;opacity:.3;"></i>
              <div class="mt-2">No branches yet. Add your first branch to get started.</div>
            </div>

            <div v-else class="table-responsive">
              <table class="table table-vcenter table-hover table-nowrap card-table">
                <thead>
                  <tr>
                    <th>Name</th>
                    <th>Phone number</th>
                    <th>Email</th>
                    <th>Status</th>
                    <th class="w-1"></th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="branch in branchStore.branches" :key="branch.id">
                    <td>
                      <div class="fw-medium">{{ branch.name }}</div>
                      <div v-if="branch.address" class="text-secondary small">{{ branch.address }}</div>
                    </td>
                    <td>{{ formatPhone(branch.phone) }}</td>
                    <td>{{ branch.email ?? '—' }}</td>
                    <td>
                      <span :class="branch.isActive ? 'badge bg-success-lt' : 'badge bg-secondary-lt'">
                        {{ branch.isActive ? 'Active' : 'Inactive' }}
                      </span>
                    </td>
                    <td>
                      <button class="btn btn-sm btn-action" @click="openEditBranch(branch)"
                              aria-label="Edit branch">
                        <i class="icon ti ti-edit"></i>
                      </button>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>

          </template>

          <!-- ── Commission Rules ──────────────────────────────────────── -->
          <template v-else-if="activeTab === 'commissions'">
            <CommissionRulesTab />
          </template>

          <!-- ── Compliance (DPA) ──────────────────────────────────────── -->
          <template v-else-if="activeTab === 'compliance'">
            <div class="card-header"><h3 class="card-title">Data Privacy Compliance</h3></div>
            <div class="card-body">

              <div v-if="complianceSaved" class="alert alert-success alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>Compliance settings saved successfully.</div>
                <a class="btn-close" @click="complianceSaved = false" aria-label="close"></a>
              </div>
              <div v-if="complianceError" class="alert alert-danger alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
                <div>{{ complianceError }}</div>
                <a class="btn-close" @click="complianceError = ''" aria-label="close"></a>
              </div>

              <form id="compliance-form" @submit.prevent="saveCompliance">
                <h4 class="mb-3">NPC Registration</h4>
                <div class="row g-3 mb-4">
                  <div class="col-md-6">
                    <label class="form-label" for="npc-reg-number">NPC registration number</label>
                    <input type="text" class="form-control" id="npc-reg-number"
                           v-model="compliance.npcRegistrationNumber"
                           placeholder="PIC-XXX-XXXX-XXXXX" />
                    <small class="form-hint">Required under NPC Circular 17-01 for PICs processing sensitive personal information of ≥1,000 individuals.</small>
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="npc-reg-date">Registration date</label>
                    <input type="date" class="form-control" id="npc-reg-date"
                           v-model="compliance.npcRegistrationDate" />
                  </div>
                </div>

                <h4 class="mb-3">Data Protection Officer</h4>
                <div class="row g-3 mb-4">
                  <div class="col-md-6">
                    <label class="form-label" for="dpo-name">DPO name</label>
                    <input type="text" class="form-control" id="dpo-name"
                           v-model="compliance.dpoName" placeholder="Full name" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="dpo-email">DPO email</label>
                    <input type="email" class="form-control" id="dpo-email"
                           v-model="compliance.dpoEmail" placeholder="dpo@clinic.ph" />
                  </div>
                </div>

                <h4 class="mb-3">Minor Consent</h4>
                <div class="row g-3">
                  <div class="col-md-6">
                    <label class="form-label" for="minor-age">Minor consent age threshold</label>
                    <input type="number" class="form-control" id="minor-age"
                           v-model.number="compliance.minorConsentAge" min="1" max="21" />
                    <small class="form-hint">Patients below this age require guardian consent for data processing (RA 10173 §12(b)). Default: 18.</small>
                  </div>
                </div>
              </form>
            </div>
            <div class="card-footer">
              <div class="btn-list justify-content-end">
                <button type="submit" form="compliance-form" class="btn btn-primary"
                        :disabled="complianceLoading || !complianceIsDirty">
                  <span v-if="complianceLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-device-floppy me-1"></i>
                  Save Changes
                </button>
              </div>
            </div>
          </template>

          <!-- ── Account ────────────────────────────────────────────────── -->
          <template v-else-if="activeTab === 'account'">
            <div class="card-header"><h3 class="card-title">Account</h3></div>
            <div class="card-body">

              <div v-if="accountSaved" class="alert alert-success alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>
                  <h4 class="alert-heading">Profile updated</h4>
                  <div class="alert-description">Your profile has been saved successfully.</div>
                </div>
                <a class="btn-close" @click="accountSaved = false" aria-label="close"></a>
              </div>
              <div v-if="accountError" class="alert alert-danger alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
                <div>{{ accountError }}</div>
                <a class="btn-close" @click="accountError = ''" aria-label="close"></a>
              </div>

              <div class="row g-3">
                <!-- Avatar -->
                <div class="col-12">
                  <h3 class="card-title">Profile picture</h3>
                  <div class="row align-items-center">
                    <div class="col-auto">
                      <AvatarUpload
                        :current-url="auth.user?.avatarThumbnailUrl"
                        :fallback-url="auth.user?.avatarUrl"
                        :initials="auth.user?.initials ?? 'U'"
                        size="xl"
                        @uploaded="onAvatarUploaded"
                        @error="msg => accountError = msg"
                      />
                    </div>
                    <div class="col-auto">
                      <small class="form-hint">Click avatar to change. JPG, PNG or WebP. Max 10 MB.</small>
                    </div>
                  </div>
                </div>
                <div class="col-12"><h3 class="card-title mt-2">Personal details</h3></div>
              </div>

              <form id="account-form" @submit.prevent="saveAccount">
                <div class="row g-3">
                  <div class="col-md-6">
                    <label class="form-label required" for="acc-first-name">First name</label>
                    <input type="text" class="form-control" id="acc-first-name"
                           v-model="account.firstName" placeholder="First name" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label required" for="acc-last-name">Last name</label>
                    <input type="text" class="form-control" id="acc-last-name"
                           v-model="account.lastName" placeholder="Last name" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label required" for="acc-email">Email address</label>
                    <input type="email" class="form-control" id="acc-email"
                           v-model="account.email" :placeholder="emailPlaceholder" />
                    <small class="form-hint">Changing your email will require re-verification.</small>
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="acc-phone">Mobile number</label>
                    <input type="tel" class="form-control" id="acc-phone"
                           :value="accountPhone.rawValue.value"
                           @input="accountPhone.onInput"
                           :placeholder="phonePlaceholder" />
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="acc-role">Role</label>
                    <input type="text" class="form-control" id="acc-role"
                           :value="auth.user?.role?.replace(/^\w/, c => c.toUpperCase())" disabled />
                    <small class="form-hint">Role is assigned by an administrator.</small>
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="acc-joined">Member since</label>
                    <input type="text" class="form-control" id="acc-joined"
                           :value="joinedAt" disabled />
                  </div>
                </div>
              </form>
            </div>
            <div class="card-footer">
              <div class="btn-list justify-content-end">
                <button type="submit" form="account-form" class="btn btn-primary"
                        :disabled="accountLoading || !accountIsDirty">
                  <span v-if="accountLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-device-floppy me-1"></i>
                  Save Changes
                </button>
              </div>
            </div>
          </template>

          <!-- ── Security ───────────────────────────────────────────────── -->
          <template v-else-if="activeTab === 'security'">
            <div class="card-header"><h3 class="card-title">Security</h3></div>
            <div class="card-body">

              <div v-if="securitySaved" class="alert alert-success alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>
                  <h4 class="alert-heading">Password updated</h4>
                  <div class="alert-description">Your password has been changed successfully.</div>
                </div>
                <a class="btn-close" @click="securitySaved = false" aria-label="close"></a>
              </div>
              <div v-if="securityError" class="alert alert-danger alert-dismissible mb-3" role="alert">
                <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
                <div>{{ securityError }}</div>
                <a class="btn-close" @click="securityError = ''" aria-label="close"></a>
              </div>

              <h3 class="card-title">Password</h3>
              <p class="card-subtitle mb-3">Set a strong password to keep your account secure.</p>
              <form id="security-form" @submit.prevent="saveSecurity">
                <div class="row g-3">
                  <div class="col-md-6">
                    <label class="form-label" for="sec-current">Current password</label>
                    <div class="input-group input-group-flat">
                      <input :type="showCurrent ? 'text' : 'password'" id="sec-current"
                             class="form-control" v-model="security.current"
                             placeholder="Enter current password" autocomplete="current-password" />
                      <span class="input-group-text">
                        <a href="#" class="link-secondary" tabindex="-1"
                           @click.prevent="showCurrent = !showCurrent"
                           :title="showCurrent ? 'Hide password' : 'Show password'"
                           :aria-label="showCurrent ? 'Hide password' : 'Show password'">
                          <i :class="`icon ti ti-eye${showCurrent ? '-off' : ''}`"></i>
                        </a>
                      </span>
                    </div>
                  </div>
                  <div class="col-md-6"></div>

                  <div class="col-md-6">
                    <label class="form-label" for="sec-new">New password</label>
                    <div class="input-group input-group-flat">
                      <input :type="showNew ? 'text' : 'password'" id="sec-new"
                             class="form-control" v-model="security.newPassword"
                             placeholder="At least 12 characters" autocomplete="new-password" />
                      <span class="input-group-text">
                        <a href="#" class="link-secondary" tabindex="-1"
                           @click.prevent="showNew = !showNew"
                           :title="showNew ? 'Hide password' : 'Show password'"
                           :aria-label="showNew ? 'Hide password' : 'Show password'">
                          <i :class="`icon ti ti-eye${showNew ? '-off' : ''}`"></i>
                        </a>
                      </span>
                    </div>
                    <div class="mt-2">
                      <div class="d-flex gap-1 mb-1">
                        <div v-for="i in 4" :key="i" class="progress progress-sm flex-fill">
                          <div class="progress-bar" :class="strengthBarColor(i)"
                               :style="{ width: strengthBarWidth(i) }" role="progressbar"></div>
                        </div>
                      </div>
                      <div class="d-flex justify-content-between">
                        <small class="text-secondary">Password strength</small>
                        <small :class="`text-${strengthColor}`">{{ strengthLabel }}</small>
                      </div>
                    </div>
                  </div>
                  <div class="col-md-6">
                    <label class="form-label" for="sec-confirm">Confirm new password</label>
                    <input type="password" id="sec-confirm" class="form-control"
                           :class="{ 'is-invalid': security.confirm && security.confirm !== security.newPassword }"
                           v-model="security.confirm" placeholder="Repeat new password"
                           autocomplete="new-password" />
                    <div v-if="security.confirm && security.confirm !== security.newPassword"
                         class="invalid-feedback">Passwords do not match.</div>
                  </div>
                </div>
              </form>

              <hr class="my-4" />
              <h3 class="card-title">Two-factor authentication</h3>
              <p class="card-subtitle mb-3">
                Add an extra layer of security to your account by requiring a verification
                code in addition to your password when signing in.
              </p>
              <label class="form-check form-switch">
                <input class="form-check-input" type="checkbox" v-model="security.twoFactor" />
                <span class="form-check-label">
                  {{ security.twoFactor ? 'Two-factor authentication is enabled' : 'Two-factor authentication is disabled' }}
                </span>
              </label>

            </div>
            <div class="card-footer">
              <div class="btn-list justify-content-end">
                <button type="submit" form="security-form" class="btn btn-primary"
                        :disabled="securityLoading || !securityIsDirty">
                  <span v-if="securityLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-device-floppy me-1"></i>
                  Save Changes
                </button>
              </div>
            </div>
          </template>

          <!-- ── Working Hours ───────────────────────────────────────────── -->
          <template v-else-if="activeTab === 'hours'">
            <div class="card-header"><h3 class="card-title">Working Hours</h3></div>

            <div class="card-body" v-if="hoursSaved">
              <div class="alert alert-success alert-dismissible mb-0" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>
                  <h4 class="alert-heading">Working hours updated</h4>
                  <div class="alert-description">Clinic schedule has been saved successfully.</div>
                </div>
                <a class="btn-close" @click="hoursSaved = false" aria-label="close"></a>
              </div>
            </div>

            <div class="card-body" v-if="hoursError">
              <div class="alert alert-danger alert-dismissible mb-0" role="alert">
                <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
                <div>{{ hoursError }}</div>
                <a class="btn-close" @click="hoursError = ''" aria-label="close"></a>
              </div>
            </div>

            <div v-if="hoursLoading" class="card-body text-center text-secondary py-4">
              <div class="spinner-border spinner-border-sm me-2" role="status"></div>
              Loading schedule…
            </div>

            <form v-else id="hours-form" @submit.prevent="saveHours">
              <div class="table-responsive">
                <table class="table table-vcenter table-nowrap card-table">
                  <thead>
                    <tr>
                      <th>Day</th>
                      <th class="w-1">Open</th>
                      <th>Opening time</th>
                      <th>Closing time</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="day in hoursForm" :key="day.dayOfWeek">
                      <td class="fw-medium">{{ DAY_NAMES[day.dayOfWeek] }}</td>
                      <td>
                        <label class="form-check form-switch mb-0">
                          <input class="form-check-input" type="checkbox"
                                 v-model="day.isOpen" :aria-label="`${DAY_NAMES[day.dayOfWeek]} open`" />
                        </label>
                      </td>
                      <td>
                        <input type="time" class="form-control form-control-sm"
                               v-model="day.openTime"
                               :disabled="!day.isOpen"
                               :required="day.isOpen" />
                      </td>
                      <td>
                        <input type="time" class="form-control form-control-sm"
                               v-model="day.closeTime"
                               :disabled="!day.isOpen"
                               :required="day.isOpen" />
                      </td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </form>
            <div class="card-footer">
              <div class="btn-list justify-content-end">
                <button type="submit" form="hours-form" class="btn btn-primary"
                        :disabled="hoursSaving || hoursLoading">
                  <span v-if="hoursSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
                  <i v-else class="icon ti ti-device-floppy me-1"></i>
                  Save Changes
                </button>
              </div>
            </div>
          </template>

          <!-- ── Staff Daily Rates ──────────────────────────────────── -->
          <template v-else-if="activeTab === 'daily-rates'">
            <div class="card-header">
              <h3 class="card-title">Staff Daily Rates</h3>
            </div>

            <div class="card-body" v-if="dailyRateSavedMsg">
              <div class="alert alert-success alert-dismissible mb-0" role="alert">
                <div class="alert-icon"><i class="icon ti ti-check"></i></div>
                <div>
                  <h4 class="alert-heading">Rate saved</h4>
                  <div class="alert-description">{{ dailyRateSavedMsg }}</div>
                </div>
                <a class="btn-close" @click="dailyRateSavedMsg = ''" aria-label="close"></a>
              </div>
            </div>

            <div class="card-body" v-if="dailyRateError">
              <div class="alert alert-danger alert-dismissible mb-0" role="alert">
                <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
                <div>{{ dailyRateError }}</div>
                <a class="btn-close" @click="dailyRateError = ''" aria-label="close"></a>
              </div>
            </div>

            <div v-if="attendanceStore.loading" class="card-body text-center text-secondary py-4">
              <div class="spinner-border spinner-border-sm me-2" role="status"></div>
              Loading rates…
            </div>

            <div v-else class="table-responsive">
              <table class="table table-vcenter card-table">
                <thead>
                  <tr>
                    <th>Staff member</th>
                    <th class="text-end">Current daily rate</th>
                    <th>Effective from</th>
                    <th>Notes</th>
                    <th class="w-1"></th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="s in dailyRateStaffList" :key="s.id">
                    <td>
                      <div class="fw-medium">{{ s.firstName }} {{ s.lastName }}</div>
                      <div class="text-secondary small">{{ s.role?.replace(/^\w/, c => c.toUpperCase()) }}</div>
                    </td>
                    <td class="text-end fw-semibold">
                      {{ s.activeRate ? fmtMoney(s.activeRate.dailyRateCents) : '—' }}
                    </td>
                    <td>{{ s.activeRate ? fmtDate(s.activeRate.effectiveFrom) : '—' }}</td>
                    <td class="text-secondary small">{{ s.activeRate?.notes ?? '—' }}</td>
                    <td>
                      <button class="btn btn-sm btn-ghost-secondary"
                              @click="openDailyRateModal(s)"
                              :aria-label="`Change rate for ${s.firstName} ${s.lastName}`">
                        <i class="icon ti ti-edit me-1"></i> Change Rate
                      </button>
                    </td>
                  </tr>
                  <tr v-if="dailyRateStaffList.length === 0">
                    <td colspan="5" class="text-center text-secondary py-4">No active staff members.</td>
                  </tr>
                </tbody>
              </table>
            </div>

            <!-- Upcoming rate changes (future-dated, not yet active) -->
            <template v-if="dailyRateUpcoming.length > 0">
              <div class="card-header border-top">
                <h3 class="card-title">Upcoming Rate Changes</h3>
              </div>
              <div class="card-body py-2">
                <div class="text-secondary small">
                  <i class="icon ti ti-clock me-1"></i>
                  These rates are scheduled and not yet active.
                </div>
              </div>
              <div class="table-responsive">
                <table class="table table-vcenter table-sm card-table">
                  <thead>
                    <tr>
                      <th>Staff member</th>
                      <th class="text-end">Daily rate</th>
                      <th>Effective from</th>
                      <th>Notes</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="r in dailyRateUpcoming" :key="r.id">
                      <td class="fw-medium">{{ r.staffName }}</td>
                      <td class="text-end">{{ fmtMoney(r.dailyRateCents) }}</td>
                      <td>{{ fmtDate(r.effectiveFrom) }}</td>
                      <td class="small">{{ r.notes ?? '—' }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </template>

            <!-- Rate history (closed rates) -->
            <template v-if="dailyRateHistory.length > 0">
              <div class="card-header border-top">
                <h3 class="card-title">Rate History</h3>
              </div>
              <div class="table-responsive">
                <table class="table table-vcenter table-sm card-table">
                  <thead>
                    <tr>
                      <th>Staff member</th>
                      <th class="text-end">Daily rate</th>
                      <th>Effective from</th>
                      <th>Effective to</th>
                      <th>Notes</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="r in dailyRateHistory" :key="r.id" class="text-secondary">
                      <td class="fw-medium">{{ r.staffName }}</td>
                      <td class="text-end">{{ fmtMoney(r.dailyRateCents) }}</td>
                      <td>{{ fmtDate(r.effectiveFrom) }}</td>
                      <td>{{ r.effectiveTo ? fmtDate(r.effectiveTo) : '—' }}</td>
                      <td class="small">{{ r.notes ?? '—' }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </template>

            <div class="card-footer">
              <div class="text-secondary small">
                <i class="icon ti ti-info-circle me-1"></i>
                Daily rates are per-user. You can change a rate at any time or schedule a future rate.
                Previous rates are preserved automatically for payroll accuracy.
              </div>
            </div>

          </template>

          <!-- Other tabs placeholder -->
          <div v-else class="card-body text-center text-secondary py-5">
            <i class="icon ti ti-settings" style="font-size:3rem;opacity:.3;"></i>
            <div class="mt-2">{{ tabs.find(t => t.id === activeTab)?.label }} settings coming soon.</div>
          </div>

          </div><!-- /card -->
          </div><!-- /col-md-9 -->
      </div><!-- /row -->
    </div><!-- /container-xl -->
  </div><!-- /page-body -->

  <!-- ── Modals (root level for proper stacking) ───────────────────────────── -->

  <!-- Branch modal -->
  <AppModal
    id="modal-branch"
    :title="branchIsEditing ? 'Edit Branch' : 'Add Branch'"
    v-model="showBranchModal"
  >
    <div v-if="branchError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ branchError }}</div>
      <a class="btn-close" @click="branchError = ''" aria-label="close"></a>
    </div>

    <form id="branch-form" @submit.prevent="saveBranch">
      <div class="row g-3">
        <div class="col-12">
          <label class="form-label required" for="branch-name">Branch name</label>
          <input type="text" class="form-control" id="branch-name"
                 v-model="branchForm.name" placeholder="e.g. Main Branch" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="branch-phone">Phone number</label>
          <input type="tel" class="form-control" id="branch-phone"
                 :value="branchPhone.rawValue.value"
                 @input="branchPhone.onInput"
                 :placeholder="phonePlaceholder" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="branch-email">Email</label>
          <input type="email" class="form-control" id="branch-email"
                 v-model="branchForm.email" :placeholder="emailPlaceholder" />
        </div>
        <div class="col-12">
          <label class="form-label" for="branch-address">Address</label>
          <input type="text" class="form-control" id="branch-address"
                 v-model="branchForm.address" placeholder="Street, City" />
        </div>
        <div v-if="branchIsEditing" class="col-12">
          <label class="form-check form-switch">
            <input class="form-check-input" type="checkbox" v-model="branchForm.isActive" />
            <span class="form-check-label">Active</span>
          </label>
        </div>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="branch-form" class="btn btn-primary" :disabled="branchLoading">
        <span v-if="branchLoading" class="spinner-border spinner-border-sm me-2" role="status"></span>
        {{ branchIsEditing ? 'Save Changes' : 'Add Branch' }}
      </button>
    </template>
  </AppModal>

  <!-- Daily rate modal -->
  <AppModal
    id="modal-daily-rate"
    :title="`Change Daily Rate — ${dailyRateForm.staffName}`"
    v-model="showDailyRateModal"
  >
    <div v-if="dailyRateModalError" class="alert alert-danger alert-dismissible mb-3" role="alert">
      <div class="alert-icon"><i class="icon ti ti-alert-circle"></i></div>
      <div>{{ dailyRateModalError }}</div>
      <a class="btn-close" @click="dailyRateModalError = ''" aria-label="close"></a>
    </div>

    <div class="mb-3 p-3 bg-light rounded">
      <div class="text-secondary small">Current rate</div>
      <div v-if="dailyRateForm.currentRate" class="fw-medium">
        {{ fmtMoney(dailyRateForm.currentRate) }}/day
        <span class="text-secondary small ms-1">since {{ fmtDate(dailyRateForm.currentFrom) }}</span>
      </div>
      <div v-else class="text-secondary">No current daily rate set</div>
    </div>

    <form id="daily-rate-form" @submit.prevent="saveDailyRate">
      <div class="row g-3">
        <!-- Intent selector -->
        <div class="col-12">
          <div class="form-selectgroup form-selectgroup-boxes d-flex flex-column gap-2">
            <label class="form-selectgroup-item flex-fill">
              <input type="radio" name="rate-mode" class="form-selectgroup-input"
                     value="today" v-model="dailyRateForm.mode" />
              <div class="form-selectgroup-label d-flex align-items-center p-3">
                <div class="me-3"><i class="ti ti-calendar-event" style="font-size:1.5rem;"></i></div>
                <div>
                  <div class="fw-medium">Change starting today</div>
                  <div class="text-secondary small">This new rate will apply starting today.</div>
                </div>
              </div>
            </label>
            <label class="form-selectgroup-item flex-fill">
              <input type="radio" name="rate-mode" class="form-selectgroup-input"
                     value="future" v-model="dailyRateForm.mode" />
              <div class="form-selectgroup-label d-flex align-items-center p-3">
                <div class="me-3"><i class="ti ti-calendar-plus" style="font-size:1.5rem;"></i></div>
                <div>
                  <div class="fw-medium">Set future rate</div>
                  <div class="text-secondary small">This rate will automatically apply on the selected future date.</div>
                </div>
              </div>
            </label>
          </div>
        </div>

        <!-- New daily rate -->
        <div :class="dailyRateForm.mode === 'future' ? 'col-md-6' : 'col-12'">
          <label class="form-label required" for="dr-amount">New daily rate (₱)</label>
          <input type="number" class="form-control" id="dr-amount"
                 v-model.number="dailyRateForm.amount" min="0.01" step="0.01"
                 placeholder="0.00" />
        </div>

        <!-- Future date (only shown for future mode) -->
        <div v-if="dailyRateForm.mode === 'future'" class="col-md-6">
          <label class="form-label required" for="dr-from">Effective from</label>
          <input type="date" class="form-control" id="dr-from"
                 v-model="dailyRateForm.futureDate"
                 :min="dailyRateTomorrowStr" />
        </div>

        <!-- Notes -->
        <div class="col-12">
          <label class="form-label" for="dr-notes">Notes</label>
          <input type="text" class="form-control" id="dr-notes"
                 v-model="dailyRateForm.notes"
                 placeholder="Example: Annual increase, tenure milestone, correction" />
        </div>
      </div>
    </form>

    <template #footer-actions>
      <button type="submit" form="daily-rate-form" class="btn btn-primary"
              :disabled="dailyRateSaving || !dailyRateForm.amount || dailyRateForm.amount <= 0 || (dailyRateForm.mode === 'future' && !dailyRateForm.futureDate)">
        <span v-if="dailyRateSaving" class="spinner-border spinner-border-sm me-2" role="status"></span>
        Save Rate
      </button>
    </template>
  </AppModal>
</template>

<script setup>
import { ref, reactive, computed, watch, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { useBranchesStore } from '@/stores/branches'
import { useAttendanceStore } from '@/stores/attendance'
import { gql } from '@/lib/gqlClient'
import { formatPhone } from '@/lib/formatPhone'
import { usePhoneInput } from '@/composables/usePhoneInput'
import {
  usePasswordStrength,
  validatePassword,
  isPasswordValid,
  PASSWORD_PLACEHOLDER,
} from '@/composables/usePasswordPolicy'
import AppModal from '@/components/ui/AppModal.vue'
import PageHeader from '@/components/ui/PageHeader.vue'
import AvatarUpload from '@/components/ui/AvatarUpload.vue'
import CommissionRulesTab from '@/components/settings/CommissionRulesTab.vue'

const route    = useRoute()
const router   = useRouter()
const auth     = useAuthStore()
const branchStore      = useBranchesStore()
const attendanceStore  = useAttendanceStore()

const activeTab = ref(route.query.tab ?? 'clinic')

watch(() => route.query.tab, (tab) => { if (tab) activeTab.value = tab })

// ── Per-tab alert state (declared early so the watcher below can reference them) ──
const clinicSaved     = ref(false)
const clinicError     = ref('')
const branchSaved     = ref(false)
const branchError     = ref('')
const accountSaved    = ref(false)
const accountError    = ref('')
const securitySaved   = ref(false)
const securityError   = ref('')
const hoursSaved      = ref(false)
const hoursError      = ref('')
const dailyRateSavedMsg  = ref('')
const dailyRateError  = ref('')

// Clear all alerts when switching tabs — stale success/error messages
// from a previous action are misleading when returning to a tab.
watch(activeTab, () => {
  clinicSaved.value   = false
  clinicError.value   = ''
  branchSaved.value   = false
  accountSaved.value  = false
  accountError.value  = ''
  securitySaved.value = false
  securityError.value = ''
  hoursSaved.value    = false
  hoursError.value    = ''
  dailyRateSavedMsg.value  = ''
  dailyRateError.value  = ''
  complianceSaved.value = false
  complianceError.value = ''
})

// ── Env-configured placeholders ───────────────────────────────
const emailPlaceholder   = import.meta.env.VITE_EMAIL_PLACEHOLDER   || 'you@example.com'
const phonePlaceholder   = import.meta.env.VITE_PHONE_PLACEHOLDER   || '0900 000 0000'
const websitePlaceholder = import.meta.env.VITE_WEBSITE_PLACEHOLDER || 'https://www.example.com'

const isAdmin = computed(() => ['admin', 'owner'].includes(auth.user?.role))

const tabs = computed(() => [
  { id: 'clinic',        label: 'Clinic Info',        icon: 'building'          },
  { id: 'branches',      label: 'Branches',           icon: 'map-pin'           },
  { id: 'notifications', label: 'Notifications',      icon: 'bell'              },
  { id: 'hours',         label: 'Working Hours',      icon: 'clock'             },
  ...(isAdmin.value ? [{ id: 'daily-rates', label: 'Staff Daily Rates', icon: 'cash' }] : []),
  ...(isAdmin.value ? [{ id: 'commissions', label: 'Commission Rules', icon: 'percentage' }] : []),
  ...(isAdmin.value ? [{ id: 'compliance', label: 'Compliance', icon: 'shield-check' }] : []),
  { id: 'account',       label: 'Account',            icon: 'user'              },
  { id: 'security',      label: 'Security',           icon: 'lock'              },
])

// ── Shared alert helper ───────────────────────────────────────
// All three tabs use the same pattern: show alert, user dismisses it.
// No auto-dismiss — the user controls when to close it.

// ── Clinic form ───────────────────────────────────────────────
const CLINIC_SETTINGS_QUERY = `
  query {
    clinicSettings {
      name email phone website about appointmentIntervalMinutes
      npcRegistrationNumber npcRegistrationDate dpoName dpoEmail minorConsentAge
    }
  }
`

const UPDATE_CLINIC_MUTATION = `
  mutation UpdateClinicSettings($input: UpdateClinicSettingsInput!) {
    updateClinicSettings(input: $input) {
      name email phone website about appointmentIntervalMinutes
      npcRegistrationNumber npcRegistrationDate dpoName dpoEmail minorConsentAge
    }
  }
`

const clinicPhone   = usePhoneInput('')
const clinicLoading = ref(false)

const clinic = reactive({
  name:    '',
  email:   '',
  website: '',
  bio:     '',
  appointmentIntervalMinutes: 30,
})

// Snapshot of the last-saved state for dirty tracking.
// Seeded from the API on mount so isDirty starts false.
const clinicSnapshot = reactive({ name: '', email: '', website: '', bio: '', phone: '', appointmentIntervalMinutes: 30 })

const clinicIsDirty = computed(() => {
  // Normalise both sides: trim strings, treat empty string and null the same
  const norm = v => (v ?? '').trim()
  return (
    norm(clinic.name)    !== norm(clinicSnapshot.name)    ||
    norm(clinic.email)   !== norm(clinicSnapshot.email)   ||
    norm(clinic.website) !== norm(clinicSnapshot.website) ||
    norm(clinic.bio)     !== norm(clinicSnapshot.bio)     ||
    (clinicPhone.payload.value || '') !== (clinicSnapshot.phone || '') ||
    clinic.appointmentIntervalMinutes !== clinicSnapshot.appointmentIntervalMinutes
  )
})

function applyClinicData(data) {
  clinic.name    = data.name    ?? ''
  clinic.email   = data.email   ?? ''
  clinic.website = data.website ?? ''
  clinic.bio     = data.about   ?? ''
  clinic.appointmentIntervalMinutes = data.appointmentIntervalMinutes ?? 30
  clinicPhone.setValue(data.phone ?? '')
  // Sync snapshot so isDirty is false after load/save
  Object.assign(clinicSnapshot, {
    name:    clinic.name,
    email:   clinic.email,
    website: clinic.website,
    bio:     clinic.bio,
    phone:   clinicPhone.payload.value,
    appointmentIntervalMinutes: clinic.appointmentIntervalMinutes,
  })
  // Also populate compliance data from the same response
  applyComplianceData(data)
}

onMounted(async () => {
  try {
    const data = await gql(CLINIC_SETTINGS_QUERY)
    applyClinicData(data.clinicSettings)
  } catch {
    // Non-fatal — form stays with empty defaults
  }
  // Load branches (all, including inactive)
  try {
    await branchStore.fetchBranches(false)
  } catch {
    // Non-fatal
  }
})

async function saveClinic() {
  clinicError.value = ''
  clinicSaved.value = false

  if (!clinic.name.trim()) {
    clinicError.value = 'Clinic name is required.'
    return
  }

  clinicLoading.value = true
  try {
    const data = await gql(UPDATE_CLINIC_MUTATION, {
      input: {
        name:    clinic.name.trim()    || null,
        email:   clinic.email.trim()   || null,
        phone:   clinicPhone.payload.value || null,
        website: clinic.website.trim() || null,
        about:   clinic.bio.trim()     || null,
        appointmentIntervalMinutes: clinic.appointmentIntervalMinutes,
      },
    })
    applyClinicData(data.updateClinicSettings)
    clinicSaved.value = true
  } catch (err) {
    clinicError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    clinicLoading.value = false
  }
}

// ── Compliance form ───────────────────────────────────────────
const complianceSaved   = ref(false)
const complianceError   = ref('')
const complianceLoading = ref(false)

const compliance = reactive({
  npcRegistrationNumber: '',
  npcRegistrationDate: '',
  dpoName: '',
  dpoEmail: '',
  minorConsentAge: 18,
})

const complianceSnapshot = reactive({
  npcRegistrationNumber: '',
  npcRegistrationDate: '',
  dpoName: '',
  dpoEmail: '',
  minorConsentAge: 18,
})

const complianceIsDirty = computed(() => {
  const norm = v => (v ?? '').toString().trim()
  return (
    norm(compliance.npcRegistrationNumber) !== norm(complianceSnapshot.npcRegistrationNumber) ||
    norm(compliance.npcRegistrationDate)   !== norm(complianceSnapshot.npcRegistrationDate) ||
    norm(compliance.dpoName)               !== norm(complianceSnapshot.dpoName) ||
    norm(compliance.dpoEmail)              !== norm(complianceSnapshot.dpoEmail) ||
    compliance.minorConsentAge             !== complianceSnapshot.minorConsentAge
  )
})

function applyComplianceData(data) {
  compliance.npcRegistrationNumber = data.npcRegistrationNumber ?? ''
  compliance.npcRegistrationDate   = data.npcRegistrationDate ?? ''
  compliance.dpoName               = data.dpoName ?? ''
  compliance.dpoEmail              = data.dpoEmail ?? ''
  compliance.minorConsentAge       = data.minorConsentAge ?? 18
  Object.assign(complianceSnapshot, {
    npcRegistrationNumber: compliance.npcRegistrationNumber,
    npcRegistrationDate:   compliance.npcRegistrationDate,
    dpoName:               compliance.dpoName,
    dpoEmail:              compliance.dpoEmail,
    minorConsentAge:       compliance.minorConsentAge,
  })
}

async function saveCompliance() {
  complianceError.value = ''
  complianceSaved.value = false
  complianceLoading.value = true
  try {
    const data = await gql(UPDATE_CLINIC_MUTATION, {
      input: {
        npcRegistrationNumber: compliance.npcRegistrationNumber.trim() || null,
        npcRegistrationDate:   compliance.npcRegistrationDate || null,
        dpoName:               compliance.dpoName.trim() || null,
        dpoEmail:              compliance.dpoEmail.trim() || null,
        minorConsentAge:       compliance.minorConsentAge,
      },
    })
    applyComplianceData(data.updateClinicSettings)
    complianceSaved.value = true
  } catch (err) {
    complianceError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    complianceLoading.value = false
  }
}

// ── Branches ──────────────────────────────────────────────────
const showBranchModal  = ref(false)
const branchIsEditing  = ref(false)   // false = create, true = edit
const editingBranchId  = ref(null)

const branchForm    = reactive({ name: '', address: '', email: '', isActive: true })
const branchPhone   = usePhoneInput('')
const branchLoading = ref(false)

function openCreateBranch() {
  Object.assign(branchForm, { name: '', address: '', email: '', isActive: true })
  branchPhone.setValue('')
  branchIsEditing.value  = false
  editingBranchId.value  = null
  branchError.value      = ''
  showBranchModal.value  = true
}

function openEditBranch(branch) {
  Object.assign(branchForm, {
    name:     branch.name     ?? '',
    address:  branch.address  ?? '',
    email:    branch.email    ?? '',
    isActive: branch.isActive,
  })
  branchPhone.setValue(branch.phone ?? '')
  branchIsEditing.value  = true
  editingBranchId.value  = branch.id
  branchError.value      = ''
  showBranchModal.value  = true
}

async function saveBranch() {
  branchError.value = ''
  if (!branchForm.name.trim()) {
    branchError.value = 'Branch name is required.'
    return
  }

  const input = {
    name:    branchForm.name.trim(),
    address: branchForm.address.trim() || null,
    phone:   branchPhone.payload.value || null,
    email:   branchForm.email.trim()   || null,
  }

  branchLoading.value = true
  try {
    if (!branchIsEditing.value) {
      await branchStore.createBranch(input)
    } else {
      await branchStore.updateBranch(editingBranchId.value, {
        ...input,
        isActive: branchForm.isActive,
      })
    }
    showBranchModal.value = false
    branchSaved.value     = true
  } catch (err) {
    branchError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    branchLoading.value = false
  }
}

// ── Account form ──────────────────────────────────────────────
const accountPhone   = usePhoneInput(auth.user?.phone ?? '')
const accountLoading = ref(false)

const account = reactive({
  firstName: auth.user?.firstName ?? '',
  lastName:  auth.user?.lastName  ?? '',
  email:     auth.user?.email     ?? '',
})

watch(() => auth.user, (u) => {
  if (!u) return
  account.firstName = u.firstName ?? ''
  account.lastName  = u.lastName  ?? ''
  account.email     = u.email     ?? ''
  // Normalise null to empty string so the phone input starts clean
  accountPhone.setValue(u.phone ?? '')
}, { immediate: false })

const joinedAt = computed(() => {
  const d = auth.user?.createdAt
  if (!d) return '—'
  return new Date(d).toLocaleDateString('en-PH', { year: 'numeric', month: 'long' })
})


async function onAvatarUploaded(key) {
  try {
    await auth.updateAvatar(key)
    accountSaved.value = true
  } catch (e) {
    accountError.value = e.message ?? 'Failed to update avatar'
  }
}

const accountIsDirty = computed(() => {
  const u = auth.user
  if (!u) return false
  const norm = v => (v ?? '').trim()
  return (
    norm(account.firstName) !== norm(u.firstName) ||
    norm(account.lastName)  !== norm(u.lastName)  ||
    norm(account.email)     !== norm(u.email)      ||
    (accountPhone.payload.value || '') !== (u.phone || '')
  )
})

async function saveAccount() {
  accountError.value = ''
  accountSaved.value = false

  if (!account.firstName.trim() || !account.lastName.trim()) {
    accountError.value = 'First name and last name are required.'
    return
  }
  if (!account.email.trim()) {
    accountError.value = 'Email address is required.'
    return
  }

  accountLoading.value = true
  try {
    await auth.updateProfile({
      firstName: account.firstName.trim(),
      lastName:  account.lastName.trim(),
      email:     account.email.trim(),
      phone:     accountPhone.payload.value || null,
    })
    accountSaved.value = true
  } catch (err) {
    accountError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    accountLoading.value = false
  }
}

// ── Security form ─────────────────────────────────────────────
const CHANGE_PASSWORD_MUTATION = `
  mutation ChangePassword($input: ChangePasswordInput!) {
    changePassword(input: $input)
  }
`

const security = reactive({
  current:     '',
  newPassword: '',
  confirm:     '',
  twoFactor:   false,
})

const showCurrent     = ref(false)
const showNew         = ref(false)
const securityLoading = ref(false)

const passwordRef = computed(() => security.newPassword)
const { strength: passwordStrength, strengthLabel, strengthColor, strengthBarColor, strengthBarWidth } =
  usePasswordStrength(passwordRef)

const initialTwoFactor = ref(false)

const securityIsDirty = computed(() => {
  const passwordTouched  = security.current || security.newPassword || security.confirm
  const twoFactorChanged = security.twoFactor !== initialTwoFactor.value
  if (!passwordTouched && !twoFactorChanged) return false
  if (!passwordTouched && twoFactorChanged)  return true
  return !!(
    security.current &&
    isPasswordValid(security.newPassword) &&
    security.confirm === security.newPassword
  )
})

async function saveSecurity() {
  securityError.value = ''
  securitySaved.value = false

  if (security.newPassword && security.newPassword !== security.confirm) {
    securityError.value = 'Passwords do not match.'
    return
  }
  if (security.newPassword) {
    const pwErr = validatePassword(security.newPassword)
    if (pwErr) {
      securityError.value = pwErr
      return
    }
  }

  if (security.current && security.newPassword) {
    securityLoading.value = true
    try {
      await gql(CHANGE_PASSWORD_MUTATION, {
        input: { currentPassword: security.current, newPassword: security.newPassword },
      })
      // Password changed — all existing sessions are invalidated.
      // Log out and redirect to sign-in so the user re-authenticates.
      await auth.logout()
      router.push({ name: 'sign-in', query: { reason: 'password-changed' } })
      return
    } catch (err) {
      securityError.value = err.code === 'UNAUTHORIZED'
        ? 'Current password is incorrect.'
        : (err.message ?? 'Failed to update password.')
      securityLoading.value = false
      return
    } finally {
      securityLoading.value = false
    }
  }

  initialTwoFactor.value = security.twoFactor
  securitySaved.value    = true
}

// ── Working Hours ─────────────────────────────────────────────
const CLINIC_HOURS_QUERY = `
  query { clinicHours { dayOfWeek isOpen openTime closeTime } }
`
const UPDATE_HOURS_MUTATION = `
  mutation UpdateClinicHours($hours: [ClinicHoursInput!]!) {
    updateClinicHours(hours: $hours) { dayOfWeek isOpen openTime closeTime }
  }
`

const DAY_NAMES = ['Sunday','Monday','Tuesday','Wednesday','Thursday','Friday','Saturday']

const hoursLoading = ref(false)
const hoursSaving  = ref(false)

// One reactive object per day, ordered Sun–Sat
const hoursForm = ref(
  Array.from({ length: 7 }, (_, i) => ({
    dayOfWeek: i,
    isOpen:    false,
    openTime:  '09:00',
    closeTime: '18:00',
  }))
)

// Load hours when the tab is first activated
watch(activeTab, async (tab) => {
  if (tab === 'hours' && !hoursLoading.value) {
    hoursLoading.value = true
    try {
      const data = await gql(CLINIC_HOURS_QUERY)
      data.clinicHours.forEach(h => {
        const day = hoursForm.value[h.dayOfWeek]
        day.isOpen    = h.isOpen
        day.openTime  = h.openTime  ?? '09:00'
        day.closeTime = h.closeTime ?? '18:00'
      })
    } catch {
      // Non-fatal — form stays with defaults
    } finally {
      hoursLoading.value = false
    }
  }
  if (tab === 'daily-rates') {
    await loadDailyRatesTab()
  }
})

function fmtDate(d) {
  if (!d) return '—'
  return new Date(d).toLocaleDateString('en-PH', { year: 'numeric', month: 'short', day: 'numeric' })
}

async function saveHours() {
  hoursError.value = ''
  hoursSaved.value = false

  // Validate: open days must have both times
  for (const day of hoursForm.value) {
    if (day.isOpen && (!day.openTime || !day.closeTime)) {
      hoursError.value = `${DAY_NAMES[day.dayOfWeek]}: opening and closing times are required.`
      return
    }
    if (day.isOpen && day.openTime >= day.closeTime) {
      hoursError.value = `${DAY_NAMES[day.dayOfWeek]}: closing time must be after opening time.`
      return
    }
  }

  hoursSaving.value = true
  try {
    await gql(UPDATE_HOURS_MUTATION, {
      hours: hoursForm.value.map(d => ({
        dayOfWeek: d.dayOfWeek,
        isOpen:    d.isOpen,
        openTime:  d.isOpen ? d.openTime  : null,
        closeTime: d.isOpen ? d.closeTime : null,
      })),
    })
    hoursSaved.value = true
  } catch (err) {
    hoursError.value = err.message ?? 'Failed to save. Please try again.'
  } finally {
    hoursSaving.value = false
  }
}

// ── Staff Daily Rates ─────────────────────────────────────────
const STAFF_QUERY_FOR_RATES = `
  query { staff(activeOnly: true) { id firstName lastName role } }
`

const dailyRateStaffRaw     = ref([])
const showDailyRateModal    = ref(false)
const dailyRateSaving       = ref(false)
const dailyRateModalError   = ref('')

const dailyRateForm = reactive({
  userId:        '',
  staffName:     '',
  amount:        null,
  mode:          'today',   // 'today' | 'future'
  futureDate:    '',
  notes:         '',
  currentRate:   null,
  currentFrom:   null,
})

// Tomorrow's date string for the future date picker min attribute
const dailyRateTomorrowStr = computed(() => {
  const d = new Date()
  d.setDate(d.getDate() + 1)
  return d.toISOString().slice(0, 10)
})

// Today's date string for comparisons
const todayStr = () => new Date().toISOString().slice(0, 10)

// Determine the "current" rate for a user: effective_from <= today AND (effective_to IS NULL OR effective_to >= today)
function currentRateForUser(userId) {
  const today = todayStr()
  return attendanceStore.rates.find(r =>
    r.userId === userId && r.effectiveFrom <= today && (!r.effectiveTo || r.effectiveTo >= today)
  ) ?? null
}

// Staff list enriched with their current rate (based on today, not just effective_to IS NULL)
const dailyRateStaffList = computed(() => {
  return dailyRateStaffRaw.value.map(s => {
    return { ...s, activeRate: currentRateForUser(s.id) }
  })
})

// Upcoming rates: effective_from > today AND effective_to IS NULL (future-dated open-ended rates)
const dailyRateUpcoming = computed(() => {
  const today = todayStr()
  return attendanceStore.rates.filter(r => r.effectiveFrom > today && !r.effectiveTo)
})

// Historical rates: closed ones (effective_to is set)
const dailyRateHistory = computed(() => {
  return attendanceStore.rates.filter(r => r.effectiveTo)
})

async function loadDailyRatesTab() {
  if (dailyRateStaffRaw.value.length === 0) {
    try {
      const data = await gql(STAFF_QUERY_FOR_RATES)
      dailyRateStaffRaw.value = data.staff ?? []
    } catch { /* non-fatal */ }
  }
  await attendanceStore.fetchRates()
}

function openDailyRateModal(staff) {
  const active = staff.activeRate
  dailyRateForm.userId        = staff.id
  dailyRateForm.staffName     = `${staff.firstName} ${staff.lastName}`
  dailyRateForm.amount        = active ? active.dailyRateCents / 100 : null
  dailyRateForm.mode          = 'today'
  dailyRateForm.futureDate    = ''
  dailyRateForm.notes         = ''
  dailyRateForm.currentRate   = active?.dailyRateCents ?? null
  dailyRateForm.currentFrom   = active?.effectiveFrom ?? null
  dailyRateModalError.value   = ''
  showDailyRateModal.value    = true
}

async function saveDailyRate() {
  dailyRateModalError.value = ''
  if (!dailyRateForm.amount || dailyRateForm.amount <= 0) {
    dailyRateModalError.value = 'Daily rate must be greater than zero.'
    return
  }

  // Determine effective date based on selected mode
  const effectiveFrom = dailyRateForm.mode === 'future'
    ? dailyRateForm.futureDate
    : new Date().toISOString().slice(0, 10)

  if (dailyRateForm.mode === 'future' && !dailyRateForm.futureDate) {
    dailyRateModalError.value = 'Please select a future date.'
    return
  }

  dailyRateSaving.value = true
  try {
    await attendanceStore.setDailyRate({
      userId:         dailyRateForm.userId,
      dailyRateCents: Math.round(dailyRateForm.amount * 100),
      effectiveFrom,
      notes:          dailyRateForm.notes.trim() || null,
    })
    showDailyRateModal.value = false
    // Build descriptive success message
    const amountStr = fmtMoney(Math.round(dailyRateForm.amount * 100))
    const dateStr   = fmtDate(effectiveFrom)
    dailyRateSavedMsg.value = `${dailyRateForm.staffName}'s daily rate is now ${amountStr}/day effective ${dateStr}.`
  } catch (err) {
    dailyRateModalError.value = err.message ?? 'Failed to save rate.'
  } finally {
    dailyRateSaving.value = false
  }
}

function fmtMoney(cents) {
  if (cents == null) return '—'
  return '₱' + (cents / 100).toLocaleString('en-PH', {
    minimumFractionDigits: 2, maximumFractionDigits: 2,
  })
}
</script>
