use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Enums ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "dental_visit_frequency", rename_all = "snake_case")]
pub enum DentalVisitFrequency {
    None,
    Irregular,
    Regular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "snacking_frequency", rename_all = "snake_case")]
pub enum SnackingFrequency {
    OneToTwoTimes,
    MoreThanThreeTimes,
    MealTime,
}

// ── Known habit keys ──────────────────────────────────────────────────────────
#[allow(dead_code)]
pub const HABITS: &[&str] = &[
    "night_time_bottle_feeding",
    "tongue_thrusting",
    "nail_biting",
    "thumb_sucking",
    "teeth_grinding",
    "mouth_breathing",
];

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct DentalHistoryRow {
    pub patient_id: Uuid,

    // Previous dentist
    pub previous_dentist: Option<String>,
    pub last_visit:       Option<NaiveDate>,

    // Dental habits & background
    pub consultation_reason:   Option<String>,
    pub toothpaste_brand:      Option<String>,
    pub brushing_frequency:    Option<String>,
    pub received_fluorides:    Option<bool>,
    pub first_dental_visit:    Option<bool>,
    pub had_bad_experience:    Option<bool>,

    // Parental / family
    pub difficulty_brushing_child: Option<bool>,
    pub family_member_tooth_decay: Option<bool>,

    // Frequency
    pub dental_visit_frequency: Option<DentalVisitFrequency>,
    pub snacking_frequency:     Option<SnackingFrequency>,

    // Diet & habits
    pub meals_snacks_consist_of: Option<String>,
    pub habits:                  serde_json::Value, // JSONB array

    // Notes
    pub remarks: Option<String>,

    pub updated_at: DateTime<Utc>,
}

// ── GraphQL output type ───────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct DentalHistory {
    pub patient_id: Uuid,

    pub previous_dentist: Option<String>,
    pub last_visit:       Option<NaiveDate>,

    pub consultation_reason:   Option<String>,
    pub toothpaste_brand:      Option<String>,
    pub brushing_frequency:    Option<String>,
    pub received_fluorides:    Option<bool>,
    pub first_dental_visit:    Option<bool>,
    pub had_bad_experience:    Option<bool>,

    pub difficulty_brushing_child: Option<bool>,
    pub family_member_tooth_decay: Option<bool>,

    pub dental_visit_frequency: Option<DentalVisitFrequency>,
    pub snacking_frequency:     Option<SnackingFrequency>,

    pub meals_snacks_consist_of: Option<String>,
    pub habits:                  Vec<String>,

    pub remarks: Option<String>,

    pub updated_at: DateTime<Utc>,
}

impl From<DentalHistoryRow> for DentalHistory {
    fn from(r: DentalHistoryRow) -> Self {
        let habits: Vec<String> = r.habits
            .as_array()
            .map(|arr| arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect())
            .unwrap_or_default();

        DentalHistory {
            patient_id:               r.patient_id,
            previous_dentist:         r.previous_dentist,
            last_visit:               r.last_visit,
            consultation_reason:      r.consultation_reason,
            toothpaste_brand:         r.toothpaste_brand,
            brushing_frequency:       r.brushing_frequency,
            received_fluorides:       r.received_fluorides,
            first_dental_visit:       r.first_dental_visit,
            had_bad_experience:       r.had_bad_experience,
            difficulty_brushing_child: r.difficulty_brushing_child,
            family_member_tooth_decay: r.family_member_tooth_decay,
            dental_visit_frequency:   r.dental_visit_frequency,
            snacking_frequency:       r.snacking_frequency,
            meals_snacks_consist_of:  r.meals_snacks_consist_of,
            habits,
            remarks:                  r.remarks,
            updated_at:               r.updated_at,
        }
    }
}

// ── Input type ────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct UpsertDentalHistoryInput {
    pub previous_dentist: Option<String>,
    pub last_visit:       Option<NaiveDate>,

    pub consultation_reason:   Option<String>,
    pub toothpaste_brand:      Option<String>,
    pub brushing_frequency:    Option<String>,
    pub received_fluorides:    Option<bool>,
    pub first_dental_visit:    Option<bool>,
    pub had_bad_experience:    Option<bool>,

    pub difficulty_brushing_child: Option<bool>,
    pub family_member_tooth_decay: Option<bool>,

    pub dental_visit_frequency: Option<DentalVisitFrequency>,
    pub snacking_frequency:     Option<SnackingFrequency>,

    pub meals_snacks_consist_of: Option<String>,
    pub habits:                  Option<Vec<String>>,

    pub remarks: Option<String>,
}
