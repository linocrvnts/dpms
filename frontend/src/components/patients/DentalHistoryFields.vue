<template>
  <div class="row g-4">

    <!-- ── Previous dentist ───────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Previous dentist</div>
      <div class="row g-3">
        <div class="col-md-6">
          <label class="form-label" for="dh-previous-dentist">Dentist name</label>
          <input type="text" class="form-control" id="dh-previous-dentist"
                 v-model="dh.previousDentist" placeholder="Full name" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="dh-last-visit">Last visit</label>
          <AppDatePicker v-model="dh.lastVisit" id="dh-last-visit"
                         placeholder="Select date" />
        </div>
      </div>
    </div>

    <!-- ── Dental habits & background ────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Dental habits & background</div>
      <div class="row g-3">

        <div class="col-12">
          <div class="form-label">What prompted you to seek dental consultation?</div>
          <input type="text" class="form-control" id="dh-consultation-reason"
                 v-model="dh.consultationReason" placeholder="Describe reason" />
        </div>

        <div class="col-md-6">
          <label class="form-label" for="dh-toothpaste">Toothpaste brand</label>
          <input type="text" class="form-control" id="dh-toothpaste"
                 v-model="dh.toothpasteBrand" placeholder="Brand name" />
        </div>
        <div class="col-md-6">
          <label class="form-label" for="dh-brushing-freq">Brushing frequency</label>
          <input type="text" class="form-control" id="dh-brushing-freq"
                 v-model="dh.brushingFrequency" placeholder="e.g. 2x a day" />
        </div>

        <div class="col-md-6">
          <div class="form-label">Received fluorides in any form?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="receivedFluorides" :value="true" v-model="dh.receivedFluorides" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="receivedFluorides" :value="false" v-model="dh.receivedFluorides" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>

        <div class="col-md-6">
          <div class="form-label">First time to visit a dentist?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="firstDentalVisit" :value="true" v-model="dh.firstDentalVisit" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="firstDentalVisit" :value="false" v-model="dh.firstDentalVisit" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>

        <div class="col-12">
          <div class="form-label">Had any bad medical / dental experience?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="hadBadExperience" :value="true" v-model="dh.hadBadExperience" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="hadBadExperience" :value="false" v-model="dh.hadBadExperience" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>

      </div>
    </div>

    <!-- ── Parental / family ──────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Parental / family</div>
      <div class="row g-3">

        <div class="col-md-6">
          <div class="form-label">For parents: difficulty brushing your child's teeth?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="difficultyBrushingChild" :value="true" v-model="dh.difficultyBrushingChild" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="difficultyBrushingChild" :value="false" v-model="dh.difficultyBrushingChild" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>

        <div class="col-md-6">
          <div class="form-label">Any family member / sibling / caregiver with tooth decay?</div>
          <div>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="familyMemberToothDecay" :value="true" v-model="dh.familyMemberToothDecay" />
              <span class="form-check-label">Yes</span>
            </label>
            <label class="form-check form-check-inline">
              <input class="form-check-input" type="radio" name="familyMemberToothDecay" :value="false" v-model="dh.familyMemberToothDecay" />
              <span class="form-check-label">No</span>
            </label>
          </div>
        </div>

      </div>
    </div>

    <!-- ── Frequency ──────────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Frequency</div>
      <div class="row g-3">

        <div class="col-md-6">
          <label class="form-label" for="dh-visit-freq">Routine dental visit</label>
          <select class="form-select" id="dh-visit-freq" v-model="dh.dentalVisitFrequency">
            <option value="">Select…</option>
            <option value="NONE">None</option>
            <option value="IRREGULAR">Irregular</option>
            <option value="REGULAR">Regular</option>
          </select>
        </div>

        <div class="col-md-6">
          <label class="form-label" for="dh-snacking-freq">Snacking frequency</label>
          <select class="form-select" id="dh-snacking-freq" v-model="dh.snackingFrequency">
            <option value="">Select…</option>
            <option value="ONE_TO_TWO_TIMES">1–2x a day</option>
            <option value="MORE_THAN_THREE_TIMES">More than 3x a day</option>
            <option value="MEAL_TIME">Meal time only</option>
          </select>
        </div>

      </div>
    </div>

    <!-- ── Diet & habits ─────────────────────────────────────────────── -->
    <div class="col-12">
      <div class="subheader mb-2">Diet & habits</div>
      <div class="row g-3">

        <div class="col-12">
          <label class="form-label" for="dh-meals">Meals and snacks consist of</label>
          <input type="text" class="form-control" id="dh-meals"
                 v-model="dh.mealsSnacksConsistOf"
                 placeholder="e.g. rice, vegetables, sweets, soft drinks" />
        </div>

        <div class="col-12">
          <div class="form-label">Habits</div>
          <div class="row g-2">
            <div class="col-md-4 col-sm-6" v-for="habit in HABITS" :key="habit.key">
              <label class="form-check">
                <input type="checkbox" class="form-check-input"
                       :value="habit.key" v-model="dh.habits" />
                <span class="form-check-label">{{ habit.label }}</span>
              </label>
            </div>
          </div>
        </div>

      </div>
    </div>

    <!-- ── Remarks ────────────────────────────────────────────────────── -->
    <div class="col-12">
      <label class="form-label" for="dh-remarks">Remarks</label>
      <textarea class="form-control" id="dh-remarks" rows="3"
                v-model="dh.remarks" placeholder="Additional notes or observations"></textarea>
    </div>

  </div>
</template>

<script setup>
import AppDatePicker from '@/components/ui/AppDatePicker.vue'

defineProps({
  dh: { type: Object, required: true },
})

const HABITS = [
  { key: 'night_time_bottle_feeding', label: 'Night time bottle feeding' },
  { key: 'tongue_thrusting',          label: 'Tongue thrusting'          },
  { key: 'nail_biting',               label: 'Nail biting'               },
  { key: 'thumb_sucking',             label: 'Thumb sucking'             },
  { key: 'teeth_grinding',            label: 'Teeth grinding'            },
  { key: 'mouth_breathing',           label: 'Mouth breathing'           },
]
</script>
