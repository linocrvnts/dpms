//! Shared seed-data module for dev seeding and integration tests.
//!
//! This module lives in `src/` so it can be imported by both:
//! - `src/bin/seed.rs` (the `cargo run --bin seed` CLI)
//! - `tests/helpers/seed.rs` (re-exports for `#[sqlx::test]`)
//!
//! All functions take `&PgPool` (or an executor) and insert directly via sqlx.
//! No GraphQL layer, no auth — raw DB inserts for speed and simplicity.

use chrono::{Datelike, NaiveDate};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── Constants ─────────────────────────────────────────────────────────────────

/// Argon2id hash for password "ChangeMe123!".
pub const KNOWN_HASH: &str =
    "$argon2id$v=19$m=4096,t=3,p=1$HD0CUKc9gD+RPgq1gm98pA$ylnMRZfOnNr2HQaS0ZSQy3dVem9559fPQ6ghTp+bffw";

/// Main Branch UUID — inserted by the migration.
pub const BRANCH_MAIN: &str = "00000000-0000-0000-0000-000000000001";

/// PDA Informed Consent v1.0 template UUID — inserted by the migration.
pub const TEMPLATE_V1: &str = "10000000-0000-0000-0000-000000000001";

// ── Seed profiles ─────────────────────────────────────────────────────────────

/// Controls how much data `seed_all` inserts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedProfile {
    /// Owner account + 1 dentist + 1 patient + 1 treatment.
    /// Enough to log in and walk through the core workflow once.
    Minimal,
    /// Full scenario: multiple staff, patients, appointments in every status,
    /// invoices, cash register, inventory, attendance, audit logs.
    Full,
}

// ── Return struct ─────────────────────────────────────────────────────────────

/// IDs produced by seeding so callers can reference them.
#[derive(Debug, Clone)]
pub struct SeedIds {
    pub branch_main:   Uuid,
    pub branch_north:  Option<Uuid>,

    pub owner_id:      Uuid,
    pub admin_id:      Option<Uuid>,
    pub dentist_id:    Uuid,
    pub dentist2_id:   Option<Uuid>,
    pub staff_id:      Option<Uuid>,

    pub patient_full:    Uuid,
    pub patient_minimal: Option<Uuid>,

    pub tx_cleaning:   Uuid,
    pub tx_root_canal: Option<Uuid>,
    pub tx_whitening:  Option<Uuid>,
}

// ═══════════════════════════════════════════════════════════════════════════════
// Top-level orchestrators
// ═══════════════════════════════════════════════════════════════════════════════

/// Seed the database according to the chosen profile. Returns IDs for reference.
pub async fn seed_all(pool: &PgPool, profile: SeedProfile) -> SeedIds {
    match profile {
        SeedProfile::Minimal => seed_minimal(pool).await,
        SeedProfile::Full    => seed_full(pool).await,
    }
}

/// Minimal: owner + dentist + patient + treatment. Enough to log in and test.
async fn seed_minimal(pool: &PgPool) -> SeedIds {
    let branch_main = Uuid::parse_str(BRANCH_MAIN).unwrap();

    let owner_id   = seed_user_full(pool, "Clinic", "Owner", "owner@clinic.local", "owner", true).await;
    let dentist_id = seed_user_full(pool, "Ana",    "Cruz",  "ana@clinic.local",   "dentist", true).await;
    seed_staff_profile(pool, dentist_id, Some(branch_main), Some("General Dentistry"), None, None).await;

    let patient_full = seed_patient_full(pool).await;
    let tx_cleaning  = seed_treatment_full(pool, "Oral Prophylaxis", "Preventive", 30, 100000).await;

    SeedIds {
        branch_main,
        branch_north: None,
        owner_id,
        admin_id:    None,
        dentist_id,
        dentist2_id: None,
        staff_id:    None,
        patient_full,
        patient_minimal: None,
        tx_cleaning,
        tx_root_canal: None,
        tx_whitening:  None,
    }
}

/// Full: the complete clinic scenario with edge cases.
async fn seed_full(pool: &PgPool) -> SeedIds {
    let branch_main  = Uuid::parse_str(BRANCH_MAIN).unwrap();
    let branch_north = seed_branch(pool, "North Branch", Some("123 Rizal Ave, Quezon City"), Some("+63 2 1234 5678")).await;

    // ── Users ─────────────────────────────────────────────────────────────
    let owner_id    = seed_user_full(pool, "Maria",  "Santos",  "owner@clinic.local",  "owner",   true).await;
    let admin_id    = seed_user_full(pool, "Carlos", "Reyes",   "carlos@clinic.local", "admin",   true).await;
    let dentist_id  = seed_user_full(pool, "Ana",    "Cruz",    "ana@clinic.local",    "dentist", true).await;
    let dentist2_id = seed_user_full(pool, "Jose",   "Garcia",  "jose@clinic.local",   "dentist", true).await;
    let staff_id    = seed_user_full(pool, "Rosa",   "Mendoza", "rosa@clinic.local",   "staff",   true).await;
    let _inactive   = seed_user_full(pool, "Pedro",  "Lim",     "pedro@clinic.local",  "staff",   false).await;

    seed_staff_profile(pool, dentist_id,  Some(branch_main),  Some("Orthodontics"), Some("+63 917 111 2222"), Some(8)).await;
    seed_staff_profile(pool, dentist2_id, Some(branch_north), Some("Endodontics"),  Some("+63 917 333 4444"), Some(5)).await;
    seed_staff_profile(pool, staff_id,    Some(branch_main),  None,                 Some("+63 917 555 6666"), None).await;
    seed_staff_profile(pool, admin_id,    None,               None,                 Some("+63 917 777 8888"), None).await;

    // ── Patients ──────────────────────────────────────────────────────────
    let patient_full    = seed_patient_full(pool).await;
    let patient_minimal = seed_patient_minimal(pool).await;
    let _patient_archived = seed_patient_inactive(pool).await;

    seed_medical_history(pool, patient_full).await;
    seed_dental_history(pool, patient_full).await;
    seed_dental_chart(pool, patient_full).await;
    seed_consent_signatures(pool, patient_full).await;

    // ── Treatments ────────────────────────────────────────────────────────
    // 1. General Dentistry & Preventive Care
    seed_treatment_full(pool, "Consultation",                    "General Dentistry",  30,    60000).await;
    let tx_cleaning = seed_treatment_full(pool, "Oral Prophylaxis", "Preventive",      30,   100000).await;
    seed_treatment_full(pool, "Pit and Fissure Sealant",         "Preventive",         30,   100000).await;
    seed_treatment_full(pool, "Fluoride Treatment",              "Preventive",         20,    80000).await;
    seed_treatment_full(pool, "Restoration",                     "Restorative",        30,    60000).await;
    seed_treatment_full(pool, "Tooth Splinting",                 "General Dentistry",  30,   200000).await;

    // 2. Restorative Dentistry (Pasta)
    seed_treatment_full(pool, "Direct Veneer",                   "Restorative",        60,   600000).await;
    let tx_indirect_veneer = seed_treatment_full(pool, "Indirect Veneer", "Restorative", 60, 1200000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_indirect_veneer)
        .execute(pool).await.expect("mark Indirect Veneer as multi-session");
    seed_treatment_full(pool, "Post and Core Build-up",          "Restorative",        30,   300000).await;
    seed_treatment_full(pool, "Diastema Closure",                "Restorative",        30,   350000).await;

    // 3. Oral Surgery & Endodontics
    seed_treatment_full(pool, "Simple Extraction",               "Oral Surgery",       30,   100000).await;
    let tx_surgery = seed_treatment_full(pool, "Surgery",        "Oral Surgery",       90,   500000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_surgery)
        .execute(pool).await.expect("mark Surgery as multi-session");
    seed_treatment_full(pool, "Impacted Tooth (Odontectomy)",    "Oral Surgery",       90,   700000).await;
    seed_treatment_full(pool, "Root Canal (Mono-rooted)",        "Endodontics",        60,   400000).await;
    let tx_root_canal = seed_treatment_full(pool, "Root Canal (Multi-rooted)", "Endodontics", 90, 500000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_root_canal)
        .execute(pool).await.expect("mark multi-rooted RCT as multi-session");
    seed_treatment_full(pool, "Pulpotomy",                       "Endodontics",        30,   200000).await;
    seed_treatment_full(pool, "Pulpectomy",                      "Endodontics",        45,   250000).await;
    seed_treatment_full(pool, "Biopsy",                          "Oral Surgery",       60,   550000).await;

    // 4. Periodontal
    seed_treatment_full(pool, "Scaling and Root Planing",        "Periodontal",        60,   400000).await;
    seed_treatment_full(pool, "Gingivectomy",                    "Periodontal",        30,   500000).await;

    // 5. Prosthodontics & Orthodontics
    seed_treatment_full(pool, "Dental Crown",                    "Prosthodontics",     60,   800000).await;
    let tx_denture = seed_treatment_full(pool, "Denture",      "Prosthodontics",     90,   800000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_denture)
        .execute(pool).await.expect("mark Denture as multi-session");
    seed_treatment_full(pool, "Fixed Bridge",                    "Prosthodontics",     90,  2000000).await;
    let tx_braces = seed_treatment_full(pool, "Orthodontic Treatment (Braces)", "Orthodontics", 60, 5000000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_braces)
        .execute(pool).await.expect("mark Braces as multi-session");
    let tx_retainers = seed_treatment_full(pool, "Retainers (Per Arch)", "Orthodontics", 30, 600000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_retainers)
        .execute(pool).await.expect("mark Retainers as multi-session");

    // 6. Diagnostics
    seed_treatment_full(pool, "Dental X-ray (Periapical)",       "Diagnostics",        15,    50000).await;
    seed_treatment_full(pool, "Panoramic X-ray",                 "Diagnostics",        15,   150000).await;

    // 7. Other Specialized Services
    let tx_implant = seed_treatment_full(pool, "Dental Implant", "Specialized",       120,  8000000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_implant)
        .execute(pool).await.expect("mark Dental Implant as multi-session");
    seed_treatment_full(pool, "Bone Graft",                      "Specialized",        90,  4000000).await;
    let tx_whitening = seed_treatment_full(pool, "Teeth Whitening", "Specialized",     60,  1400000).await;
    let tx_tmj = seed_treatment_full(pool, "TMJ Splint",         "Specialized",        60,  1000000).await;
    sqlx::query!("UPDATE treatments SET is_multi_session = TRUE WHERE id = $1", tx_tmj)
        .execute(pool).await.expect("mark TMJ Splint as multi-session");

    // ── Appointments ──────────────────────────────────────────────────────
    let today     = chrono::Local::now().date_naive();
    let yesterday = today - chrono::Duration::days(1);
    let tomorrow  = today + chrono::Duration::days(1);

    let _appt_pending   = seed_appointment(pool, branch_main,  patient_full,    Some(dentist_id),  Some(tx_cleaning),   today,    "09:00", 45, "pending").await;
    let _appt_confirmed = seed_appointment(pool, branch_main,  patient_full,    Some(dentist_id),  Some(tx_whitening),  tomorrow, "10:00", 60, "confirmed").await;
    let appt_completed  = seed_appointment(pool, branch_main,  patient_full,    Some(dentist_id),  Some(tx_cleaning),   yesterday,"09:00", 45, "completed").await;
    let _appt_cancelled = seed_appointment(pool, branch_north, patient_minimal, Some(dentist2_id), Some(tx_root_canal), yesterday,"14:00", 90, "cancelled").await;
    let _appt_no_show   = seed_appointment(pool, branch_main,  patient_minimal, Some(dentist_id),  None,                yesterday,"16:00", 30, "no_show").await;

    // ── Treatment records ─────────────────────────────────────────────────
    seed_treatment_record(
        pool, patient_full, Some(appt_completed), yesterday,
        Some("Routine cleaning completed. No issues found."),
        Some(tomorrow),
        &[(dentist_id, "Dr. Ana Cruz", "primary")],
        &[("Oral Prophylaxis", Some(tx_cleaning), 100000, &json!(["11","21"]))],
    ).await;

    seed_treatment_record(
        pool, patient_full, None, yesterday,
        Some("Root canal on #36, whitening upper arch."),
        None,
        &[
            (dentist_id,  "Dr. Ana Cruz",    "primary"),
            (dentist2_id, "Dr. Jose Garcia", "assisting"),
        ],
        &[
            ("Root Canal (Multi-rooted)", Some(tx_root_canal), 500000, &json!(["36"])),
            ("Teeth Whitening", Some(tx_whitening),  1400000, &json!([])),
        ],
    ).await;

    // ── Invoices ──────────────────────────────────────────────────────────
    seed_invoice_paid(
        pool, patient_full, Some(appt_completed),
        &[(tx_cleaning, 1, 100000)], 0, 0,
        &[(100000, "cash", yesterday)], owner_id,
    ).await;

    seed_invoice_partial(
        pool, patient_full, None,
        &[(tx_root_canal, 1, 500000), (tx_whitening, 1, 1400000)], 0, 0,
        &[(500000, "gcash", yesterday)], owner_id,
    ).await;

    seed_invoice_draft(pool, patient_minimal, &[(tx_cleaning, 2, 100000)], 0, 0).await;
    seed_invoice_overdue(pool, patient_minimal, &[(tx_root_canal, 1, 500000)], 0, 0, yesterday - chrono::Duration::days(30)).await;

    // ── Cash register ─────────────────────────────────────────────────────
    seed_cash_in_patient_payment(pool, Some(branch_main), 100000, yesterday, owner_id).await;
    seed_cash_out(pool, Some(branch_main), "emergency_purchase", 3500, Some("Emergency gloves purchase"), yesterday, staff_id).await;
    seed_cash_out(pool, Some(branch_main), "food",              1500, Some("Staff lunch"),                yesterday, staff_id).await;
    seed_cash_out(pool, Some(branch_main), "petty_cash_draw",   5000, Some("Petty cash draw"),            yesterday, admin_id).await;

    // ── Inventory ─────────────────────────────────────────────────────────
    let item_warehouse = seed_inventory_item(pool, None,               "Composite Resin (A3)", "Restorative", "4g syringe", 20, 5, 4500, Some("DentalCo")).await;
    let item_branch    = seed_inventory_item(pool, Some(branch_main),  "Dental Gloves (M)",    "PPE",         "Box of 100", 30, 10, 1250, Some("MedSupply")).await;
    seed_inventory_item(pool, Some(branch_main),  "Lidocaine Cartridges", "Anesthetics", "Box of 50",  3,  10, 3200, None).await;
    seed_inventory_item(pool, Some(branch_north), "Dental Floss (Mint)",  "Hygiene",     "Pack of 144",0,  20, 75,   None).await;

    seed_stock_adjustment(pool, item_warehouse, 20, "Initial stock count", Some(admin_id)).await;
    seed_stock_transfer(pool, item_warehouse, item_branch, "Composite Resin (A3)", "Warehouse", "Main Branch", 5, Some("Monthly restock"), Some(admin_id)).await;

    // ── HR ─────────────────────────────────────────────────────────────────
    let rate_start = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
    seed_staff_daily_rate(pool, dentist_id,  80000, rate_start, None).await;
    seed_staff_daily_rate(pool, dentist2_id, 75000, rate_start, None).await;
    seed_staff_daily_rate(pool, staff_id,    50000, rate_start, None).await;
    seed_staff_daily_rate(pool, admin_id,    60000, rate_start, None).await;

    let old_start = NaiveDate::from_ymd_opt(2023, 1, 1).unwrap();
    let old_end   = NaiveDate::from_ymd_opt(2023, 12, 31).unwrap();
    seed_staff_daily_rate(pool, dentist_id, 70000, old_start, Some(old_end)).await;

    let mon = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
    seed_attendance(pool, dentist_id,  mon,                                      "present",      None, admin_id).await;
    seed_attendance(pool, dentist_id,  mon + chrono::Duration::days(1),          "present",      None, admin_id).await;
    seed_attendance(pool, dentist_id,  mon + chrono::Duration::days(2),          "half_day",     Some("Left early — personal"), admin_id).await;
    seed_attendance(pool, staff_id,    mon,                                      "present",      None, admin_id).await;
    seed_attendance(pool, staff_id,    mon + chrono::Duration::days(1),          "absent",       Some("Sick"), admin_id).await;
    seed_attendance(pool, staff_id,    mon + chrono::Duration::days(2),          "paid_leave",   Some("Vacation"), admin_id).await;
    seed_attendance(pool, dentist2_id, mon,                                      "present",      None, admin_id).await;
    seed_attendance(pool, dentist2_id, mon + chrono::Duration::days(1),          "unpaid_leave", Some("No call"), admin_id).await;

    // ── Audit + notifications ─────────────────────────────────────────────
    seed_audit_log(pool, Some(owner_id),   Some("Maria Santos"),  "login",    "auth",    None, None, None).await;
    seed_audit_log(pool, Some(dentist_id), Some("Dr. Ana Cruz"),  "accessed", "patient", Some(&patient_full.to_string()), Some("Juan Dela Cruz"), Some("Viewed patient record")).await;
    seed_audit_log(pool, Some(admin_id),   Some("Carlos Reyes"),  "created",  "invoice", None, None, Some("Created invoice")).await;

    seed_notification(pool, dentist_id, "appointment_reminder", "Upcoming Appointment", "Juan Dela Cruz at 9:00 AM tomorrow", "blue", false).await;
    seed_notification(pool, admin_id,   "low_stock",            "Low Stock Alert",      "Lidocaine Cartridges below threshold", "red",  true).await;
    seed_notification(pool, owner_id,   "invoice_overdue",      "Overdue Invoice",      "Invoice for Maria Doe is 30 days overdue", "orange", true).await;

    SeedIds {
        branch_main,
        branch_north: Some(branch_north),
        owner_id,
        admin_id:    Some(admin_id),
        dentist_id,
        dentist2_id: Some(dentist2_id),
        staff_id:    Some(staff_id),
        patient_full,
        patient_minimal: Some(patient_minimal),
        tx_cleaning,
        tx_root_canal: Some(tx_root_canal),
        tx_whitening:  Some(tx_whitening),
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// Individual seed functions
// ═══════════════════════════════════════════════════════════════════════════════

// ── Branches ──────────────────────────────────────────────────────────────────

pub async fn seed_branch(pool: &PgPool, name: &str, address: Option<&str>, phone: Option<&str>) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO branches (id, name, address, phone) VALUES ($1, $2, $3, $4)"#,
        id, name, address, phone,
    )
    .execute(pool).await.expect("seed_branch failed");
    id
}

// ── Users ─────────────────────────────────────────────────────────────────────

pub async fn seed_user_full(
    pool: &PgPool, first: &str, last: &str, email: &str, role: &str, is_active: bool,
) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO users (id, first_name, last_name, email, password_hash, role, is_active)
           VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
        id, first, last, email, KNOWN_HASH, role, is_active,
    )
    .execute(pool).await.expect("seed_user_full failed");
    id
}

pub async fn seed_staff_profile(
    pool: &PgPool, user_id: Uuid, branch_id: Option<Uuid>,
    specialization: Option<&str>, phone: Option<&str>, years_experience: Option<i32>,
) {
    sqlx::query!(
        r#"INSERT INTO staff_profiles (user_id, branch_id, specialization, phone, years_experience)
           VALUES ($1, $2, $3, $4, $5)"#,
        user_id, branch_id, specialization, phone, years_experience,
    )
    .execute(pool).await.expect("seed_staff_profile failed");
}

// ── Patients ──────────────────────────────────────────────────────────────────

pub async fn seed_patient_full(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query_unchecked!(
        r#"INSERT INTO patients (
               id, first_name, middle_name, last_name, suffix, nickname,
               date_of_birth, gender, civil_status, religion, nationality,
               address, phone, email,
               emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
               school, company, occupation, office_phone,
               referred_by_name, referred_by_phone, status
           ) VALUES (
               $1, 'Juan', 'Bautista', 'Dela Cruz', 'Jr.', 'Johnny',
               '1985-03-15', 'male'::gender, 'married'::civil_status, 'Catholic', 'Filipino',
               '456 Mabini St, Manila', '+63 917 123 4567', 'juan@example.com',
               'Maria Dela Cruz', 'Spouse', '+63 917 765 4321',
               NULL, 'Acme Corp', 'Engineer', '+63 2 8888 9999',
               'Dr. Lim', '+63 917 000 1111', 'active'::patient_status
           )"#,
        id,
    )
    .execute(pool).await.expect("seed_patient_full failed");
    id
}

pub async fn seed_patient_minimal(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query_unchecked!(
        r#"INSERT INTO patients (id, first_name, last_name, date_of_birth, gender)
           VALUES ($1, 'Maria', 'Doe', '1990-06-20', 'female'::gender)"#, id,
    )
    .execute(pool).await.expect("seed_patient_minimal failed");
    id
}

pub async fn seed_patient_inactive(pool: &PgPool) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query_unchecked!(
        r#"INSERT INTO patients (id, first_name, last_name, date_of_birth, gender, status)
           VALUES ($1, 'Archived', 'Patient', '1975-01-10', 'male'::gender, 'archived'::patient_status)"#, id,
    )
    .execute(pool).await.expect("seed_patient_inactive failed");
    id
}

// ── Medical / dental / chart ──────────────────────────────────────────────────

pub async fn seed_medical_history(pool: &PgPool, patient_id: Uuid) {
    let conditions = json!(["diabetes", "high_blood_pressure", "asthma"]);
    let missing_fields = json!([]);
    sqlx::query!(
        r#"INSERT INTO patient_medical_history (
               patient_id,
               physician_name, physician_specialty, physician_address, physician_contact,
               in_good_health, health_condition,
               under_medical_treatment, treatment_condition,
               has_serious_illness, illness_details,
               has_been_hospitalized, hospitalization_details,
               taking_medications, medications_list,
               uses_tobacco, uses_drugs_alcohol,
               allergic_local_anesthetic, allergic_penicillin, allergic_antibiotics,
               allergic_sulfa_drugs, allergic_aspirin, allergic_latex, allergies_other,
               bleeding_time, blood_type, blood_pressure,
               is_pregnant, is_nursing, on_birth_control,
               conditions, conditions_other,
               signature_data,
               completion_status, missing_fields
           ) VALUES (
               $1,
               'Dr. Elena Ramos', 'Internal Medicine', '789 Taft Ave, Manila', '+63 2 5555 1234',
               false, 'Controlled diabetes',
               true, 'Metformin for Type 2 diabetes',
               false, NULL,
               true, 'Appendectomy 2018',
               true, 'Metformin 500mg twice daily, Losartan 50mg daily',
               false, false,
               false, false, true,
               false, false, false, 'Shellfish allergy',
               '3 minutes', 'O+', '130/85',
               false, false, false,
               $2, NULL,
               'data:image/png;base64,seed-placeholder',
               'complete', $3
           )"#,
        patient_id, conditions, missing_fields,
    )
    .execute(pool).await.expect("seed_medical_history failed");
}

pub async fn seed_dental_history(pool: &PgPool, patient_id: Uuid) {
    let habits = json!(["teeth_grinding", "nail_biting"]);
    sqlx::query_unchecked!(
        r#"INSERT INTO patient_dental_history (
               patient_id, previous_dentist, last_visit,
               consultation_reason, toothpaste_brand, brushing_frequency,
               received_fluorides, first_dental_visit, had_bad_experience,
               difficulty_brushing_child, family_member_tooth_decay,
               dental_visit_frequency, snacking_frequency,
               meals_snacks_consist_of, habits, remarks
           ) VALUES (
               $1, 'Dr. Santos', '2024-01-15',
               'Routine checkup', 'Colgate Total', 'Twice daily',
               true, false, false, false, true,
               'regular'::dental_visit_frequency, 'one_to_two_times'::snacking_frequency,
               'Rice, vegetables, occasional sweets', $2,
               'Patient is cooperative. Mild bruxism noted.'
           )"#,
        patient_id, habits,
    )
    .execute(pool).await.expect("seed_dental_history failed");
}

pub async fn seed_dental_chart(pool: &PgPool, patient_id: Uuid) {
    let chart = json!({
        "11": { "O": null, "M": null, "D": "caries", "B": null, "L": null },
        "16": { "O": "restored", "M": null, "D": null, "B": null, "L": null },
        "26": { "O": "crown", "M": null, "D": null, "B": null, "L": null },
        "36": { "O": null, "M": "caries", "D": "caries", "B": null, "L": null },
        "46": { "O": "rct", "M": "restored", "D": null, "B": null, "L": null },
        "18": { "O": "missing", "M": "missing", "D": "missing", "B": "missing", "L": "missing" },
    });
    sqlx::query!(
        r#"INSERT INTO patient_dental_chart (patient_id, chart_data, notes)
           VALUES ($1, $2, 'Caries on #11D and #36 MOD. Crown on #26. RCT+restoration on #46. #18 extracted.')"#,
        patient_id, chart,
    )
    .execute(pool).await.expect("seed_dental_chart failed");
}

// ── Consent ───────────────────────────────────────────────────────────────────

pub async fn seed_consent_signatures(pool: &PgPool, patient_id: Uuid) {
    let template_id = Uuid::parse_str(TEMPLATE_V1).unwrap();
    let statements = sqlx::query!(
        "SELECT id, requires_initials, is_closing, body FROM consent_statements WHERE template_id = $1 ORDER BY sort_order",
        template_id,
    )
    .fetch_all(pool).await.expect("fetch consent_statements failed");

    for stmt in &statements {
        let initials = if stmt.requires_initials { Some("JDC") } else { None };
        let sig_data = if stmt.is_closing {
            Some("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
        } else { None };

        sqlx::query!(
            r#"INSERT INTO patient_consent_signatures
               (id, patient_id, statement_id, template_id, template_version, statement_body, initials_text, signature_data, signer_role)
               VALUES ($1, $2, $3, $4, '1.0', $5, $6, $7, 'patient')"#,
            Uuid::new_v4(), patient_id, stmt.id, template_id, stmt.body, initials, sig_data,
        )
        .execute(pool).await.expect("seed patient consent signature failed");

        if stmt.is_closing {
            sqlx::query!(
                r#"INSERT INTO patient_consent_signatures
                   (id, patient_id, statement_id, template_id, template_version, statement_body, initials_text, signature_data, signer_role)
                   VALUES ($1, $2, $3, $4, '1.0', $5, NULL, $6, 'dentist')"#,
                Uuid::new_v4(), patient_id, stmt.id, template_id, stmt.body,
                "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==",
            )
            .execute(pool).await.expect("seed dentist consent signature failed");
        }
    }
}

// ── Treatments ────────────────────────────────────────────────────────────────

pub async fn seed_treatment_full(pool: &PgPool, name: &str, category: &str, duration_minutes: i32, base_price_cents: i64) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO treatments (id, name, category, duration_minutes, base_price_cents) VALUES ($1, $2, $3, $4, $5)"#,
        id, name, category, duration_minutes, base_price_cents,
    )
    .execute(pool).await.expect("seed_treatment_full failed");
    id
}

pub async fn fetch_treatment_by_name(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar!("SELECT id FROM treatments WHERE name = $1", name)
        .fetch_one(pool).await
        .unwrap_or_else(|_| panic!("treatment '{}' not found", name))
}

// ── Appointments ──────────────────────────────────────────────────────────────

pub async fn seed_appointment(
    pool: &PgPool, branch_id: Uuid, patient_id: Uuid, dentist_id: Option<Uuid>,
    treatment_id: Option<Uuid>, date: NaiveDate, start_time: &str, duration_minutes: i32, status: &str,
) -> Uuid {
    let id = Uuid::new_v4();
    let time = chrono::NaiveTime::parse_from_str(start_time, "%H:%M").expect("invalid start_time");
    sqlx::query_unchecked!(
        r#"INSERT INTO appointments (id, branch_id, patient_id, dentist_id, treatment_id, date, start_time, duration_minutes, status)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::appointment_status)"#,
        id, branch_id, patient_id, dentist_id, treatment_id, date, time, duration_minutes, status,
    )
    .execute(pool).await.expect("seed_appointment failed");
    id
}

// ── Treatment records ─────────────────────────────────────────────────────────

pub async fn seed_treatment_record(
    pool: &PgPool, patient_id: Uuid, appointment_id: Option<Uuid>, date: NaiveDate,
    notes: Option<&str>, next_appt: Option<NaiveDate>,
    dentists: &[(Uuid, &str, &str)],
    lines: &[(&str, Option<Uuid>, i64, &serde_json::Value)],
) -> Uuid {
    let id = Uuid::new_v4();
    let mut tx = pool.begin().await.expect("begin tx failed");

    sqlx::query!(
        r#"INSERT INTO treatment_records (id, patient_id, appointment_id, date, procedure_notes, next_appointment_date)
           VALUES ($1, $2, $3, $4, $5, $6)"#,
        id, patient_id, appointment_id, date, notes, next_appt,
    )
    .execute(&mut *tx).await.expect("insert treatment_record failed");

    for (user_id, name, role) in dentists {
        sqlx::query!(
            r#"INSERT INTO treatment_record_staff (record_id, user_id, staff_name, role) VALUES ($1, $2, $3, $4)"#,
            id, *user_id, *name, *role,
        )
        .execute(&mut *tx).await.expect("insert treatment_record_staff failed");
    }

    for (i, (proc_name, treatment_id, amount, teeth)) in lines.iter().enumerate() {
        sqlx::query!(
            r#"INSERT INTO treatment_record_lines
               (id, record_id, tooth_numbers, treatment_id, procedure_name, amount_charged_cents, sort_order, lab_fee_cents, quantity)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
            Uuid::new_v4(), id, *teeth, *treatment_id, *proc_name, *amount, i as i32,
            None::<i64>, 1_i32,
        )
        .execute(&mut *tx).await.expect("insert treatment_record_line failed");
    }

    tx.commit().await.expect("commit treatment_record tx failed");
    id
}

// ── Invoices ──────────────────────────────────────────────────────────────────

pub async fn insert_invoice(
    pool: &PgPool, patient_id: Uuid, appointment_id: Option<Uuid>,
    lines: &[(Uuid, i32, i64)], discount_cents: i64, tax_cents: i64,
    status: &str, due_date: Option<NaiveDate>,
) -> Uuid {
    let id = Uuid::new_v4();
    let subtotal: i64 = lines.iter().map(|(_, q, p)| (*q as i64) * p).sum();
    let total = subtotal - discount_cents + tax_cents;
    let mut tx = pool.begin().await.expect("begin tx failed");

    sqlx::query_unchecked!(
        r#"INSERT INTO invoices
           (id, invoice_number, patient_id, appointment_id, subtotal_cents, discount_cents, tax_cents, total_cents, status, due_date)
           VALUES ($1, 'INV-' || LPAD(nextval('invoice_number_seq')::text, 6, '0'), $2, $3, $4, $5, $6, $7, $8::invoice_status, $9)"#,
        id, patient_id, appointment_id, subtotal, discount_cents, tax_cents, total, status, due_date,
    )
    .execute(&mut *tx).await.expect("insert invoice failed");

    for (treatment_id, qty, unit_price) in lines {
        let line_total = (*qty as i64) * unit_price;
        sqlx::query!(
            r#"INSERT INTO invoice_lines (id, invoice_id, treatment_id, quantity, unit_price_cents, line_total_cents)
               VALUES ($1, $2, $3, $4, $5, $6)"#,
            Uuid::new_v4(), id, *treatment_id, *qty, *unit_price, line_total,
        )
        .execute(&mut *tx).await.expect("insert invoice_line failed");
    }

    tx.commit().await.expect("commit invoice tx failed");
    id
}

pub async fn seed_invoice_payment(pool: &PgPool, invoice_id: Uuid, amount_cents: i64, method: &str, date: NaiveDate, created_by: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO invoice_payments (id, invoice_id, amount_cents, payment_date, payment_method, created_by)
           VALUES ($1, $2, $3, $4, $5, $6)"#,
        id, invoice_id, amount_cents, date, method, created_by,
    )
    .execute(pool).await.expect("seed_invoice_payment failed");
    id
}

pub async fn seed_invoice_paid(
    pool: &PgPool, patient_id: Uuid, appointment_id: Option<Uuid>,
    lines: &[(Uuid, i32, i64)], discount_cents: i64, tax_cents: i64,
    payments: &[(i64, &str, NaiveDate)], created_by: Uuid,
) -> Uuid {
    let id = insert_invoice(pool, patient_id, appointment_id, lines, discount_cents, tax_cents, "paid", None).await;
    for (amount, method, date) in payments {
        seed_invoice_payment(pool, id, *amount, method, *date, created_by).await;
    }
    sqlx::query!("UPDATE invoices SET paid_at = NOW() WHERE id = $1", id)
        .execute(pool).await.expect("mark invoice paid failed");
    id
}

pub async fn seed_invoice_partial(
    pool: &PgPool, patient_id: Uuid, appointment_id: Option<Uuid>,
    lines: &[(Uuid, i32, i64)], discount_cents: i64, tax_cents: i64,
    payments: &[(i64, &str, NaiveDate)], created_by: Uuid,
) -> Uuid {
    let id = insert_invoice(pool, patient_id, appointment_id, lines, discount_cents, tax_cents, "pending", None).await;
    for (amount, method, date) in payments {
        seed_invoice_payment(pool, id, *amount, method, *date, created_by).await;
    }
    id
}

pub async fn seed_invoice_draft(pool: &PgPool, patient_id: Uuid, lines: &[(Uuid, i32, i64)], discount_cents: i64, tax_cents: i64) -> Uuid {
    insert_invoice(pool, patient_id, None, lines, discount_cents, tax_cents, "draft", None).await
}

pub async fn seed_invoice_overdue(pool: &PgPool, patient_id: Uuid, lines: &[(Uuid, i32, i64)], discount_cents: i64, tax_cents: i64, due_date: NaiveDate) -> Uuid {
    insert_invoice(pool, patient_id, None, lines, discount_cents, tax_cents, "overdue", Some(due_date)).await
}

// ── Cash register ─────────────────────────────────────────────────────────────

pub async fn seed_cash_in_patient_payment(pool: &PgPool, branch_id: Option<Uuid>, amount_cents: i64, date: NaiveDate, recorded_by: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query_unchecked!(
        r#"INSERT INTO cash_register_entries (id, branch_id, entry_type, category, amount_cents, description, reference_type, source, date, recorded_by)
           VALUES ($1, $2, 'cash_in'::cash_entry_type, 'patient_payment'::cash_entry_category, $3, 'Cash payment received', 'manual', 'manual', $4, $5)"#,
        id, branch_id, amount_cents, date, recorded_by,
    )
    .execute(pool).await.expect("seed_cash_in failed");
    id
}

pub async fn seed_cash_out(pool: &PgPool, branch_id: Option<Uuid>, category: &str, amount_cents: i64, description: Option<&str>, date: NaiveDate, recorded_by: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query_unchecked!(
        r#"INSERT INTO cash_register_entries (id, branch_id, entry_type, category, amount_cents, description, reference_type, source, date, recorded_by)
           VALUES ($1, $2, 'cash_out'::cash_entry_type, $3::cash_entry_category, $4, $5, 'manual', 'manual', $6, $7)"#,
        id, branch_id, category, amount_cents, description, date, recorded_by,
    )
    .execute(pool).await.expect("seed_cash_out failed");
    id
}

// ── Inventory ─────────────────────────────────────────────────────────────────

pub async fn seed_inventory_item(
    pool: &PgPool, branch_id: Option<Uuid>, name: &str, category: &str, unit: &str,
    stock_quantity: i32, min_stock_quantity: i32, unit_cost_cents: i64, supplier: Option<&str>,
) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query!(
        r#"INSERT INTO inventory_items (id, branch_id, name, category, unit, stock_quantity, min_stock_quantity, unit_cost_cents, supplier)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
        id, branch_id, name, category, unit, stock_quantity, min_stock_quantity, unit_cost_cents, supplier,
    )
    .execute(pool).await.expect("seed_inventory_item failed");
    id
}

pub async fn seed_stock_adjustment(pool: &PgPool, item_id: Uuid, delta: i32, reason: &str, adjusted_by: Option<Uuid>) {
    sqlx::query!(
        r#"INSERT INTO stock_adjustments (id, item_id, delta, reason, adjusted_by) VALUES ($1, $2, $3, $4, $5)"#,
        Uuid::new_v4(), item_id, delta, reason, adjusted_by,
    )
    .execute(pool).await.expect("seed_stock_adjustment failed");
}

pub async fn seed_stock_transfer(
    pool: &PgPool, from_item_id: Uuid, to_item_id: Uuid, item_name: &str,
    from_location: &str, to_location: &str, quantity: i32, notes: Option<&str>, transferred_by: Option<Uuid>,
) {
    sqlx::query!(
        r#"INSERT INTO stock_transfers (id, from_item_id, to_item_id, item_name, from_location_name, to_location_name, quantity, notes, transferred_by)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
        Uuid::new_v4(), from_item_id, to_item_id, item_name, from_location, to_location, quantity, notes, transferred_by,
    )
    .execute(pool).await.expect("seed_stock_transfer failed");
}

// ── HR ────────────────────────────────────────────────────────────────────────

pub async fn seed_staff_daily_rate(pool: &PgPool, user_id: Uuid, daily_rate_cents: i64, effective_from: NaiveDate, effective_to: Option<NaiveDate>) {
    sqlx::query!(
        r#"INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from, effective_to) VALUES ($1, $2, $3, $4, $5)"#,
        Uuid::new_v4(), user_id, daily_rate_cents, effective_from, effective_to,
    )
    .execute(pool).await.expect("seed_staff_daily_rate failed");
}

pub async fn seed_attendance(pool: &PgPool, user_id: Uuid, date: NaiveDate, status: &str, notes: Option<&str>, created_by: Uuid) {
    sqlx::query_unchecked!(
        r#"INSERT INTO attendance_logs (id, user_id, date, status, notes, created_by)
           VALUES ($1, $2, $3, $4::attendance_status, $5, $6)"#,
        Uuid::new_v4(), user_id, date, status, notes, created_by,
    )
    .execute(pool).await.expect("seed_attendance failed");
}

// ── Audit / notifications ─────────────────────────────────────────────────────

pub async fn seed_audit_log(
    pool: &PgPool, user_id: Option<Uuid>, user_name: Option<&str>, action: &str,
    resource_type: &str, resource_id: Option<&str>, resource_name: Option<&str>, details: Option<&str>,
) {
    sqlx::query_unchecked!(
        r#"INSERT INTO audit_logs (id, user_id, user_name, action, resource_type, resource_id, resource_name, details)
           VALUES ($1, $2, $3, $4::audit_action, $5, $6, $7, $8)"#,
        Uuid::new_v4(), user_id, user_name, action, resource_type, resource_id, resource_name, details,
    )
    .execute(pool).await.expect("seed_audit_log failed");
}

pub async fn seed_notification(pool: &PgPool, user_id: Uuid, ntype: &str, title: &str, body: &str, color: &str, is_urgent: bool) {
    sqlx::query_unchecked!(
        r#"INSERT INTO notifications (id, user_id, type, title, body, color, is_urgent)
           VALUES ($1, $2, $3::notification_type, $4, $5, $6, $7)"#,
        Uuid::new_v4(), user_id, ntype, title, body, color, is_urgent,
    )
    .execute(pool).await.expect("seed_notification failed");
}

pub async fn seed_login_attempt(pool: &PgPool, email: &str, ip: Option<&str>, succeeded: bool) {
    sqlx::query!(
        r#"INSERT INTO login_attempts (id, email, ip_address, succeeded) VALUES ($1, $2, $3, $4)"#,
        Uuid::new_v4(), email, ip, succeeded,
    )
    .execute(pool).await.expect("seed_login_attempt failed");
}

// ── Reset ─────────────────────────────────────────────────────────────────────

/// Truncate all user-data tables, preserving migration bootstrap data.
/// Uses RESTART IDENTITY to reset sequences (invoice_number_seq).
pub async fn reset_all(pool: &PgPool) {
    sqlx::query!(
        r#"TRUNCATE
            notifications, audit_logs, login_attempts,
            attendance_logs, staff_daily_rates,
            cash_register_entries,
            stock_transfers, stock_adjustments, inventory_items,
            invoice_payments, invoice_lines, invoices,
            treatment_record_staff, treatment_record_lines, treatment_records,
            appointments,
            patient_consent_signatures,
            patient_dental_chart, patient_dental_history, patient_medical_history,
            patients,
            staff_profiles, users,
            treatments
           RESTART IDENTITY CASCADE"#,
    )
    .execute(pool)
    .await
    .expect("reset_all TRUNCATE failed");
}
