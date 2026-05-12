-- Migration: 0001_initial_schema
-- Description: Full schema + minimal bootstrap data for the dental clinic system.
--
-- Bootstrap data policy:
--   Only rows that the application requires to start without runtime errors
--   or that represent immutable reference/legal data are included here.
--   Clinic-specific catalogue data (treatments, inventory, staff) is entered
--   via the admin UI or a separate provisioning script.
--
-- Run with: ./migrate.sh

-- ── Extensions ───────────────────────────────────────────────────────────────

CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- ── Enum types ────────────────────────────────────────────────────────────────

CREATE TYPE patient_status     AS ENUM ('active', 'inactive', 'archived', 'merged');
CREATE TYPE gender              AS ENUM ('male', 'female', 'other');
CREATE TYPE civil_status        AS ENUM ('single', 'married', 'widowed', 'separated', 'divorced', 'annulled');
CREATE TYPE dental_visit_frequency AS ENUM ('none', 'irregular', 'regular');
CREATE TYPE snacking_frequency     AS ENUM ('one_to_two_times', 'more_than_three_times', 'meal_time');
CREATE TYPE appointment_status  AS ENUM ('pending', 'confirmed', 'completed', 'cancelled', 'no_show');
CREATE TYPE patient_resolution_status AS ENUM ('unresolved', 'linked', 'new_patient');
CREATE TYPE insurance_coverage  AS ENUM ('fully_covered', 'partially_covered', 'not_covered');
CREATE TYPE invoice_status      AS ENUM ('draft', 'pending', 'paid', 'overdue', 'cancelled');
CREATE TYPE stock_status        AS ENUM ('in_stock', 'low_stock', 'out_of_stock');
CREATE TYPE notification_type   AS ENUM ('appointment_reminder', 'low_stock', 'invoice_overdue', 'general');

-- ── DPA (RA 10173) enum types ─────────────────────────────────────────────────

CREATE TYPE dpa_lawful_basis AS ENUM (
    'consent', 'contract', 'legal_obligation',
    'vital_interest', 'public_authority', 'legitimate_interest'
);

CREATE TYPE dpa_consent_status AS ENUM (
    'granted', 'withdrawn', 'expired', 'not_applicable'
);

CREATE TYPE dpa_request_type AS ENUM (
    'access', 'correction', 'erasure', 'blocking', 'objection', 'portability'
);

CREATE TYPE dpa_request_status AS ENUM (
    'submitted', 'identity_verification_required', 'in_review',
    'approved', 'rejected', 'fulfilled', 'cancelled'
);

CREATE TYPE dpa_breach_risk_level AS ENUM ('low', 'medium', 'high', 'critical');

CREATE TYPE dpa_breach_status AS ENUM (
    'detected', 'investigating', 'contained',
    'npc_notified', 'subjects_notified', 'resolved', 'closed'
);

-- HIPAA §164.312(b): 'accessed' captures PHI read events in addition to writes.
-- DPA (RA 10173): consent_granted/withdrawn, data_exported, breach_reported, dsr_submitted/fulfilled.
CREATE TYPE audit_action AS ENUM (
    'created', 'updated', 'deleted',
    'login', 'logout',
    'password_changed', 'invited',
    'invite_accepted', 'invite_resent', 'invite_revoked',
    'accessed',
    'consent_granted', 'consent_withdrawn',
    'data_exported', 'breach_reported',
    'dsr_submitted', 'dsr_fulfilled'
);

-- ── updated_at trigger ────────────────────────────────────────────────────────

CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- ── Clinic settings ───────────────────────────────────────────────────────────
-- Single-row table (id = 1) for global clinic identity.
-- Branch-specific details (address, phone) live in the branches table.

CREATE TABLE clinic_settings (
    id                    INT         PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    name                  TEXT        NOT NULL DEFAULT 'My Dental Clinic',
    email                 TEXT,
    phone                 TEXT,
    website               TEXT,
    about                 TEXT,
    -- Appointment slot generation interval in minutes (15, 30, or 60)
    appointment_interval_minutes INT NOT NULL DEFAULT 30 CHECK (appointment_interval_minutes IN (15, 30, 60)),
    -- DPA: NPC registration (NPC Circular 17-01)
    npc_registration_number TEXT,
    npc_registration_date   DATE,
    dpo_name                TEXT,
    dpo_email               TEXT,
    -- Age below which guardian consent is required (default 18)
    minor_consent_age       INT NOT NULL DEFAULT 18,
    -- HIPAA: configurable audit log retention (minimum 6 years = 2190 days)
    audit_retention_days  INT         NOT NULL DEFAULT 2190,
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_clinic_settings_updated_at
    BEFORE UPDATE ON clinic_settings
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Clinic hours ──────────────────────────────────────────────────────────────
-- One row per day of the week (0=Sunday … 6=Saturday).

CREATE TABLE clinic_hours (
    day_of_week  SMALLINT    PRIMARY KEY CHECK (day_of_week BETWEEN 0 AND 6),
    is_open      BOOLEAN     NOT NULL DEFAULT FALSE,
    open_time    TIME,
    close_time   TIME,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_clinic_hours_updated_at
    BEFORE UPDATE ON clinic_hours
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Branches ──────────────────────────────────────────────────────────────────
-- Each physical clinic location. Appointments, staff, and inventory
-- can be scoped to a branch.

CREATE TABLE branches (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    name       TEXT        NOT NULL,
    address    TEXT,
    phone      TEXT,
    email      TEXT,
    is_active  BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_branches_active ON branches (is_active);

CREATE TRIGGER trg_branches_updated_at
    BEFORE UPDATE ON branches
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Users ─────────────────────────────────────────────────────────────────────

CREATE TABLE users (
    id                   UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    first_name           TEXT        NOT NULL,
    last_name            TEXT        NOT NULL,
    email                TEXT        NOT NULL UNIQUE,
    password_hash        TEXT        NOT NULL,
    role                 TEXT        NOT NULL DEFAULT 'staff', -- 'owner' | 'admin' | 'dentist' | 'staff'
    is_active            BOOLEAN     NOT NULL DEFAULT TRUE,
    invite_token_hash    TEXT,
    invite_expires_at    TIMESTAMPTZ,
    invite_accepted_at   TIMESTAMPTZ,
    invited_by_user_id   UUID        REFERENCES users (id),
    must_change_password BOOLEAN     NOT NULL DEFAULT FALSE,
    avatar_key           TEXT,
    -- Password reset: SHA-256 hash of the reset token (raw token never stored)
    reset_token_hash       TEXT,
    reset_token_expires_at TIMESTAMPTZ,
    -- DPA: Data Protection Officer designation (RA 10173 §21)
    is_dpo               BOOLEAN     NOT NULL DEFAULT FALSE,
    -- HIPAA: session invalidation — any JWT issued before this timestamp is rejected
    password_changed_at  TIMESTAMPTZ,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_users_email        ON users (email);
CREATE INDEX idx_users_role         ON users (role);
CREATE INDEX idx_users_active       ON users (is_active);
CREATE INDEX idx_users_fullname     ON users (LOWER(first_name || ' ' || last_name));
CREATE UNIQUE INDEX idx_users_invite_token_hash
    ON users (invite_token_hash) WHERE invite_token_hash IS NOT NULL;
CREATE UNIQUE INDEX idx_users_reset_token_hash
    ON users (reset_token_hash) WHERE reset_token_hash IS NOT NULL;

CREATE TRIGGER trg_users_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Failed login attempts ─────────────────────────────────────────────────────
-- HIPAA: rate limiting — tracks failed attempts per email within a rolling window.
-- The application enforces LOGIN_MAX_ATTEMPTS within LOGIN_WINDOW_SECS.

CREATE TABLE login_attempts (
    id         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    email      TEXT        NOT NULL,
    ip_address TEXT,
    succeeded  BOOLEAN     NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_login_attempts_email   ON login_attempts (email, created_at DESC);
CREATE INDEX idx_login_attempts_created ON login_attempts (created_at DESC);

-- ── Audit log ─────────────────────────────────────────────────────────────────
-- HIPAA §164.312(b): records all access and write operations.
-- DPA (RA 10173) / NPC Circular 2016-01: source IP and user agent for breach investigation.
-- Retention: minimum 5 years (DPA prescriptive period), enforced by purgeOldAuditLogs mutation.

CREATE TABLE audit_logs (
    id            UUID         PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id       UUID         REFERENCES users (id) ON DELETE SET NULL,
    user_name     TEXT,        -- denormalized: survives user deletion
    action        audit_action NOT NULL,
    resource_type TEXT         NOT NULL,
    resource_id   TEXT,
    resource_name TEXT,
    details       TEXT,
    -- Links multiple audit entries from a single multi-step operation
    correlation_id UUID,
    -- DPA (RA 10173) / NPC Circular 2016-01: source identification
    ip_address    TEXT,
    user_agent    TEXT,
    created_at    TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_user     ON audit_logs (user_id);
CREATE INDEX idx_audit_action   ON audit_logs (action);
CREATE INDEX idx_audit_resource ON audit_logs (resource_type);
CREATE INDEX idx_audit_created  ON audit_logs (created_at DESC);
CREATE INDEX idx_audit_correlation ON audit_logs (correlation_id)
  WHERE correlation_id IS NOT NULL;

-- ── Notifications ─────────────────────────────────────────────────────────────
-- Per-user in-app notifications. Generated by the system on key events.

CREATE TABLE notifications (
    id         UUID              PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID              REFERENCES users (id) ON DELETE CASCADE,
    type       notification_type NOT NULL DEFAULT 'general',
    title      TEXT              NOT NULL,
    body       TEXT              NOT NULL,
    color      TEXT              NOT NULL DEFAULT 'blue',  -- Tabler color name
    is_urgent  BOOLEAN           NOT NULL DEFAULT FALSE,
    is_read    BOOLEAN           NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ       NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_notifications_user    ON notifications (user_id, is_read);
CREATE INDEX idx_notifications_created ON notifications (created_at DESC);

-- ── Staff profiles ────────────────────────────────────────────────────────────
-- branch_id: the branch this staff member is primarily assigned to.
-- NULL means they float across all branches.

CREATE TABLE staff_profiles (
    user_id          UUID        PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    branch_id        UUID        REFERENCES branches (id) ON DELETE SET NULL,
    specialization   TEXT,
    phone            TEXT,
    bio              TEXT,
    years_experience INT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_staff_profiles_branch ON staff_profiles (branch_id);

CREATE TRIGGER trg_staff_profiles_updated_at
    BEFORE UPDATE ON staff_profiles
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Patients ──────────────────────────────────────────────────────────────────

CREATE TABLE patients (
    id                      UUID           PRIMARY KEY DEFAULT gen_random_uuid(),

    -- ── Personal information (required) ──────────────────────────────────────
    first_name              TEXT           NOT NULL,
    middle_name             TEXT,
    last_name               TEXT           NOT NULL,
    suffix                  TEXT,
    nickname                TEXT,
    date_of_birth           DATE        NOT NULL,
    gender                  gender      NOT NULL,
    civil_status            civil_status,
    religion                TEXT,
    nationality             TEXT,

    -- ── Contact (recommended) ────────────────────────────────────────────────────
    address                 TEXT,
    phone                   TEXT,
    email                   TEXT,

    -- ── Emergency contact (recommended) ──────────────────────────────────────
    emergency_contact_name        TEXT,
    emergency_contact_relationship TEXT,
    emergency_contact_phone       TEXT,

    -- ── Others (optional) ─────────────────────────────────────────────────────
    school                  TEXT,
    company                 TEXT,
    occupation              TEXT,
    office_phone            TEXT,

    -- ── Referral (optional) ───────────────────────────────────────────────────
    referred_by_name        TEXT,
    referred_by_phone       TEXT,

    -- ── Photo ─────────────────────────────────────────────────────────────────
    -- S3 object key for the patient's photo. Stored in the patient-files bucket
    -- under patient-avatars/{patient_id}/{uuid}.{ext}. Protected — presigned only.
    photo_key               TEXT,

    -- ── Status ────────────────────────────────────────────────────────────────
    status                  patient_status NOT NULL DEFAULT 'active',

    -- ── Duplicate detection ───────────────────────────────────────────────────
    record_status           TEXT           NOT NULL DEFAULT 'active',
    suspected_duplicate     BOOLEAN        NOT NULL DEFAULT FALSE,
    merged_into_patient_id  UUID           REFERENCES patients (id),
    merged_at               TIMESTAMPTZ,
    merged_by               UUID           REFERENCES users (id) ON DELETE SET NULL,
    normalized_first_name   TEXT,
    normalized_middle_name  TEXT,
    normalized_last_name    TEXT,

    created_at              TIMESTAMPTZ    NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ    NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_patients_status ON patients (status);
CREATE INDEX idx_patients_name   ON patients (last_name, first_name);
CREATE INDEX idx_patients_email  ON patients (email);
CREATE INDEX idx_patients_phone  ON patients (phone);
CREATE INDEX idx_patients_fullname ON patients (LOWER(first_name || ' ' || last_name));
CREATE INDEX idx_patients_suspected_duplicate ON patients (suspected_duplicate) WHERE suspected_duplicate = TRUE;
CREATE INDEX idx_patients_merged_into ON patients (merged_into_patient_id) WHERE merged_into_patient_id IS NOT NULL;
CREATE INDEX idx_patients_dup_name_dob ON patients (normalized_last_name, normalized_first_name, normalized_middle_name, date_of_birth) WHERE status != 'archived' AND status != 'merged';
CREATE INDEX idx_patients_dup_dob_last ON patients (date_of_birth, normalized_last_name) WHERE status != 'archived' AND status != 'merged';
CREATE INDEX idx_patients_dup_email ON patients (LOWER(email)) WHERE email IS NOT NULL AND status != 'archived' AND status != 'merged';
CREATE INDEX idx_patients_dup_phone ON patients (REPLACE(COALESCE(phone, ''), ' ', '')) WHERE phone IS NOT NULL AND status != 'archived' AND status != 'merged';

CREATE TRIGGER trg_patients_updated_at
    BEFORE UPDATE ON patients
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Patient duplicate detection ───────────────────────────────────────────────

CREATE TYPE duplicate_candidate_status AS ENUM (
    'pending',
    'confirmed_duplicate',
    'not_duplicate',
    'merged',
    'ignored'
);

CREATE TABLE patient_duplicate_candidates (
    id                 UUID                       PRIMARY KEY DEFAULT gen_random_uuid(),
    source_patient_id  UUID                       NOT NULL REFERENCES patients (id),
    matched_patient_id UUID                       NOT NULL REFERENCES patients (id),
    confidence_score   DECIMAL(5,2)               NOT NULL DEFAULT 0,
    match_reason       TEXT,
    status             duplicate_candidate_status  NOT NULL DEFAULT 'pending',
    reviewed_by        UUID                       REFERENCES users (id) ON DELETE SET NULL,
    reviewed_at        TIMESTAMPTZ,
    created_at         TIMESTAMPTZ                NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ                NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_different_patients CHECK (source_patient_id != matched_patient_id)
);

CREATE INDEX idx_dup_candidates_source ON patient_duplicate_candidates (source_patient_id);
CREATE INDEX idx_dup_candidates_matched ON patient_duplicate_candidates (matched_patient_id);
CREATE INDEX idx_dup_candidates_status ON patient_duplicate_candidates (status) WHERE status = 'pending';
CREATE UNIQUE INDEX idx_dup_candidates_pair
    ON patient_duplicate_candidates (LEAST(source_patient_id, matched_patient_id), GREATEST(source_patient_id, matched_patient_id))
    WHERE status = 'pending';

CREATE TRIGGER trg_dup_candidates_updated_at
    BEFORE UPDATE ON patient_duplicate_candidates
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE patient_duplicate_exclusions (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id_low  UUID        NOT NULL REFERENCES patients (id),
    patient_id_high UUID        NOT NULL REFERENCES patients (id),
    reason          TEXT,
    created_by      UUID        NOT NULL REFERENCES users (id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_exclusion_order CHECK (patient_id_low < patient_id_high)
);

CREATE UNIQUE INDEX idx_dup_exclusions_pair ON patient_duplicate_exclusions (patient_id_low, patient_id_high);

CREATE TABLE patient_merge_history (
    id                    UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    source_patient_id     UUID        NOT NULL REFERENCES patients (id),
    target_patient_id     UUID        NOT NULL REFERENCES patients (id),
    merged_by             UUID        NOT NULL REFERENCES users (id),
    merged_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    merge_reason          TEXT,
    snapshot_before_merge JSONB       NOT NULL DEFAULT '{}',
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_merge_history_source ON patient_merge_history (source_patient_id);
CREATE INDEX idx_merge_history_target ON patient_merge_history (target_patient_id);

-- ── Patient medical history ───────────────────────────────────────────────────
-- 1:1 with patients. Separate table because:
--   - Medical data is more sensitive than identity data (stricter access later)
--   - Entire section can be absent (no row = not yet collected)
--   - Independently auditable and extensible
-- HIPAA: this table contains PHI — all access is audit-logged.

CREATE TABLE patient_medical_history (
    patient_id                UUID        PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,

    -- ── Physician ────────────────────────────────────────────────────────────
    physician_name            TEXT,
    physician_specialty       TEXT,
    physician_address         TEXT,
    physician_contact         TEXT,

    -- ── General health ───────────────────────────────────────────────────────
    -- Questions 1–7: nullable to support incomplete imports/seeder data.
    -- NULL = unknown/not provided; FALSE = explicitly answered "No".
    in_good_health            BOOLEAN,
    health_condition          TEXT,        -- if not in good health, what condition
    under_medical_treatment   BOOLEAN,
    treatment_condition       TEXT,        -- if yes, what condition being treated
    has_serious_illness       BOOLEAN,
    illness_details           TEXT,        -- illness or operation details
    has_been_hospitalized     BOOLEAN,
    hospitalization_details   TEXT,        -- when and why
    taking_medications        BOOLEAN,
    medications_list          TEXT,

    -- ── Lifestyle ────────────────────────────────────────────────────────────
    uses_tobacco              BOOLEAN,
    uses_drugs_alcohol        BOOLEAN,

    -- ── Allergies ────────────────────────────────────────────────────────────
    allergic_local_anesthetic BOOLEAN,
    allergic_penicillin       BOOLEAN,
    allergic_antibiotics      BOOLEAN,
    allergic_sulfa_drugs      BOOLEAN,
    allergic_aspirin          BOOLEAN,
    allergic_latex            BOOLEAN,
    allergies_other           TEXT,

    -- ── Vitals ───────────────────────────────────────────────────────────────
    bleeding_time             TEXT,
    blood_type                TEXT,
    blood_pressure            TEXT,

    -- ── Women only ───────────────────────────────────────────────────────────
    is_pregnant               BOOLEAN,
    is_nursing                BOOLEAN,
    on_birth_control          BOOLEAN,

    -- ── Conditions checklist ─────────────────────────────────────────────────
    -- Stored as JSONB array of string keys, e.g. ["diabetes","asthma"]
    -- Avoids 40 boolean columns; new conditions need no migration.
    -- Queryable: WHERE conditions @> '["diabetes"]'
    conditions                JSONB       NOT NULL DEFAULT '[]',
    conditions_other          TEXT,

    -- ── Patient signature ────────────────────────────────────────────────────
    -- Base64-encoded PNG data URL of the patient's drawn signature.
    signature_data            TEXT,

    -- ── Completion tracking ──────────────────────────────────────────────────
    -- Computed on write: 'complete' when all 7 required questions are non-null,
    -- 'incomplete' otherwise. 'requires_review' set manually by staff.
    completion_status         TEXT        NOT NULL DEFAULT 'incomplete',
    completed_at              TIMESTAMPTZ,
    completed_by              UUID        REFERENCES users (id) ON DELETE SET NULL,
    missing_fields            JSONB,
    import_metadata           JSONB,

    updated_at                TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_completion_status CHECK (completion_status IN ('incomplete', 'complete', 'requires_review'))
);

CREATE INDEX idx_medical_history_patient ON patient_medical_history (patient_id);
CREATE INDEX idx_medical_history_completion ON patient_medical_history (completion_status);

CREATE TRIGGER trg_patient_medical_history_updated_at
    BEFORE UPDATE ON patient_medical_history
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Patient dental history ────────────────────────────────────────────────────
-- 1:1 with patients. Separate table for the same reasons as medical history.

CREATE TABLE patient_dental_history (
    patient_id                  UUID        PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,

    -- ── Previous dentist ─────────────────────────────────────────────────────
    previous_dentist            TEXT,
    last_visit                  DATE,

    -- ── Dental habits & background ───────────────────────────────────────────
    consultation_reason         TEXT,        -- What prompted dental consultation
    toothpaste_brand            TEXT,        -- Toothpaste brand used
    brushing_frequency          TEXT,        -- How many times per day
    received_fluorides          BOOLEAN,     -- Received fluorides in any form
    first_dental_visit          BOOLEAN,     -- First time visiting a dentist
    had_bad_experience          BOOLEAN,     -- Had bad medical/dental experience

    -- ── Parental / family ────────────────────────────────────────────────────
    difficulty_brushing_child   BOOLEAN,     -- Difficulty brushing child's teeth
    family_member_tooth_decay   BOOLEAN,     -- Family member/sibling/caregiver with tooth decay

    -- ── Frequency ────────────────────────────────────────────────────────────
    dental_visit_frequency      dental_visit_frequency,
    snacking_frequency          snacking_frequency,

    -- ── Diet & habits ────────────────────────────────────────────────────────
    meals_snacks_consist_of     TEXT,
    -- JSONB array of habit keys, e.g. ["nail_biting","teeth_grinding"]
    habits                      JSONB        NOT NULL DEFAULT '[]',

    -- ── Notes ────────────────────────────────────────────────────────────────
    remarks                     TEXT,

    updated_at                  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_dental_history_patient ON patient_dental_history (patient_id);

CREATE TRIGGER trg_patient_dental_history_updated_at
    BEFORE UPDATE ON patient_dental_history
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Patient dental chart (odontogram) ────────────────────────────────────────
-- Stores the clinical condition of each tooth surface.
-- chart_data JSONB structure:
--   { "1": { "O": "caries", "M": "restored", "D": null, "B": null, "L": null },
--     "2": { ... }, ... }
-- Tooth numbers: Universal system 1–32 (permanent) + A–T (primary/deciduous)
-- Surfaces: O=Occlusal/Incisal, M=Mesial, D=Distal, B=Buccal, L=Lingual
-- Conditions: null=healthy, "caries","restored","crown","missing","rct",
--             "implant","fpd","veneer","sealant","onlay_inlay","fractured","observe"

CREATE TABLE patient_dental_chart (
    patient_id  UUID        PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,
    chart_data  JSONB       NOT NULL DEFAULT '{}',
    notes       TEXT,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_dental_chart_patient ON patient_dental_chart (patient_id);

CREATE TRIGGER trg_patient_dental_chart_updated_at
    BEFORE UPDATE ON patient_dental_chart
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Informed consent ──────────────────────────────────────────────────────────
-- consent_templates: versioned sets of statements, optionally scoped to a branch.
-- consent_statements: individual statements within a template version.
-- patient_consent_signatures: immutable — one row per patient per statement.
--   Denormalizes statement_body and template_version so the legal record
--   survives any future template edits.

CREATE TABLE consent_templates (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    branch_id   UUID        REFERENCES branches (id) ON DELETE SET NULL,
    version     TEXT        NOT NULL,           -- e.g. "1.0", "2.0"
    title       TEXT        NOT NULL DEFAULT 'Informed Consent',
    is_active   BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (branch_id, version)                 -- one version per branch (NULL = clinic-wide)
);

CREATE INDEX idx_consent_templates_branch  ON consent_templates (branch_id);
CREATE INDEX idx_consent_templates_active  ON consent_templates (is_active);

CREATE TRIGGER trg_consent_templates_updated_at
    BEFORE UPDATE ON consent_templates
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE consent_statements (
    id                UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    template_id       UUID        NOT NULL REFERENCES consent_templates (id) ON DELETE CASCADE,
    sort_order        INT         NOT NULL DEFAULT 0,
    title             TEXT,                    -- section heading, e.g. "Treatment to be done"
    body              TEXT        NOT NULL,
    requires_initials BOOLEAN     NOT NULL DEFAULT TRUE,  -- FALSE for closing paragraph
    is_closing        BOOLEAN     NOT NULL DEFAULT FALSE, -- closing paragraph gets full signatures
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_consent_statements_template ON consent_statements (template_id, sort_order);

-- Immutable: no updated_at, no trigger.
-- Application layer must never issue UPDATE on this table.
CREATE TABLE patient_consent_signatures (
    id                UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id        UUID        NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    statement_id      UUID        NOT NULL REFERENCES consent_statements (id),
    template_id       UUID        NOT NULL REFERENCES consent_templates (id),
    -- Denormalized for legal permanence — survives template edits
    template_version  TEXT        NOT NULL,
    statement_body    TEXT        NOT NULL,
    -- initials_text: for requires_initials=TRUE statements (short text)
    initials_text     TEXT,
    -- signature_data: base64 data URL for drawn signatures (closing paragraph)
    signature_data    TEXT,
    -- 'patient' | 'dentist'
    signer_role       TEXT        NOT NULL DEFAULT 'patient',
    signed_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    signed_by_user_id UUID        REFERENCES users (id) ON DELETE SET NULL,
    UNIQUE (patient_id, statement_id, signer_role)
);

CREATE INDEX idx_consent_sigs_patient   ON patient_consent_signatures (patient_id);
CREATE INDEX idx_consent_sigs_template  ON patient_consent_signatures (template_id);
CREATE INDEX idx_consent_sigs_signed_at ON patient_consent_signatures (signed_at DESC);

-- ── Treatments ────────────────────────────────────────────────────────────────
-- Treatments are clinic-wide (not per-branch).

CREATE TABLE treatments (
    id                 UUID               PRIMARY KEY DEFAULT gen_random_uuid(),
    name               TEXT               NOT NULL,
    category           TEXT               NOT NULL,
    description        TEXT,
    duration_minutes   INT                NOT NULL DEFAULT 30,
    base_price_cents   BIGINT             NOT NULL DEFAULT 0,
    insurance_coverage insurance_coverage NOT NULL DEFAULT 'not_covered',
    is_active          BOOLEAN            NOT NULL DEFAULT TRUE,
    -- Multi-session treatment support
    is_multi_session   BOOLEAN            NOT NULL DEFAULT FALSE,
    default_sessions   INT,
    default_payment_mode TEXT,
    created_at         TIMESTAMPTZ        NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ        NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_default_payment_mode CHECK (default_payment_mode IS NULL OR default_payment_mode IN ('per_session', 'half_down', 'deposit_balance'))
);

CREATE INDEX idx_treatments_category ON treatments (category);
CREATE INDEX idx_treatments_active   ON treatments (is_active);
CREATE UNIQUE INDEX idx_treatments_name ON treatments (name);

CREATE TRIGGER trg_treatments_updated_at
    BEFORE UPDATE ON treatments
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Appointments ──────────────────────────────────────────────────────────────
-- branch_id: which branch the appointment is booked at.
-- Required — every appointment must be at a specific branch.
-- dentist_id: optional — patient may be seen by any available dentist.

CREATE TABLE appointments (
    id               UUID               PRIMARY KEY DEFAULT gen_random_uuid(),
    branch_id        UUID               NOT NULL REFERENCES branches (id),
    patient_id       UUID               REFERENCES patients (id),
    unverified_name  TEXT,
    unverified_phone TEXT,
    patient_resolution_status patient_resolution_status,
    dentist_id       UUID               REFERENCES users (id),
    treatment_id     UUID               REFERENCES treatments (id),
    date             DATE               NOT NULL,
    start_time       TIME               NOT NULL,
    duration_minutes INT                NOT NULL DEFAULT 30,
    status           appointment_status NOT NULL DEFAULT 'pending',
    notes            TEXT,
    created_at       TIMESTAMPTZ        NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ        NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_patient_or_unverified CHECK (
        (patient_id IS NOT NULL AND unverified_name IS NULL AND patient_resolution_status IS NULL)
        OR (patient_id IS NULL AND unverified_name IS NOT NULL AND patient_resolution_status = 'unresolved')
        OR (patient_id IS NOT NULL AND unverified_name IS NOT NULL AND patient_resolution_status IS NOT NULL AND patient_resolution_status IN ('linked', 'new_patient'))
    )
);

CREATE INDEX idx_appointments_branch        ON appointments (branch_id);
CREATE INDEX idx_appointments_date          ON appointments (date);
CREATE INDEX idx_appointments_patient       ON appointments (patient_id);
CREATE INDEX idx_appointments_dentist       ON appointments (dentist_id);
CREATE INDEX idx_appointments_status        ON appointments (status);
CREATE INDEX idx_appointments_branch_date   ON appointments (branch_id, date);
CREATE INDEX idx_appointments_date_dentist  ON appointments (date, dentist_id);
CREATE INDEX idx_appointments_unresolved    ON appointments (patient_resolution_status)
    WHERE patient_resolution_status = 'unresolved';

CREATE TRIGGER trg_appointments_updated_at
    BEFORE UPDATE ON appointments
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Invoices ──────────────────────────────────────────────────────────────────

CREATE SEQUENCE invoice_number_seq START 1;

CREATE TABLE invoices (
    id               UUID           PRIMARY KEY DEFAULT gen_random_uuid(),
    invoice_number   TEXT           NOT NULL UNIQUE,
    branch_id        UUID           REFERENCES branches (id),
    patient_id       UUID           NOT NULL REFERENCES patients (id),
    appointment_id   UUID           REFERENCES appointments (id),
    subtotal_cents   BIGINT         NOT NULL DEFAULT 0,
    discount_cents   BIGINT         NOT NULL DEFAULT 0,
    tax_cents        BIGINT         NOT NULL DEFAULT 0,
    total_cents      BIGINT         NOT NULL DEFAULT 0,
    status           invoice_status NOT NULL DEFAULT 'pending',
    due_date         DATE,
    paid_at          TIMESTAMPTZ,
    notes            TEXT,
    created_at       TIMESTAMPTZ    NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ    NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_invoices_branch     ON invoices (branch_id);
CREATE INDEX idx_invoices_patient    ON invoices (patient_id);
CREATE INDEX idx_invoices_status     ON invoices (status);
CREATE INDEX idx_invoices_created_at ON invoices (created_at);

CREATE TRIGGER trg_invoices_updated_at
    BEFORE UPDATE ON invoices
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE invoice_lines (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    invoice_id       UUID        NOT NULL REFERENCES invoices (id) ON DELETE CASCADE,
    treatment_id     UUID        REFERENCES treatments (id),
    quantity         INT         NOT NULL DEFAULT 1,
    unit_price_cents BIGINT      NOT NULL,
    line_total_cents BIGINT      NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_invoice_lines_invoice ON invoice_lines (invoice_id);

-- Invoice payments: multiple partial payments per invoice
CREATE TABLE invoice_payments (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    invoice_id      UUID        NOT NULL REFERENCES invoices (id) ON DELETE CASCADE,
    amount_cents    BIGINT      NOT NULL CHECK (amount_cents > 0),
    payment_date    DATE        NOT NULL DEFAULT CURRENT_DATE,
    payment_method  TEXT,       -- e.g. 'cash', 'gcash', 'card', 'bank_transfer'
    notes           TEXT,
    created_by      UUID        REFERENCES users (id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_invoice_payments_invoice ON invoice_payments (invoice_id);

-- ── Treatment plans (multi-session treatment tracking) ────────────────────────
-- Tracks a multi-session procedure for a specific patient (e.g., RCT on tooth
-- 46, orthodontic alignment, dentures). Each session is linked via
-- treatment_record_lines.plan_id.
--
-- Payment modes:
--   per_session      — fixed amount charged each visit (e.g., ortho)
--   half_down        — 50% upfront, 50% on completion (e.g., RCT)
--   deposit_balance  — arbitrary deposit upfront, final price set at completion (e.g., dentures)

CREATE TABLE treatment_plans (
    id                      UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id              UUID        NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    treatment_id            UUID        NOT NULL REFERENCES treatments (id) ON DELETE RESTRICT,
    tooth_numbers           JSONB       NOT NULL DEFAULT '[]',
    -- Session tracking
    estimated_sessions      INT,
    status                  TEXT        NOT NULL DEFAULT 'in_progress',
    -- Payment mode
    payment_mode            TEXT        NOT NULL,
    -- Pricing fields (usage depends on payment_mode)
    agreed_price_cents      BIGINT,
    session_price_cents     BIGINT,
    down_payment_cents      BIGINT,
    final_price_cents       BIGINT,
    -- Invoice links
    down_payment_invoice_id UUID        REFERENCES invoices (id) ON DELETE SET NULL,
    balance_invoice_id      UUID        REFERENCES invoices (id) ON DELETE SET NULL,
    notes                   TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_plan_status CHECK (status IN ('in_progress', 'completed')),
    CONSTRAINT chk_plan_payment_mode CHECK (payment_mode IN ('per_session', 'half_down', 'deposit_balance'))
);

CREATE INDEX idx_treatment_plans_patient    ON treatment_plans (patient_id);
CREATE INDEX idx_treatment_plans_treatment  ON treatment_plans (treatment_id);
CREATE INDEX idx_treatment_plans_status     ON treatment_plans (status);

CREATE TRIGGER trg_treatment_plans_updated_at
    BEFORE UPDATE ON treatment_plans
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Treatment records (clinical visit log) ───────────────────────────────────
-- One row per VISIT (not per procedure). A visit can have multiple procedure
-- lines. Payment is recorded against the linked invoice.

CREATE TABLE treatment_records (
    id                    UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id            UUID        NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    appointment_id        UUID        REFERENCES appointments (id) ON DELETE SET NULL,
    invoice_id            UUID        REFERENCES invoices (id) ON DELETE SET NULL,
    date                  DATE        NOT NULL DEFAULT CURRENT_DATE,
    procedure_notes       TEXT,       -- general visit notes
    next_appointment_date DATE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_treatment_records_patient     ON treatment_records (patient_id);
CREATE INDEX idx_treatment_records_appointment ON treatment_records (appointment_id);
CREATE INDEX idx_treatment_records_invoice     ON treatment_records (invoice_id);
CREATE INDEX idx_treatment_records_date        ON treatment_records (date DESC);

CREATE TRIGGER trg_treatment_records_updated_at
    BEFORE UPDATE ON treatment_records
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Procedure lines: multiple per visit
CREATE TABLE treatment_record_lines (
    id                   UUID    PRIMARY KEY DEFAULT gen_random_uuid(),
    record_id            UUID    NOT NULL REFERENCES treatment_records (id) ON DELETE CASCADE,
    -- FDI tooth numbers for this procedure, e.g. ["11","12"]
    tooth_numbers        JSONB   NOT NULL DEFAULT '[]',
    treatment_id         UUID    REFERENCES treatments (id) ON DELETE SET NULL,
    -- Denormalized name survives treatment rename
    procedure_name       TEXT,
    amount_charged_cents BIGINT  NOT NULL DEFAULT 0,
    lab_fee_cents        BIGINT,
    quantity             INT     NOT NULL DEFAULT 1,
    sort_order           INT     NOT NULL DEFAULT 0,
    -- Treatment plan linkage (multi-session treatments)
    plan_id              UUID    REFERENCES treatment_plans (id) ON DELETE SET NULL,
    session_number       INT,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_tr_lines_record ON treatment_record_lines (record_id);
CREATE INDEX idx_tr_lines_plan   ON treatment_record_lines (plan_id);

-- Junction table: multiple staff per treatment record
CREATE TABLE treatment_record_staff (
    record_id    UUID NOT NULL REFERENCES treatment_records (id) ON DELETE CASCADE,
    user_id      UUID REFERENCES users (id) ON DELETE SET NULL,
    -- Denormalized name survives user deletion
    staff_name   TEXT NOT NULL,
    role         TEXT NOT NULL DEFAULT 'primary', -- 'primary' | 'assisting'
    PRIMARY KEY (record_id, staff_name),
    CONSTRAINT chk_staff_clinical_role CHECK (role IN ('primary', 'assisting'))
);

CREATE INDEX idx_tr_staff_record ON treatment_record_staff (record_id);
CREATE INDEX idx_tr_staff_user   ON treatment_record_staff (user_id);

-- ── Commission rules ──────────────────────────────────────────────────────────
-- Configurable per-procedure commission rates for staff roles.

CREATE TABLE commission_rules (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    treatment_id     UUID        REFERENCES treatments (id) ON DELETE SET NULL,
    category         TEXT,
    procedure_match  TEXT,
    clinical_role    TEXT        NOT NULL,  -- primary, assisting, assistant, assistant_2, receptionist
    rate_type        TEXT        NOT NULL,  -- 'percent' or 'fixed'
    rate_value       BIGINT      NOT NULL,  -- Cents (fixed) or basis points (percent: 3000 = 30%)
    per_unit_type    TEXT        NOT NULL DEFAULT 'procedure',  -- procedure, surface, canal, tooth, arch, unit
    threshold_cents  BIGINT,
    threshold_scope  TEXT,       -- 'line' or 'record'
    formula          TEXT,       -- 'standard' (default) or 'denture'
    is_active        BOOLEAN     NOT NULL DEFAULT TRUE,
    notes            TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_clinical_role CHECK (clinical_role IN ('primary', 'assisting', 'assistant', 'assistant_2', 'receptionist')),
    CONSTRAINT chk_rate_type CHECK (rate_type IN ('percent', 'fixed')),
    CONSTRAINT chk_per_unit_type CHECK (per_unit_type IN ('procedure', 'surface', 'canal', 'tooth', 'arch', 'unit')),
    CONSTRAINT chk_threshold_scope CHECK (threshold_scope IS NULL OR threshold_scope IN ('line', 'record')),
    CONSTRAINT chk_formula CHECK (formula IS NULL OR formula IN ('standard', 'denture'))
);

CREATE INDEX idx_commission_rules_treatment_id ON commission_rules (treatment_id) WHERE treatment_id IS NOT NULL;
CREATE INDEX idx_commission_rules_category ON commission_rules (category) WHERE category IS NOT NULL;
CREATE INDEX idx_commission_rules_is_active ON commission_rules (is_active);
CREATE INDEX idx_commission_rules_clinical_role ON commission_rules (clinical_role);

CREATE TRIGGER trg_commission_rules_updated_at
    BEFORE UPDATE ON commission_rules
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Commission ledger ─────────────────────────────────────────────────────────
-- Tracks earned, overridden, and voided commissions per staff member.

CREATE TABLE commission_ledger (
    id                      UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id                 UUID        NOT NULL REFERENCES users (id),
    clinical_role           TEXT        NOT NULL,
    treatment_record_id     UUID        NOT NULL REFERENCES treatment_records (id),
    treatment_record_line_id UUID       REFERENCES treatment_record_lines (id),
    invoice_id              UUID        NOT NULL REFERENCES invoices (id),
    rule_id                 UUID        REFERENCES commission_rules (id),
    rule_snapshot           JSONB       NOT NULL,
    computed_amount_cents   BIGINT      NOT NULL,
    override_amount_cents   BIGINT,
    final_amount_cents      BIGINT      NOT NULL,
    computation_details     JSONB,
    status                  TEXT        NOT NULL DEFAULT 'earned',
    earned_at               TIMESTAMPTZ NOT NULL,
    voided_at               TIMESTAMPTZ,
    voided_reason           TEXT,
    overridden_by           UUID        REFERENCES users (id),
    overridden_at           TIMESTAMPTZ,
    override_reason         TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_commission_status CHECK (status IN ('earned', 'overridden', 'voided')),
    CONSTRAINT chk_commission_clinical_role CHECK (clinical_role IN ('primary', 'assisting', 'assistant', 'assistant_2', 'receptionist'))
);

CREATE UNIQUE INDEX idx_commission_ledger_unique_entry
    ON commission_ledger (user_id, treatment_record_line_id, clinical_role)
    WHERE status != 'voided';

CREATE INDEX idx_commission_ledger_user_id ON commission_ledger (user_id);
CREATE INDEX idx_commission_ledger_user_earned ON commission_ledger (user_id, earned_at);
CREATE INDEX idx_commission_ledger_invoice_id ON commission_ledger (invoice_id);
CREATE INDEX idx_commission_ledger_treatment_record_id ON commission_ledger (treatment_record_id);
CREATE INDEX idx_commission_ledger_status ON commission_ledger (status);
CREATE INDEX idx_commission_ledger_earned_at ON commission_ledger (earned_at);

CREATE TRIGGER trg_commission_ledger_updated_at
    BEFORE UPDATE ON commission_ledger
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Inventory ─────────────────────────────────────────────────────────────────
-- branch_id: NULL means the item is in the warehouse (central stock).

CREATE TABLE inventory_items (
    id                 UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    branch_id          UUID        REFERENCES branches (id) ON DELETE SET NULL,
    name               TEXT        NOT NULL,
    category           TEXT        NOT NULL,
    unit               TEXT        NOT NULL DEFAULT 'unit',
    stock_quantity     INT         NOT NULL DEFAULT 0,
    min_stock_quantity INT         NOT NULL DEFAULT 0,
    unit_cost_cents    BIGINT      NOT NULL DEFAULT 0,
    supplier           TEXT,
    notes              TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_inventory_branch   ON inventory_items (branch_id);
CREATE INDEX idx_inventory_category ON inventory_items (category);
CREATE INDEX idx_inventory_stock    ON inventory_items (stock_quantity, min_stock_quantity);

CREATE TRIGGER trg_inventory_items_updated_at
    BEFORE UPDATE ON inventory_items
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE stock_adjustments (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    item_id     UUID        NOT NULL REFERENCES inventory_items (id),
    delta       INT         NOT NULL,
    reason      TEXT,
    adjusted_by UUID        REFERENCES users (id),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_stock_adj_item ON stock_adjustments (item_id);

-- ── Stock transfers ───────────────────────────────────────────────────────────
-- Tracks movement of stock between locations (warehouse ↔ branches).

CREATE TABLE stock_transfers (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    from_item_id        UUID        NOT NULL REFERENCES inventory_items (id),
    to_item_id          UUID        NOT NULL REFERENCES inventory_items (id),
    -- Denormalized for history — survives item deletion/rename
    item_name           TEXT        NOT NULL,
    from_location_name  TEXT        NOT NULL,
    to_location_name    TEXT        NOT NULL,
    quantity            INT         NOT NULL CHECK (quantity > 0),
    notes               TEXT,
    transferred_by      UUID        REFERENCES users (id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_transfers_from_item ON stock_transfers (from_item_id);
CREATE INDEX idx_transfers_to_item   ON stock_transfers (to_item_id);
CREATE INDEX idx_transfers_created   ON stock_transfers (created_at DESC);

-- ── Attendance & daily rates ───────────────────────────────────────────────────
-- Per-user daily rate with history tracking.
-- effective_to NULL = currently active rate.

CREATE TABLE staff_daily_rates (
    id               UUID         PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID         NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    daily_rate_cents BIGINT       NOT NULL CHECK (daily_rate_cents > 0),
    effective_from   DATE         NOT NULL,
    effective_to     DATE,        -- NULL = currently active
    notes            TEXT,
    created_at       TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

-- Enforce at most one open-ended rate per user
CREATE UNIQUE INDEX idx_staff_daily_rates_active ON staff_daily_rates (user_id)
    WHERE effective_to IS NULL;

CREATE INDEX idx_staff_daily_rates_user ON staff_daily_rates (user_id, effective_from DESC);

-- Attendance log: one row per (user, date).
-- status: present (1.0×), half_day (0.5×), absent (0×), paid_leave (1.0×), unpaid_leave (0×)

CREATE TYPE attendance_status AS ENUM ('present', 'half_day', 'absent', 'paid_leave', 'unpaid_leave');

CREATE TABLE attendance_logs (
    id         UUID              PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID              NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    date       DATE              NOT NULL,
    status     attendance_status NOT NULL DEFAULT 'present',
    notes      TEXT,
    created_by UUID              REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ       NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ       NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, date)
);

CREATE INDEX idx_attendance_user ON attendance_logs (user_id);
CREATE INDEX idx_attendance_date ON attendance_logs (date DESC);

CREATE TRIGGER trg_attendance_logs_updated_at
    BEFORE UPDATE ON attendance_logs
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── Cash register ─────────────────────────────────────────────────────────────
-- Tracks every cash movement in and out of the clinic's physical cash drawer.
-- cash_in:  patient payments (auto-recorded when payment_method = 'cash'),
--           or manual entries for miscellaneous income.
-- cash_out: disbursements — emergency purchases, utilities, food, petty cash draws.
-- The net for any period (cash_in − cash_out) is the "Cash to God" figure.

CREATE TYPE cash_entry_type AS ENUM ('cash_in', 'cash_out');

CREATE TYPE cash_entry_category AS ENUM (
    'patient_payment',
    'emergency_purchase',
    'utilities',
    'food',
    'petty_cash_draw',
    'petty_cash_replenishment',
    'other'
);

CREATE TABLE cash_register_entries (
    id              UUID                PRIMARY KEY DEFAULT gen_random_uuid(),
    branch_id       UUID                REFERENCES branches (id) ON DELETE SET NULL,
    entry_type      cash_entry_type     NOT NULL,
    category        cash_entry_category NOT NULL,
    amount_cents    BIGINT              NOT NULL CHECK (amount_cents > 0),
    description     TEXT,
    -- Typed reference: what external entity this entry relates to
    reference_type  TEXT,               -- 'invoice_payment', 'petty_cash_reconciliation', 'manual'
    reference_id    UUID,
    -- Origin of the entry for audit/reporting
    source          TEXT                NOT NULL DEFAULT 'manual',  -- 'billing', 'manual', 'system', 'petty_cash_reconciliation'
    date            DATE                NOT NULL DEFAULT CURRENT_DATE,
    recorded_by     UUID                REFERENCES users (id) ON DELETE SET NULL,
    -- Voiding (soft delete for financial records)
    voided_at       TIMESTAMPTZ,
    voided_by       UUID                REFERENCES users (id) ON DELETE SET NULL,
    void_reason     TEXT,
    created_at      TIMESTAMPTZ         NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_cash_register_branch ON cash_register_entries (branch_id);
CREATE INDEX idx_cash_register_date   ON cash_register_entries (date DESC);
CREATE INDEX idx_cash_register_type   ON cash_register_entries (entry_type);
CREATE INDEX idx_cash_register_source ON cash_register_entries (source);

-- Idempotency: prevent duplicate system-generated entries for the same reference
CREATE UNIQUE INDEX idx_cash_register_ref_unique
    ON cash_register_entries (reference_type, reference_id)
    WHERE reference_type IS NOT NULL AND reference_id IS NOT NULL AND voided_at IS NULL;

-- ── Petty cash fund ───────────────────────────────────────────────────────────
-- One row per branch (NULL branch_id = clinic-wide fund).
-- balance_cents tracks the current float.
-- Replenished weekly (or as needed) via reconcilePettyCash mutation.

CREATE TABLE petty_cash_fund (
    id                         UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    branch_id                  UUID        REFERENCES branches (id) ON DELETE SET NULL,
    balance_cents              BIGINT      NOT NULL DEFAULT 0,
    replenishment_amount_cents BIGINT      NOT NULL DEFAULT 0,
    last_reconciled_at         TIMESTAMPTZ,
    updated_at                 TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Unique: one fund per branch, and one clinic-wide fund (branch_id IS NULL)
CREATE UNIQUE INDEX petty_cash_fund_branch_id_key ON petty_cash_fund (branch_id)
    WHERE branch_id IS NOT NULL;
CREATE UNIQUE INDEX petty_cash_fund_global_key ON petty_cash_fund ((branch_id IS NULL))
    WHERE branch_id IS NULL;

CREATE TRIGGER trg_petty_cash_fund_updated_at
    BEFORE UPDATE ON petty_cash_fund
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ═══════════════════════════════════════════════════════════════════════════════
-- BOOTSTRAP DATA
--
-- Only rows the application requires to start correctly.
-- Every retained row has a justification comment.
-- ═══════════════════════════════════════════════════════════════════════════════

-- ── clinic_settings ───────────────────────────────────────────────────────────
-- REQUIRED: clinic_settings is queried with fetch_one (WHERE id = 1) in
-- ClinicQuery::clinic_settings and AuthMutation::purge_old_audit_logs.
-- The app will panic at runtime if this row is missing.
INSERT INTO clinic_settings (id, name, audit_retention_days, appointment_interval_minutes)
VALUES (1, 'My Dental Clinic', 2190, 30);

-- ── clinic_hours ──────────────────────────────────────────────────────────────
-- REQUIRED: The update_clinic_hours mutation validates that all 7 days are
-- provided and issues UPDATE WHERE day_of_week = $N. If rows don't exist,
-- the UPDATE silently does nothing and the hours feature is broken.
-- Appointment validation also reads these rows to check if the clinic is open.
-- Default: Mon–Fri 9am–6pm, Sat 9am–1pm, Sun closed.
INSERT INTO clinic_hours (day_of_week, is_open, open_time, close_time) VALUES
    (0, FALSE, NULL,    NULL   ),  -- Sunday
    (1, TRUE,  '09:00', '18:00'),  -- Monday
    (2, TRUE,  '09:00', '18:00'),  -- Tuesday
    (3, TRUE,  '09:00', '18:00'),  -- Wednesday
    (4, TRUE,  '09:00', '18:00'),  -- Thursday
    (5, TRUE,  '09:00', '18:00'),  -- Friday
    (6, TRUE,  '09:00', '13:00');  -- Saturday

-- ── branches ──────────────────────────────────────────────────────────────────
-- REQUIRED: Appointments have a NOT NULL FK to branches. The app needs at
-- least one branch to book any appointment. The well-known UUID allows
-- test helpers to reference it without a query.
INSERT INTO branches (id, name)
VALUES ('00000000-0000-0000-0000-000000000001', 'Main Branch');

-- ── petty_cash_fund ───────────────────────────────────────────────────────────
-- REQUIRED: The cash register summary query reads the global petty cash fund
-- balance. The reconcile mutation can create the row if missing, but the
-- summary would show NULL/0 until first reconciliation — confusing for users.
-- ₱500.00 is the standard initial replenishment amount.
INSERT INTO petty_cash_fund (branch_id, balance_cents, replenishment_amount_cents)
VALUES (NULL, 0, 50000);

-- ── consent_templates + consent_statements ────────────────────────────────────
-- REQUIRED: The patient wizard step 4 (Informed Consent) calls
-- activeConsentTemplate which returns NULL if no template exists, making the
-- consent step non-functional. This is the PDA (Philippine Dental Association)
-- standard informed consent form — real legal text, not sample data.
-- The well-known UUID allows test helpers to reference it without a query.
INSERT INTO consent_templates (id, branch_id, version, title, is_active)
VALUES ('10000000-0000-0000-0000-000000000001', NULL, '1.0', 'Informed Consent', TRUE);

INSERT INTO consent_statements (template_id, sort_order, title, body, requires_initials, is_closing) VALUES
  ('10000000-0000-0000-0000-000000000001', 1,
   'Treatment to be done',
   'I understand and consent to have any treatment done by the dentist after the procedure, the risks & benefits & cost have been fully explained. These treatments include, but are not limited to, x-rays, cleanings, periodontal treatments, fillings, crowns, bridges, all types of extraction, root canals, &/or dentures, local anesthetics & surgical cases.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 2,
   'Drugs & medications',
   'I understand that antibiotics, analgesics & other medications can cause allergic reactions like redness & swelling of tissues, pain, itching, vomiting, &/or anaphylactic shock.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 3,
   'Changes in treatment plan',
   'I understand that during treatment it may be necessary to change/add procedures because of conditions found while working on the teeth that was not discovered during examination. For example, root canal therapy may be needed following routine restorative procedures. I give my permission to the dentist to make any/all changes and additions as necessary with my responsibility to pay all the costs agreed.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 4,
   'Radiograph',
   'I understand that an x-ray shot or a radiograph may be necessary as part of diagnostic aid to come up with a tentative diagnosis of my dental problem and to make a good treatment plan, but this will not give me a 100% assurance for the accuracy of the treatment since all dental treatments are subject to unpredictable complications that later on may lead to sudden change of treatment plan and subject to new charges.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 5,
   'Removal of teeth',
   'I understand that alternatives to tooth removal (root canal therapy, crowns & periodontal surgery, etc.) & I completely understand these alternatives, including their risk & benefits prior to authorizing the dentist to remove teeth & any other structures necessary for reasons above. I understand that removing teeth does not always remove all the infections, if present, & it may be necessary to have further treatment. I understand the risk involved in having teeth removed, such as pain, swelling, spread of infection, dry socket, fractured jaw, loss of feeling on the teeth, lips, tongue & surrounding tissue that can last for an indefinite period of time. I understand that I may need further treatment under a specialist if complications arise during or following treatment.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 6,
   'Crowns (caps) & bridges',
   'Preparing a tooth may irritate the nerve tissue in the center of the tooth, leaving the tooth extra sensitive to heat, cold & pressure. Treating such irritation may involve using special toothpastes, mouth rinses or root canal therapy. I understand that sometimes it is not possible to match the color of natural teeth exactly with artificial teeth. I further understand that I may be wearing temporary crowns, which may come off easily & that I must be careful to ensure that they are kept on until the permanent crowns are delivered. It is my responsibility to return for permanent cementation within 20 days from tooth preparation, as excessive delay may allow for tooth movement, which may necessitate a remake of the crown, bridge/cap. I understand there will be additional charges for remakes due to my delaying of permanent cementation, & I realize that the final opportunity to make changes in my new crown, bridges or cap (including shape, fit, size, & color) will be before permanent cementation.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 7,
   'Endodontics (root canal)',
   'I understand there is no guarantee that a root canal treatment will save a tooth & that complications can occur from the treatment & that occasionally root canal filling materials may extend through the tooth which does not necessarily affect the success of the treatment. I understand that endodontic files & drills are very fine instruments & stresses vented in their manufacture & calcifications present in teeth can cause them to break during use. I understand that referral to the endodontist for additional treatments may be necessary following any root canal treatment & I agree that I am responsible for any additional cost for treatment performed by the endodontist. I understand that a tooth may require removal in spite of all efforts to save it.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 8,
   'Periodontal disease',
   'I understand that periodontal disease is a serious condition causing gum & bone inflammation &/or loss & that can lead eventually to the loss of my teeth. I understand the alternative treatment plans to correct periodontal disease, including gum surgery, tooth extractions with or without replacement. I understand that undertaking any dental procedures may have future adverse effect on my periodontal conditions.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 9,
   'Fillings',
   'I understand that care must be exercised in chewing on fillings, especially during the first 24 hours to avoid breakage. I understand that a more extensive filling or a crown may be required, as additional decay or fracture may become evident after initial excavation. I understand that significant sensitivity is a common, but usually temporary, after-effect of a newly placed filling. I further understand that filling a tooth may irritate the nerve tissue creating sensitivity & treating such sensitivity could require root canal therapy or extractions.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 10,
   'Dentures',
   'I understand that wearing of dentures can be difficult. Sore spots, altered speech & difficulty in eating are common problems. Immediate dentures (placement of denture immediately after extractions) may be painful. Immediate dentures may require considerable adjusting & several relines. I understand that it is my responsibility to return for delivery of dentures. I understand that failure to keep my delivery appointment may result in poorly fitted dentures. If a remake is required due to my delays of more than 30 days there will be additional charges. A permanent reline will be needed later, which is not included in the initial fee. I understand that all adjustment or alterations of any kind after this initial period is subject to charges.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 11,
   NULL,
   'I understand that dentistry is not an exact science and that no dentist can properly guarantee accurate results all the time.',
   FALSE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 12,
   NULL,
   'I hereby authorize any of the doctors/dental auxiliaries to proceed with & perform the dental restorations & treatments as explained to me. I understand that these are subject to modification depending on undiagnosable circumstances that may arise during the course of treatment. I understand that regardless of any dental insurance coverage I may have, I am responsible for payment of dental fees. I agree to pay any attorney''s fees, collection fee, or court costs that may be incurred to satisfy any obligation to this office. All treatment were properly explained to me & any untoward circumstances that may arise during the procedure, the attending dentist will not be held liable since it is my free will, with full trust & confidence in him/her, to undergo dental treatment under his/her care.',
   FALSE, TRUE);

-- ── Patient attachments ───────────────────────────────────────────────────────
-- Files attached to a patient record: x-rays, documents, photos, etc.
-- PHI — all access is audit-logged.
-- Soft delete via deleted_at preserves audit trail.

CREATE TABLE patient_attachments (
    id            UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id    UUID        NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    s3_key        TEXT        NOT NULL,
    file_name     TEXT        NOT NULL,
    content_type  TEXT        NOT NULL,
    file_size     BIGINT      NOT NULL,
    category      TEXT        NOT NULL DEFAULT 'other',  -- 'xray', 'document', 'photo', 'other'
    description   TEXT,
    uploaded_by   UUID        REFERENCES users (id) ON DELETE SET NULL,
    deleted_at    TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_patient_attachments_patient  ON patient_attachments (patient_id)            WHERE deleted_at IS NULL;
CREATE INDEX idx_patient_attachments_category ON patient_attachments (patient_id, category)  WHERE deleted_at IS NULL;

CREATE TRIGGER trg_patient_attachments_updated_at
    BEFORE UPDATE ON patient_attachments
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ── User avatar ───────────────────────────────────────────────────────────────
-- Opaque storage key referencing the user's profile photo.
-- Served via public CDN — no presigning needed for reads.
-- (avatar_key column is now part of the CREATE TABLE users statement above)

-- ── Patient notes ──────────────────────────────────────────────────────────────
-- Free-text notes attached to a patient record.
-- PHI — all access is audit-logged.
-- Soft delete via deleted_at preserves audit trail.

CREATE TABLE patient_notes (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id  UUID        NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    content     TEXT        NOT NULL,
    created_by  UUID        REFERENCES users (id) ON DELETE SET NULL,
    updated_by  UUID        REFERENCES users (id) ON DELETE SET NULL,
    deleted_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_patient_notes_patient
    ON patient_notes (patient_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_patient_notes_created
    ON patient_notes (created_at DESC)
    WHERE deleted_at IS NULL;

CREATE TRIGGER trg_patient_notes_updated_at
    BEFORE UPDATE ON patient_notes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE (RA 10173) — Privacy Notice & Lawful Basis Framework
-- ═══════════════════════════════════════════════════════════════════════════════

-- Versioned privacy notices shown during patient onboarding.
-- Immutable once published (is_active = true). New versions supersede old ones.
CREATE TABLE privacy_notices (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    version     TEXT        NOT NULL,
    title       TEXT        NOT NULL DEFAULT 'Privacy Notice',
    body        TEXT        NOT NULL,
    change_summary TEXT,
    is_active   BOOLEAN     NOT NULL DEFAULT FALSE,
    published_at TIMESTAMPTZ,
    -- 'patient' | 'staff' — supports staff-facing notices
    audience    TEXT        NOT NULL DEFAULT 'patient',
    created_by  UUID        REFERENCES users (id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (version, audience)
);

CREATE TRIGGER trg_privacy_notices_updated_at
    BEFORE UPDATE ON privacy_notices
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE INDEX idx_privacy_notices_active ON privacy_notices (is_active) WHERE is_active = TRUE;

-- Patient acknowledgement of a privacy notice version (append-only).
CREATE TABLE privacy_notice_acknowledgements (
    id                UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    privacy_notice_id UUID        NOT NULL REFERENCES privacy_notices (id),
    patient_id        UUID        NOT NULL REFERENCES patients (id),
    acknowledged_by_user_id UUID  REFERENCES users (id) ON DELETE SET NULL,
    ip_address        TEXT,
    user_agent        TEXT,
    acknowledged_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_pna_patient ON privacy_notice_acknowledgements (patient_id);
CREATE INDEX idx_pna_notice  ON privacy_notice_acknowledgements (privacy_notice_id);
CREATE UNIQUE INDEX idx_pna_unique ON privacy_notice_acknowledgements (patient_id, privacy_notice_id);

-- Processing purposes with lawful basis (RA 10173 §12).
CREATE TABLE processing_purposes (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    code                TEXT        NOT NULL UNIQUE,
    name                TEXT        NOT NULL,
    description         TEXT        NOT NULL,
    data_categories     TEXT[]      NOT NULL DEFAULT '{}',
    lawful_basis        dpa_lawful_basis NOT NULL,
    consent_required    BOOLEAN     NOT NULL DEFAULT FALSE,
    withdrawal_allowed  BOOLEAN     NOT NULL DEFAULT FALSE,
    retention_days      INT,
    sharing_recipients  TEXT[]      NOT NULL DEFAULT '{}',
    is_active           BOOLEAN     NOT NULL DEFAULT TRUE,
    sort_order          INT         NOT NULL DEFAULT 0,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_processing_purposes_updated_at
    BEFORE UPDATE ON processing_purposes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Data Processing Consent (append-only event log)
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TABLE data_processing_consents (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id          UUID        NOT NULL REFERENCES patients (id),
    purpose_id          UUID        NOT NULL REFERENCES processing_purposes (id),
    status              dpa_consent_status NOT NULL,
    consent_version     TEXT,
    consent_text        TEXT,
    given_by            TEXT        NOT NULL DEFAULT 'patient',
    guardian_name       TEXT,
    guardian_relationship TEXT,
    recorded_by_user_id UUID        REFERENCES users (id) ON DELETE SET NULL,
    ip_address          TEXT,
    user_agent          TEXT,
    withdrawal_reason   TEXT,
    consented_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_dpc_patient  ON data_processing_consents (patient_id);
CREATE INDEX idx_dpc_purpose  ON data_processing_consents (purpose_id);
CREATE INDEX idx_dpc_status   ON data_processing_consents (patient_id, purpose_id, status);
CREATE INDEX idx_dpc_latest   ON data_processing_consents (patient_id, purpose_id, consented_at DESC);

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Data Subject Rights Requests
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TABLE data_subject_requests (
    id              UUID              PRIMARY KEY DEFAULT gen_random_uuid(),
    request_type    dpa_request_type  NOT NULL,
    patient_id      UUID              NOT NULL REFERENCES patients (id),
    requester_name  TEXT              NOT NULL,
    requester_email TEXT,
    requester_phone TEXT,
    requester_relationship TEXT,
    status          dpa_request_status NOT NULL DEFAULT 'submitted',
    assigned_to     UUID              REFERENCES users (id) ON DELETE SET NULL,
    due_date        DATE,
    decision_reason TEXT,
    decision_by     UUID              REFERENCES users (id) ON DELETE SET NULL,
    decision_at     TIMESTAMPTZ,
    fulfilled_at    TIMESTAMPTZ,
    fulfilled_by    UUID              REFERENCES users (id) ON DELETE SET NULL,
    description     TEXT,
    export_key      TEXT,
    created_at      TIMESTAMPTZ       NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ       NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_data_subject_requests_updated_at
    BEFORE UPDATE ON data_subject_requests
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE INDEX idx_dsr_patient  ON data_subject_requests (patient_id);
CREATE INDEX idx_dsr_status   ON data_subject_requests (status);
CREATE INDEX idx_dsr_assigned ON data_subject_requests (assigned_to) WHERE assigned_to IS NOT NULL;
CREATE INDEX idx_dsr_due      ON data_subject_requests (due_date) WHERE status NOT IN ('fulfilled', 'cancelled', 'rejected');

CREATE TABLE data_subject_request_notes (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    request_id  UUID        NOT NULL REFERENCES data_subject_requests (id) ON DELETE CASCADE,
    user_id     UUID        REFERENCES users (id) ON DELETE SET NULL,
    user_name   TEXT,
    note        TEXT        NOT NULL,
    old_status  dpa_request_status,
    new_status  dpa_request_status,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_dsr_notes_request ON data_subject_request_notes (request_id, created_at);

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Data Export Log
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TABLE data_exports (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id      UUID        NOT NULL REFERENCES patients (id),
    requested_by    UUID        NOT NULL REFERENCES users (id) ON DELETE SET NULL,
    request_id      UUID        REFERENCES data_subject_requests (id) ON DELETE SET NULL,
    format          TEXT        NOT NULL DEFAULT 'json',
    s3_key          TEXT,
    status          TEXT        NOT NULL DEFAULT 'pending',
    included_sections TEXT[]    NOT NULL DEFAULT '{}',
    file_size_bytes BIGINT,
    checksum_sha256 TEXT,
    generated_by    TEXT,
    expires_at      TIMESTAMPTZ,
    completed_at    TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_data_exports_patient ON data_exports (patient_id);
CREATE INDEX idx_data_exports_status  ON data_exports (status);

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Retention Job Runs
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TABLE retention_job_runs (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    started_at          TIMESTAMPTZ NOT NULL,
    completed_at        TIMESTAMPTZ,
    dry_run             BOOLEAN     NOT NULL DEFAULT FALSE,
    status              TEXT        NOT NULL DEFAULT 'running',
    records_scanned     INT         NOT NULL DEFAULT 0,
    records_anonymized  INT         NOT NULL DEFAULT 0,
    records_archived    INT         NOT NULL DEFAULT 0,
    records_restricted  INT         NOT NULL DEFAULT 0,
    records_deleted     INT         NOT NULL DEFAULT 0,
    records_skipped     INT         NOT NULL DEFAULT 0,
    errors              INT         NOT NULL DEFAULT 0,
    error_details       TEXT,
    triggered_by        TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_retention_job_runs_status ON retention_job_runs (status);
CREATE INDEX idx_retention_job_runs_started ON retention_job_runs (started_at DESC);

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Breach Incident Log & Notification Tracker
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TABLE breach_incidents (
    id                      UUID              PRIMARY KEY DEFAULT gen_random_uuid(),
    title                   TEXT              NOT NULL,
    description             TEXT              NOT NULL,
    discovered_at           TIMESTAMPTZ       NOT NULL,
    reported_by             UUID              REFERENCES users (id) ON DELETE SET NULL,
    reported_by_name        TEXT,
    affected_data_categories TEXT[]           NOT NULL DEFAULT '{}',
    affected_patients_count INT,
    risk_level              dpa_breach_risk_level NOT NULL DEFAULT 'medium',
    containment_steps       TEXT,
    status                  dpa_breach_status NOT NULL DEFAULT 'detected',
    npc_notification_required   BOOLEAN       NOT NULL DEFAULT FALSE,
    npc_notification_deadline   TIMESTAMPTZ,
    npc_notified_at             TIMESTAMPTZ,
    npc_reference_number        TEXT,
    subject_notification_required BOOLEAN     NOT NULL DEFAULT FALSE,
    subject_notified_at           TIMESTAMPTZ,
    resolved_at             TIMESTAMPTZ,
    resolution_summary      TEXT,
    assigned_to             UUID              REFERENCES users (id) ON DELETE SET NULL,
    created_at              TIMESTAMPTZ       NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ       NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_breach_incidents_updated_at
    BEFORE UPDATE ON breach_incidents
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE INDEX idx_breach_status ON breach_incidents (status);
CREATE INDEX idx_breach_npc_deadline ON breach_incidents (npc_notification_deadline)
    WHERE npc_notification_required = TRUE AND npc_notified_at IS NULL;

CREATE TABLE breach_incident_timeline (
    id              UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    incident_id     UUID        NOT NULL REFERENCES breach_incidents (id) ON DELETE CASCADE,
    user_id         UUID        REFERENCES users (id) ON DELETE SET NULL,
    user_name       TEXT,
    action          TEXT        NOT NULL,
    details         TEXT,
    old_status      dpa_breach_status,
    new_status      dpa_breach_status,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_breach_timeline_incident ON breach_incident_timeline (incident_id, created_at);

-- ═══════════════════════════════════════════════════════════════════════════════
-- SEED DATA: DPA Processing Purposes (RA 10173 §12)
-- ═══════════════════════════════════════════════════════════════════════════════

INSERT INTO processing_purposes (id, code, name, description, data_categories, lawful_basis, consent_required, withdrawal_allowed, retention_days, sharing_recipients, sort_order) VALUES
(gen_random_uuid(), 'registration',
 'Patient Registration',
 'Collection and storage of personal information for patient identification and clinic records management.',
 ARRAY['name', 'date_of_birth', 'gender', 'contact_info', 'address', 'emergency_contact'],
 'contract', FALSE, FALSE, NULL, ARRAY['clinic_staff'], 1),
(gen_random_uuid(), 'dental_treatment',
 'Dental Treatment',
 'Processing of health and dental records for diagnosis, treatment planning, and clinical care delivery.',
 ARRAY['dental_history', 'medical_history', 'dental_chart', 'treatment_records', 'prescriptions', 'xrays'],
 'contract', FALSE, FALSE, NULL, ARRAY['treating_dentist', 'clinic_staff'], 2),
(gen_random_uuid(), 'appointment_reminders',
 'Appointment Reminders',
 'Sending appointment confirmations, reminders, and follow-up notifications via SMS or email.',
 ARRAY['name', 'contact_info', 'appointment_schedule'],
 'consent', TRUE, TRUE, NULL, ARRAY['clinic_staff', 'sms_provider'], 3),
(gen_random_uuid(), 'billing',
 'Billing & Payments',
 'Processing of financial transactions, invoice generation, and payment records.',
 ARRAY['name', 'contact_info', 'treatment_records', 'payment_info'],
 'contract', FALSE, FALSE, 3650, ARRAY['clinic_staff', 'payment_processor'], 4),
(gen_random_uuid(), 'hmo_insurance',
 'HMO / Insurance Claims',
 'Sharing of treatment and billing information with HMO providers or insurance companies for claims processing.',
 ARRAY['name', 'date_of_birth', 'treatment_records', 'dental_chart', 'billing_info'],
 'consent', TRUE, TRUE, 3650, ARRAY['hmo_provider', 'insurance_company'], 5),
(gen_random_uuid(), 'referrals_labs',
 'Referrals & Laboratory',
 'Sharing of clinical information with specialist referrals or dental laboratories.',
 ARRAY['name', 'dental_chart', 'treatment_records', 'xrays'],
 'consent', TRUE, TRUE, NULL, ARRAY['specialist_dentist', 'dental_laboratory'], 6),
(gen_random_uuid(), 'marketing',
 'Marketing & Promotions',
 'Sending promotional materials, newsletters, special offers, and clinic updates.',
 ARRAY['name', 'contact_info', 'email'],
 'consent', TRUE, TRUE, NULL, ARRAY['clinic_staff', 'marketing_platform'], 7),
(gen_random_uuid(), 'analytics_reporting',
 'Analytics & Reporting',
 'Anonymized or aggregated data analysis for clinic performance, quality improvement, and operational reporting.',
 ARRAY['treatment_records', 'appointment_data', 'billing_data'],
 'legitimate_interest', FALSE, TRUE, NULL, ARRAY['clinic_management'], 8),
(gen_random_uuid(), 'legal_audit',
 'Legal & Audit Retention',
 'Retention of records as required by Philippine law, professional regulations, and audit requirements.',
 ARRAY['all_patient_records', 'consent_records', 'billing_records', 'audit_logs'],
 'legal_obligation', FALSE, FALSE, 3650, ARRAY['regulatory_authority', 'legal_counsel'], 9);

-- ═══════════════════════════════════════════════════════════════════════════════
-- SEED DATA: Initial Privacy Notice (v1.0)
-- ═══════════════════════════════════════════════════════════════════════════════

INSERT INTO privacy_notices (id, version, title, body, is_active, published_at, created_at) VALUES
(gen_random_uuid(), '1.0', 'Privacy Notice',
'DATA PRIVACY NOTICE

In compliance with Republic Act No. 10173 (Data Privacy Act of 2012) and its Implementing Rules and Regulations, this clinic is committed to protecting your personal and sensitive personal information.

1. INFORMATION WE COLLECT
We collect personal information (name, contact details, address) and sensitive personal information (health/dental records, medical history) necessary for providing dental care services.

2. PURPOSE OF COLLECTION
Your information is collected and processed for: patient registration and identification, dental diagnosis and treatment, appointment management, billing and payment processing, and compliance with legal and regulatory requirements.

3. LAWFUL BASIS
We process your data under the following legal bases: performance of a contract (treatment agreement), your consent (where specifically required), compliance with legal obligations, and legitimate interests (clinic operations and quality improvement).

4. DATA SHARING
Your information may be shared with: treating dental professionals within this clinic, specialist referrals (with your consent), HMO/insurance providers (with your consent), dental laboratories (with your consent), and regulatory authorities (as required by law).

5. DATA RETENTION
We retain your records for the duration required by Philippine professional regulations and applicable laws. Financial records are retained for a minimum of 10 years as required by the BIR.

6. YOUR RIGHTS
Under RA 10173, you have the right to: be informed about how your data is processed, access your personal data, correct inaccurate data, object to processing, request erasure or blocking (subject to legal retention requirements), data portability, and lodge a complaint with the National Privacy Commission.

7. SECURITY MEASURES
We implement organizational, physical, and technical security measures to protect your personal information against unauthorized access, disclosure, alteration, or destruction.

8. CONTACT
For privacy-related concerns, contact our Data Protection Officer at the clinic reception or through our official communication channels.

This notice is effective as of the date of publication and may be updated from time to time. You will be notified of material changes.',
TRUE, NOW(), NOW());

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Data Sharing Agreements (§20(d))
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TYPE dsa_status AS ENUM ('draft', 'active', 'expired', 'terminated');

CREATE TABLE data_sharing_agreements (
    id                  UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    party_name          TEXT        NOT NULL,
    party_type          TEXT        NOT NULL DEFAULT 'processor',
    purpose_ids         UUID[]      NOT NULL DEFAULT '{}',
    data_categories     TEXT[]      NOT NULL DEFAULT '{}',
    lawful_basis        dpa_lawful_basis NOT NULL DEFAULT 'contract',
    status              dsa_status  NOT NULL DEFAULT 'draft',
    signed_date         DATE,
    effective_date      DATE,
    expiry_date         DATE,
    document_reference  TEXT,
    notes               TEXT,
    created_by          UUID        REFERENCES users (id) ON DELETE SET NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_data_sharing_agreements_updated_at
    BEFORE UPDATE ON data_sharing_agreements
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE INDEX idx_dsa_status ON data_sharing_agreements (status);
CREATE INDEX idx_dsa_party  ON data_sharing_agreements (party_name);

-- ═══════════════════════════════════════════════════════════════════════════════
-- DPA COMPLIANCE — Staff Privacy Notice Acknowledgements
-- ═══════════════════════════════════════════════════════════════════════════════

CREATE TABLE staff_privacy_acknowledgements (
    id                UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    privacy_notice_id UUID        NOT NULL REFERENCES privacy_notices (id),
    user_id           UUID        NOT NULL REFERENCES users (id),
    ip_address        TEXT,
    user_agent        TEXT,
    acknowledged_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_spa_user   ON staff_privacy_acknowledgements (user_id);
CREATE INDEX idx_spa_notice ON staff_privacy_acknowledgements (privacy_notice_id);
CREATE UNIQUE INDEX idx_spa_unique ON staff_privacy_acknowledgements (user_id, privacy_notice_id);

-- ═══════════════════════════════════════════════════════════════════════════════
-- SEED DATA: Staff Privacy Notice (v1.0)
-- ═══════════════════════════════════════════════════════════════════════════════

INSERT INTO privacy_notices (id, version, title, body, audience, is_active, published_at, created_at) VALUES
(gen_random_uuid(), '1.0', 'Staff Privacy Notice',
'STAFF DATA PRIVACY NOTICE

In compliance with Republic Act No. 10173 (Data Privacy Act of 2012) and its Implementing Rules and Regulations, this clinic is committed to protecting the personal information of its staff and employees.

1. INFORMATION WE COLLECT
We collect personal information necessary for employment: name, contact details, address, government IDs, bank details (for payroll), attendance records, and daily rate information.

2. PURPOSE OF COLLECTION
Your information is collected and processed for: employment administration, attendance tracking, payroll computation, performance management, and compliance with labor and tax regulations.

3. LAWFUL BASIS
We process your data under: performance of employment contract, compliance with legal obligations (DOLE, BIR, SSS, PhilHealth, Pag-IBIG), and legitimate interests (clinic operations).

4. DATA RETENTION
Employment records are retained for 5 years after separation as required by DOLE regulations. Tax-related records are retained for 10 years as required by the BIR.

5. YOUR RIGHTS
Under RA 10173, you have the right to: be informed, access your data, correct inaccuracies, object to processing, request erasure (subject to legal retention), data portability, and lodge a complaint with the NPC.

6. SECURITY
We implement organizational, physical, and technical security measures to protect your personal information.

7. CONTACT
For privacy-related concerns, contact the Data Protection Officer at the clinic.',
'staff', TRUE, NOW(), NOW());

-- ═══════════════════════════════════════════════════════════════════════════════
-- NOT IN THIS MIGRATION (must be handled externally):
--
-- • Owner user account — should be created by a provisioning script or
--   first-run admin setup flow, not hardcoded with a known password hash.
--   See deploy.sh or bootstrap.sh.
--
-- • Treatment catalogue — clinic-specific. Each clinic has different
--   procedures and pricing. Enter via Settings > Treatments.
--
-- • Inventory items — clinic-specific operational data.
--   Enter via Settings > Inventory.
-- ═══════════════════════════════════════════════════════════════════════════════

