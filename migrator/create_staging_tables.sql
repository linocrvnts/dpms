-- Staging tables for data migration from legacy system.
-- These hold raw scraped data before promotion into production tables.
-- All non-key columns are TEXT to preserve original values without transformation.

-- ── Patient slugs (master list) ───────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS staging_slugs (
    slug        TEXT PRIMARY KEY,
    scraped_at  TIMESTAMPTZ
);

-- ── Patient personal information ──────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS staging_patients (
    slug                            TEXT PRIMARY KEY,
    first_name                      TEXT,
    middle_name                     TEXT,
    last_name                       TEXT,
    nickname                        TEXT,
    date_of_birth                   TEXT,
    gender                          TEXT,
    civil_status                    TEXT,
    religion                        TEXT,
    nationality                     TEXT,
    home_address                    TEXT,
    home_number                     TEXT,
    mobile_number                   TEXT,
    email_address                   TEXT,
    fax_number                      TEXT,
    fb_url                          TEXT,
    company                         TEXT,
    occupation                      TEXT,
    office_number                   TEXT,
    school                          TEXT,
    school_year                     TEXT,
    referred_by                     TEXT,
    referred_by_contact_number      TEXT,
    emergency_contact_name          TEXT,
    emergency_contact_relationship  TEXT,
    emergency_contact_phone         TEXT,
    seeded_at                       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ── Patient notes ─────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS staging_notes (
    slug        TEXT PRIMARY KEY,
    notes       TEXT[] NOT NULL DEFAULT '{}',
    seeded_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ── Medical history ───────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS staging_medical_history (
    slug                        TEXT PRIMARY KEY,
    physician                   TEXT,
    specialty                   TEXT,
    office_address              TEXT,
    office_number               TEXT,
    good_health                 TEXT,
    medical_treatment           TEXT,
    medical_treatment_details   TEXT,
    illness_operation           TEXT,
    illness_operation_details   TEXT,
    hospitalized                TEXT,
    hospitalized_details        TEXT,
    medication                  TEXT,
    medication_details          TEXT,
    tobacco                     TEXT,
    drugs                       TEXT,
    allergies                   TEXT,
    allergies_details           TEXT,
    bleeding_time               TEXT,
    pregnant                    TEXT,
    nursing                     TEXT,
    pills                       TEXT,
    blood_type                  TEXT,
    blood_pressure              TEXT,
    diseases                    TEXT,
    diseases_details            TEXT,
    seeded_at                   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ── Attachments ───────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS staging_attachments (
    slug            TEXT PRIMARY KEY,
    urls            TEXT[] NOT NULL DEFAULT '{}',
    descriptions    TEXT[] NOT NULL DEFAULT '{}',
    seeded_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
