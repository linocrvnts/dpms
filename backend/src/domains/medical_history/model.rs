use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Known condition keys ──────────────────────────────────────────────────────
// Known condition keys — used by the frontend for the checklist.
// Suppressed here since the backend treats conditions as opaque strings.
#[allow(dead_code)]
pub const CONDITIONS: &[&str] = &[
    "high_blood_pressure",
    "low_blood_pressure",
    "epilepsy_convulsions",
    "aids_hiv",
    "sexually_transmitted_disease",
    "stomach_troubles_ulcers",
    "fainting_seizure",
    "rapid_weight_loss",
    "radiation_therapy",
    "joint_replacement_implant",
    "heart_surgery",
    "heart_attack",
    "thyroid_problem",
    "heart_disease",
    "heart_murmur",
    "hepatitis_liver_disease",
    "rheumatic_fever",
    "hay_fever_allergies",
    "respiratory_problems",
    "hepatitis_jaundice",
    "tuberculosis",
    "swollen_ankles",
    "kidney_disease",
    "diabetes",
    "chest_pain",
    "stroke",
    "cancer_tumors",
    "anemia",
    "angina",
    "asthma",
    "emphysema",
    "bleeding_problems",
    "head_injuries",
    "arthritis_rheumatism",
];

// ── Required question fields ──────────────────────────────────────────────────
// The 7 clinically required boolean questions. Used to compute completion_status.
pub const REQUIRED_QUESTION_FIELDS: &[&str] = &[
    "in_good_health",
    "under_medical_treatment",
    "has_serious_illness",
    "has_been_hospitalized",
    "taking_medications",
    "uses_tobacco",
    "uses_drugs_alcohol",
];

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct MedicalHistoryRow {
    pub patient_id: Uuid,

    // Physician
    pub physician_name:      Option<String>,
    pub physician_specialty: Option<String>,
    pub physician_address:   Option<String>,
    pub physician_contact:   Option<String>,

    // General health — nullable to support incomplete imports
    pub in_good_health:            Option<bool>,
    pub health_condition:          Option<String>,
    pub under_medical_treatment:   Option<bool>,
    pub treatment_condition:       Option<String>,
    pub has_serious_illness:       Option<bool>,
    pub illness_details:           Option<String>,
    pub has_been_hospitalized:     Option<bool>,
    pub hospitalization_details:   Option<String>,
    pub taking_medications:        Option<bool>,
    pub medications_list:          Option<String>,

    // Lifestyle
    pub uses_tobacco:       Option<bool>,
    pub uses_drugs_alcohol: Option<bool>,

    // Allergies
    pub allergic_local_anesthetic: Option<bool>,
    pub allergic_penicillin:       Option<bool>,
    pub allergic_antibiotics:      Option<bool>,
    pub allergic_sulfa_drugs:      Option<bool>,
    pub allergic_aspirin:          Option<bool>,
    pub allergic_latex:            Option<bool>,
    pub allergies_other:           Option<String>,

    // Vitals
    pub bleeding_time:  Option<String>,
    pub blood_type:     Option<String>,
    pub blood_pressure: Option<String>,

    // Women only
    pub is_pregnant:      Option<bool>,
    pub is_nursing:       Option<bool>,
    pub on_birth_control: Option<bool>,

    // Conditions
    pub conditions:       serde_json::Value, // JSONB array of strings
    pub conditions_other: Option<String>,

    // Signature
    pub signature_data: Option<String>,

    // Completion tracking
    pub completion_status: String,
    pub completed_at:      Option<DateTime<Utc>>,
    pub completed_by:      Option<Uuid>,
    pub missing_fields:    Option<serde_json::Value>,
    pub import_metadata:   Option<serde_json::Value>,

    pub updated_at: DateTime<Utc>,
}

// ── GraphQL output type ───────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct MedicalHistory {
    pub patient_id: Uuid,

    // Physician
    pub physician_name:      Option<String>,
    pub physician_specialty: Option<String>,
    pub physician_address:   Option<String>,
    pub physician_contact:   Option<String>,

    // General health — now Option<bool> to preserve NULL semantics
    // NULL = unknown/not provided, false = explicitly answered "No"
    pub in_good_health:          Option<bool>,
    pub health_condition:        Option<String>,
    pub under_medical_treatment: Option<bool>,
    pub treatment_condition:     Option<String>,
    pub has_serious_illness:     Option<bool>,
    pub illness_details:         Option<String>,
    pub has_been_hospitalized:   Option<bool>,
    pub hospitalization_details: Option<String>,
    pub taking_medications:      Option<bool>,
    pub medications_list:        Option<String>,

    // Lifestyle
    pub uses_tobacco:       Option<bool>,
    pub uses_drugs_alcohol: Option<bool>,

    // Allergies
    pub allergic_local_anesthetic: Option<bool>,
    pub allergic_penicillin:       Option<bool>,
    pub allergic_antibiotics:      Option<bool>,
    pub allergic_sulfa_drugs:      Option<bool>,
    pub allergic_aspirin:          Option<bool>,
    pub allergic_latex:            Option<bool>,
    pub allergies_other:           Option<String>,

    // Vitals
    pub bleeding_time:  Option<String>,
    pub blood_type:     Option<String>,
    pub blood_pressure: Option<String>,

    // Women only
    pub is_pregnant:      Option<bool>,
    pub is_nursing:       Option<bool>,
    pub on_birth_control: Option<bool>,

    // Conditions — returned as a list of string keys
    pub conditions:       Vec<String>,
    pub conditions_other: Option<String>,

    // Signature
    pub signature_data: Option<String>,

    // Completion tracking
    pub completion_status: String,
    pub completed_at:      Option<DateTime<Utc>>,
    pub completed_by:      Option<Uuid>,
    pub missing_fields:    Option<Vec<String>>,
    pub import_metadata:   Option<serde_json::Value>,

    pub updated_at: DateTime<Utc>,
}

impl From<MedicalHistoryRow> for MedicalHistory {
    fn from(r: MedicalHistoryRow) -> Self {
        let conditions: Vec<String> = r.conditions
            .as_array()
            .map(|arr| arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect())
            .unwrap_or_default();

        let missing_fields: Option<Vec<String>> = r.missing_fields.as_ref().and_then(|v| {
            v.as_array().map(|arr| {
                arr.iter().filter_map(|v| v.as_str().map(String::from)).collect()
            })
        });

        MedicalHistory {
            patient_id:               r.patient_id,
            physician_name:           r.physician_name,
            physician_specialty:      r.physician_specialty,
            physician_address:        r.physician_address,
            physician_contact:        r.physician_contact,
            in_good_health:           r.in_good_health,
            health_condition:         r.health_condition,
            under_medical_treatment:  r.under_medical_treatment,
            treatment_condition:      r.treatment_condition,
            has_serious_illness:      r.has_serious_illness,
            illness_details:          r.illness_details,
            has_been_hospitalized:    r.has_been_hospitalized,
            hospitalization_details:  r.hospitalization_details,
            taking_medications:       r.taking_medications,
            medications_list:         r.medications_list,
            uses_tobacco:             r.uses_tobacco,
            uses_drugs_alcohol:       r.uses_drugs_alcohol,
            allergic_local_anesthetic: r.allergic_local_anesthetic,
            allergic_penicillin:      r.allergic_penicillin,
            allergic_antibiotics:     r.allergic_antibiotics,
            allergic_sulfa_drugs:     r.allergic_sulfa_drugs,
            allergic_aspirin:         r.allergic_aspirin,
            allergic_latex:           r.allergic_latex,
            allergies_other:          r.allergies_other,
            bleeding_time:            r.bleeding_time,
            blood_type:               r.blood_type,
            blood_pressure:           r.blood_pressure,
            is_pregnant:              r.is_pregnant,
            is_nursing:               r.is_nursing,
            on_birth_control:         r.on_birth_control,
            conditions,
            conditions_other:         r.conditions_other,
            signature_data:           r.signature_data,
            completion_status:        r.completion_status,
            completed_at:             r.completed_at,
            completed_by:             r.completed_by,
            missing_fields,
            import_metadata:          r.import_metadata,
            updated_at:               r.updated_at,
        }
    }
}

// ── Completion service ────────────────────────────────────────────────────────

/// Result of checking medical history completeness.
#[derive(SimpleObject, Debug, Clone)]
pub struct MedicalHistoryCompletionStatus {
    pub patient_id:        Uuid,
    pub completion_status: String,
    pub missing_fields:    Vec<String>,
    pub is_complete:       bool,
}

/// Compute completion status and missing fields from the 7 required questions.
/// Returns ("complete"|"incomplete", Vec<missing field names>).
pub fn compute_completion(
    in_good_health: Option<bool>,
    under_medical_treatment: Option<bool>,
    has_serious_illness: Option<bool>,
    has_been_hospitalized: Option<bool>,
    taking_medications: Option<bool>,
    uses_tobacco: Option<bool>,
    uses_drugs_alcohol: Option<bool>,
) -> (String, Vec<String>) {
    let fields: &[(&str, Option<bool>)] = &[
        ("in_good_health", in_good_health),
        ("under_medical_treatment", under_medical_treatment),
        ("has_serious_illness", has_serious_illness),
        ("has_been_hospitalized", has_been_hospitalized),
        ("taking_medications", taking_medications),
        ("uses_tobacco", uses_tobacco),
        ("uses_drugs_alcohol", uses_drugs_alcohol),
    ];

    let missing: Vec<String> = fields.iter()
        .filter(|(_, v)| v.is_none())
        .map(|(name, _)| name.to_string())
        .collect();

    let status = if missing.is_empty() { "complete" } else { "incomplete" };
    (status.to_string(), missing)
}

// ── Input type ────────────────────────────────────────────────────────────────
// Single input used for both create and update (upsert).

#[derive(InputObject)]
pub struct UpsertMedicalHistoryInput {
    // Physician
    pub physician_name:      Option<String>,
    pub physician_specialty: Option<String>,
    pub physician_address:   Option<String>,
    pub physician_contact:   Option<String>,

    // General health
    pub in_good_health:          Option<bool>,
    pub health_condition:        Option<String>,
    pub under_medical_treatment: Option<bool>,
    pub treatment_condition:     Option<String>,
    pub has_serious_illness:     Option<bool>,
    pub illness_details:         Option<String>,
    pub has_been_hospitalized:   Option<bool>,
    pub hospitalization_details: Option<String>,
    pub taking_medications:      Option<bool>,
    pub medications_list:        Option<String>,

    // Lifestyle
    pub uses_tobacco:       Option<bool>,
    pub uses_drugs_alcohol: Option<bool>,

    // Allergies
    pub allergic_local_anesthetic: Option<bool>,
    pub allergic_penicillin:       Option<bool>,
    pub allergic_antibiotics:      Option<bool>,
    pub allergic_sulfa_drugs:      Option<bool>,
    pub allergic_aspirin:          Option<bool>,
    pub allergic_latex:            Option<bool>,
    pub allergies_other:           Option<String>,

    // Vitals
    pub bleeding_time:  Option<String>,
    pub blood_type:     Option<String>,
    pub blood_pressure: Option<String>,

    // Women only
    pub is_pregnant:      Option<bool>,
    pub is_nursing:       Option<bool>,
    pub on_birth_control: Option<bool>,

    // Conditions — list of string keys from the CONDITIONS constant
    pub conditions:       Option<Vec<String>>,
    pub conditions_other: Option<String>,

    // Signature
    pub signature_data: Option<String>,

    // Import metadata — optional, for seeder/import use
    pub import_metadata: Option<serde_json::Value>,
}
