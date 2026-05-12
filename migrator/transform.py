"""
transform.py — Direct database ETL from staging tables to production tables.

Reads from STAGING_DATABASE_URL, transforms data, writes to TARGET_DATABASE_URL.
Produces slug_map.json as a byproduct for downstream use.

Domains:
    patients         — staging_patients → patients
    medical_history  — staging_medical_history → patient_medical_history
    notes            — staging_notes → patient_notes
    attachments      — staging_attachments → patient_attachments (DB records only)
    duplicates       — post-pass: flag suspected_duplicate on matching patients
    all              — runs all of the above in order

Usage:
    python3 transform.py patients
    python3 transform.py medical_history
    python3 transform.py notes
    python3 transform.py attachments
    python3 transform.py duplicates
    python3 transform.py all
    python3 transform.py all --dry-run
    python3 transform.py patients --slug SomeSlug

Environment (.env):
    STAGING_DATABASE_URL=postgres://user:pass@host:5432/staging_db
    TARGET_DATABASE_URL=postgres://user:pass@host:5432/production_db
"""

import argparse
import json
import logging
import mimetypes
import os
import re
import sys
import uuid
from datetime import datetime
from pathlib import Path
from typing import Optional
from urllib.parse import unquote, urlparse

import psycopg2
import psycopg2.extras
from dotenv import load_dotenv

load_dotenv()

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("transform")

# ── Database connections ───────────────────────────────────────────────────────


def get_staging_conn():
    """Connect to the staging (source) database."""
    url = os.environ.get("STAGING_DATABASE_URL")
    if not url:
        raise RuntimeError("STAGING_DATABASE_URL not set. Add it to .env.")
    conn = psycopg2.connect(url)
    log.info("Staging DB: %s", url.rsplit("@", 1)[-1] if "@" in url else url)
    return conn


def get_target_conn():
    """Connect to the target (production) database."""
    url = os.environ.get("TARGET_DATABASE_URL")
    if not url:
        raise RuntimeError("TARGET_DATABASE_URL not set. Add it to .env.")
    conn = psycopg2.connect(url)
    log.info("Target DB: %s", url.rsplit("@", 1)[-1] if "@" in url else url)
    return conn


# ── Value normalisation ────────────────────────────────────────────────────────


def blank_to_none(value):
    """Strip, collapse double spaces, return None for empty strings."""
    if value is None:
        return None
    value = value.strip()
    value = re.sub(r"\s{2,}", " ", value)
    return value if value else None


def clean_name(value):
    """Proper-case a name field."""
    val = blank_to_none(value)
    if val is None:
        return None
    return val.title()


def clean_email(value):
    """Lowercase an email field."""
    val = blank_to_none(value)
    if val is None:
        return None
    return val.lower()


def normalise_gender(raw):
    """Map raw gender string to PostgreSQL enum value."""
    val = blank_to_none(raw)
    if val is None:
        return None
    mapping = {
        "male": "male",
        "female": "female",
        "m": "male",
        "f": "female",
        "other": "other",
    }
    return mapping.get(val.lower())


def normalise_civil_status(raw):
    """Map raw civil status string to PostgreSQL enum value."""
    val = blank_to_none(raw)
    if val is None:
        return None
    mapping = {
        "single": "single",
        "married": "married",
        "widowed": "widowed",
        "separated": "separated",
        "divorced": "divorced",
        "annulled": "annulled",
    }
    return mapping.get(val.lower())


def normalise_date(raw):
    """Accept common date formats and return YYYY-MM-DD or None."""
    val = blank_to_none(raw)
    if val is None:
        return None

    for fmt in ("%Y-%m-%d", "%m/%d/%Y", "%d/%m/%Y", "%m-%d-%Y", "%d-%m-%Y"):
        try:
            return datetime.strptime(val, fmt).strftime("%Y-%m-%d")
        except ValueError:
            continue

    log.warning("Unparseable date: %s — skipping", val)
    return None


def yes_no_to_bool(value):
    """Convert 'Yes'/'No' strings to bool. Returns None for blank/unknown."""
    val = blank_to_none(value)
    if val is None:
        return None
    lower = val.lower()
    if lower == "yes":
        return True
    if lower == "no":
        return False
    return None


def normalize_name_for_dedup(value):
    """Normalize a name for duplicate detection (lowercase, strip accents, etc.)."""
    val = blank_to_none(value)
    if val is None:
        return None
    return val.lower().strip()


# ── Allergy mapping ───────────────────────────────────────────────────────────

ALLERGY_FIELD_MAP = {
    "local anesthetic (ex.lidocaine)": "allergic_local_anesthetic",
    "penicillin antibiotics": "allergic_penicillin",
    "antibiotics": "allergic_antibiotics",
    "sulfa drugs": "allergic_sulfa_drugs",
    "aspirin": "allergic_aspirin",
    "latex": "allergic_latex",
}


def parse_allergies(raw):
    """Parse comma-separated allergy labels into individual boolean fields."""
    result = {field: False for field in ALLERGY_FIELD_MAP.values()}
    val = blank_to_none(raw)
    if val is None:
        return result

    for label in val.split(","):
        label_lower = label.strip().lower()
        field = ALLERGY_FIELD_MAP.get(label_lower)
        if field:
            result[field] = True
        elif label_lower:
            log.warning("Unknown allergy label: %s", label.strip())

    return result


# ── Condition (disease) mapping ───────────────────────────────────────────────

CONDITION_KEY_MAP = {
    "high blood pressure": "high_blood_pressure",
    "low blood pressure": "low_blood_pressure",
    "epilepsy or convulsions": "epilepsy_convulsions",
    "aids or hiv": "aids_hiv",
    "sexually transmitted disease": "sexually_transmitted_disease",
    "stomach troubles or ulcers": "stomach_troubles_ulcers",
    "fainting seizure": "fainting_seizure",
    "rapid weight loss": "rapid_weight_loss",
    "radiation therapy": "radiation_therapy",
    "joint replacement or implant": "joint_replacement_implant",
    "heart surgery": "heart_surgery",
    "heart attack": "heart_attack",
    "thyroid problem": "thyroid_problem",
    "heart disease": "heart_disease",
    "heart murmur": "heart_murmur",
    "hepatitis or liver disease": "hepatitis_liver_disease",
    "rheumatic fever": "rheumatic_fever",
    "hay fever or allergies": "hay_fever_allergies",
    "respiratory problems": "respiratory_problems",
    "hepatitis or jaundice": "hepatitis_jaundice",
    "tuberculosis": "tuberculosis",
    "swollen ankles": "swollen_ankles",
    "kidney disease": "kidney_disease",
    "diabetes": "diabetes",
    "chest pain": "chest_pain",
    "stroke": "stroke",
    "cancer or tumors": "cancer_tumors",
    "anemia": "anemia",
    "angina": "angina",
    "asthma": "asthma",
    "emphysema": "emphysema",
    "emphysemia": "emphysema",
    "bleeding problems": "bleeding_problems",
    "head injuries": "head_injuries",
    "arthritis or rheumatism": "arthritis_rheumatism",
}


def parse_conditions(raw):
    """Parse comma-separated disease labels into a list of condition keys."""
    val = blank_to_none(raw)
    if val is None:
        return []

    conditions = []
    for label in val.split(","):
        label_lower = label.strip().lower()
        key = CONDITION_KEY_MAP.get(label_lower)
        if key:
            conditions.append(key)
        elif label_lower:
            log.warning("Unknown condition label: %s", label.strip())

    return conditions


# ── Slug map ───────────────────────────────────────────────────────────────────

SLUG_MAP_PATH = Path(__file__).parent / "slug_map.json"


def load_slug_map():
    """Load existing slug_map.json or return empty dict."""
    if SLUG_MAP_PATH.exists():
        with open(SLUG_MAP_PATH, encoding="utf-8") as f:
            return json.load(f)
    return {}


def save_slug_map(slug_map):
    """Persist slug_map.json."""
    with open(SLUG_MAP_PATH, "w", encoding="utf-8") as f:
        json.dump(slug_map, f, indent=2)


# ═══════════════════════════════════════════════════════════════════════════════
# TRANSFORM: Patients
# ═══════════════════════════════════════════════════════════════════════════════


def transform_patients(staging_conn, target_conn, dry_run=False, slug_filter=None):
    """Transform staging_patients → patients table."""
    log.info("── Transform: Patients ──────────────────────────────────────")

    with staging_conn.cursor(cursor_factory=psycopg2.extras.DictCursor) as cur:
        if slug_filter:
            cur.execute("SELECT * FROM staging_patients WHERE slug = %s", (slug_filter,))
        else:
            cur.execute("SELECT * FROM staging_patients ORDER BY slug")
        rows = cur.fetchall()

    log.info("Staging rows: %d", len(rows))

    if not rows:
        log.info("Nothing to transform.")
        return {}

    slug_map = load_slug_map()

    # Validate existing slug_map entries against target DB
    # (handles case where slug_map was generated by a different tool/target)
    if slug_map and not dry_run:
        with target_conn.cursor() as tcur:
            tcur.execute("SELECT id::text FROM patients")
            existing_ids = {r[0] for r in tcur.fetchall()}

        stale_slugs = [s for s, pid in slug_map.items() if pid not in existing_ids]
        if stale_slugs:
            log.warning(
                "slug_map has %d entries pointing to non-existent patients in target DB — "
                "clearing stale entries (will re-insert).",
                len(stale_slugs),
            )
            for s in stale_slugs:
                del slug_map[s]

    failures = []  # list of (slug, reason)
    created = 0
    updated = 0
    skipped = 0

    for row in rows:
        slug = row["slug"]
        first_name = clean_name(row["first_name"])
        last_name = clean_name(row["last_name"])
        dob = normalise_date(row["date_of_birth"])
        gender = normalise_gender(row["gender"])

        # Validate required fields
        if not first_name or not last_name or not dob:
            missing = []
            if not first_name:
                missing.append("first_name")
            if not last_name:
                missing.append("last_name")
            if not dob:
                missing.append("date_of_birth")
            reason = f"missing required: {', '.join(missing)}"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped += 1
            continue

        if not gender:
            gender = "other"

        middle_name = clean_name(row["middle_name"])
        nickname = clean_name(row["nickname"])
        civil_status = normalise_civil_status(row["civil_status"])
        religion = blank_to_none(row["religion"])
        nationality = blank_to_none(row["nationality"])
        address = blank_to_none(row["home_address"])
        phone = blank_to_none(row["mobile_number"])
        email = clean_email(row["email_address"])
        emergency_contact_name = clean_name(row["emergency_contact_name"])
        emergency_contact_relationship = blank_to_none(row["emergency_contact_relationship"])
        emergency_contact_phone = blank_to_none(row["emergency_contact_phone"])
        school = blank_to_none(row["school"])
        company = blank_to_none(row["company"])
        occupation = blank_to_none(row["occupation"])
        office_phone = blank_to_none(row["office_number"])
        referred_by_name = clean_name(row["referred_by"])
        referred_by_phone = blank_to_none(row["referred_by_contact_number"])

        if dry_run:
            log.info("[%s]: %s %s (%s) — would insert/update", slug, first_name, last_name, dob)
            continue

        with target_conn.cursor() as tcur:
            try:
                tcur.execute("SAVEPOINT sp_patient")
                # Check if this slug was already migrated
                if slug in slug_map:
                    # Update existing patient
                    patient_id = slug_map[slug]
                    tcur.execute(
                        """
                        UPDATE patients SET
                            first_name = %s, middle_name = %s, last_name = %s,
                            nickname = %s, date_of_birth = %s, gender = %s,
                            civil_status = %s, religion = %s, nationality = %s,
                            address = %s, phone = %s, email = %s,
                            emergency_contact_name = %s, emergency_contact_relationship = %s,
                            emergency_contact_phone = %s,
                            school = %s, company = %s, occupation = %s, office_phone = %s,
                            referred_by_name = %s, referred_by_phone = %s,
                            normalized_first_name = %s, normalized_middle_name = %s,
                            normalized_last_name = %s
                        WHERE id = %s
                        """,
                        (
                            first_name, middle_name, last_name,
                            nickname, dob, gender,
                            civil_status, religion, nationality,
                            address, phone, email,
                            emergency_contact_name, emergency_contact_relationship,
                            emergency_contact_phone,
                            school, company, occupation, office_phone,
                            referred_by_name, referred_by_phone,
                            normalize_name_for_dedup(first_name),
                            normalize_name_for_dedup(middle_name),
                            normalize_name_for_dedup(last_name),
                            patient_id,
                        ),
                    )
                    updated += 1
                    log.info("[%s]: updated → %s", slug, patient_id)
                else:
                    # Insert new patient
                    tcur.execute(
                        """
                        INSERT INTO patients (
                            first_name, middle_name, last_name, nickname,
                            date_of_birth, gender, civil_status, religion, nationality,
                            address, phone, email,
                            emergency_contact_name, emergency_contact_relationship,
                            emergency_contact_phone,
                            school, company, occupation, office_phone,
                            referred_by_name, referred_by_phone,
                            normalized_first_name, normalized_middle_name, normalized_last_name,
                            status
                        ) VALUES (
                            %s, %s, %s, %s,
                            %s, %s, %s, %s, %s,
                            %s, %s, %s,
                            %s, %s, %s,
                            %s, %s, %s, %s,
                            %s, %s,
                            %s, %s, %s,
                            'active'
                        )
                        RETURNING id
                        """,
                        (
                            first_name, middle_name, last_name, nickname,
                            dob, gender, civil_status, religion, nationality,
                            address, phone, email,
                            emergency_contact_name, emergency_contact_relationship,
                            emergency_contact_phone,
                            school, company, occupation, office_phone,
                            referred_by_name, referred_by_phone,
                            normalize_name_for_dedup(first_name),
                            normalize_name_for_dedup(middle_name),
                            normalize_name_for_dedup(last_name),
                        ),
                    )
                    patient_id = tcur.fetchone()[0]
                    slug_map[slug] = str(patient_id)
                    created += 1
                    log.info("[%s]: created → %s", slug, patient_id)
                tcur.execute("RELEASE SAVEPOINT sp_patient")
            except Exception as exc:
                tcur.execute("ROLLBACK TO SAVEPOINT sp_patient")
                reason = str(exc).strip()
                log.error("[%s]: DB error — %s", slug, reason)
                failures.append((slug, reason))
                skipped += 1

    if not dry_run:
        target_conn.commit()
        save_slug_map(slug_map)

    # Write failures to log file
    if failures:
        failures_path = Path(__file__).parent / "transform_patients_failures.txt"
        with open(failures_path, "w", encoding="utf-8") as f:
            f.write(f"# Patient transform failures — {datetime.now().isoformat()}\n")
            f.write(f"# Total: {len(failures)}\n\n")
            for slug, reason in failures:
                f.write(f"{slug}\t{reason}\n")
        log.info("Failures written to %s", failures_path)

    log.info("✓ Patients done. Created: %d, Updated: %d, Skipped: %d", created, updated, skipped)
    return slug_map


# ═══════════════════════════════════════════════════════════════════════════════
# POST-PASS: Duplicate Patient Detection
# ═══════════════════════════════════════════════════════════════════════════════


def detect_duplicate_patients(target_conn, dry_run=False):
    """Post-pass: detect suspected duplicates among migrated patients.

    Populates the patient_duplicate_candidates table and flags patients with
    suspected_duplicate = TRUE.

    Matching criteria (any match creates a candidate row):
      1. Same normalized (last_name + first_name + date_of_birth) — confidence 0.95
      2. Same non-null email (case-insensitive) — confidence 0.80
      3. Same non-null phone (whitespace-stripped) — confidence 0.60

    Respects patient_duplicate_exclusions — pairs previously marked as
    not-duplicate by a reviewer are skipped.

    Produces transform_duplicates_report.txt as a local summary.
    """
    log.info("── Post-pass: Duplicate Detection ─────────────────────────────")

    # Load exclusions so we don't re-insert pairs already reviewed
    exclusions = set()
    with target_conn.cursor() as cur:
        cur.execute("SELECT patient_id_low::text, patient_id_high::text FROM patient_duplicate_exclusions")
        for row in cur.fetchall():
            exclusions.add((row[0], row[1]))
    log.info("Loaded %d exclusion pair(s).", len(exclusions))

    def is_excluded(id_a, id_b):
        low, high = (str(id_a), str(id_b)) if str(id_a) < str(id_b) else (str(id_b), str(id_a))
        return (low, high) in exclusions

    with target_conn.cursor(cursor_factory=psycopg2.extras.DictCursor) as cur:
        # ── Match 1: same last + first + DOB ──────────────────────────────────
        cur.execute("""
            SELECT a.id AS id_a, b.id AS id_b
            FROM patients a
            JOIN patients b
              ON a.normalized_last_name = b.normalized_last_name
             AND a.normalized_first_name = b.normalized_first_name
             AND a.date_of_birth = b.date_of_birth
             AND a.id < b.id
            WHERE a.status NOT IN ('archived', 'merged')
              AND b.status NOT IN ('archived', 'merged')
        """)
        name_dob_matches = cur.fetchall()
        log.info("Name+DOB matches (first+last+dob): %d pair(s)", len(name_dob_matches))

        # ── Match 2: same last name + DOB (different first name) ──────────────
        cur.execute("""
            SELECT a.id AS id_a, b.id AS id_b
            FROM patients a
            JOIN patients b
              ON a.normalized_last_name = b.normalized_last_name
             AND a.date_of_birth = b.date_of_birth
             AND a.id < b.id
             AND (a.normalized_first_name IS DISTINCT FROM b.normalized_first_name)
            WHERE a.status NOT IN ('archived', 'merged')
              AND b.status NOT IN ('archived', 'merged')
        """)
        last_dob_matches = cur.fetchall()
        log.info("Last+DOB matches (different first): %d pair(s)", len(last_dob_matches))

        # ── Match 3: same email ───────────────────────────────────────────────
        cur.execute("""
            SELECT a.id AS id_a, b.id AS id_b
            FROM patients a
            JOIN patients b
              ON LOWER(a.email) = LOWER(b.email)
             AND a.id < b.id
            WHERE a.email IS NOT NULL
              AND b.email IS NOT NULL
              AND a.status NOT IN ('archived', 'merged')
              AND b.status NOT IN ('archived', 'merged')
        """)
        email_matches = cur.fetchall()
        log.info("Email matches: %d pair(s)", len(email_matches))

        # ── Match 4: same phone (strip spaces) ───────────────────────────────
        cur.execute("""
            SELECT a.id AS id_a, b.id AS id_b
            FROM patients a
            JOIN patients b
              ON REPLACE(a.phone, ' ', '') = REPLACE(b.phone, ' ', '')
             AND a.id < b.id
            WHERE a.phone IS NOT NULL
              AND b.phone IS NOT NULL
              AND a.status NOT IN ('archived', 'merged')
              AND b.status NOT IN ('archived', 'merged')
        """)
        phone_matches = cur.fetchall()
        log.info("Phone matches: %d pair(s)", len(phone_matches))

    # Build candidate list: (source_id, matched_id, confidence, reason)
    # Scoring matches the backend's additive system (0–100):
    #   name_match (first+last): +40, last_name_match (last only): +20,
    #   dob_match: +30, phone_match: +20, email_match: +10
    candidates = {}  # key: (low_id, high_id) → {score, reasons[]}

    for row in name_dob_matches:
        pair = (str(row["id_a"]), str(row["id_b"]))
        if is_excluded(*pair):
            continue
        entry = candidates.setdefault(pair, {"score": 0.0, "reasons": []})
        if "name_match" not in entry["reasons"]:
            entry["score"] += 40.0
            entry["reasons"].append("name_match")
        if "dob_match" not in entry["reasons"]:
            entry["score"] += 30.0
            entry["reasons"].append("dob_match")

    for row in last_dob_matches:
        pair = (str(row["id_a"]), str(row["id_b"]))
        if is_excluded(*pair):
            continue
        entry = candidates.setdefault(pair, {"score": 0.0, "reasons": []})
        if "last_name_match" not in entry["reasons"] and "name_match" not in entry["reasons"]:
            entry["score"] += 20.0
            entry["reasons"].append("last_name_match")
        if "dob_match" not in entry["reasons"]:
            entry["score"] += 30.0
            entry["reasons"].append("dob_match")

    for row in email_matches:
        pair = (str(row["id_a"]), str(row["id_b"]))
        if is_excluded(*pair):
            continue
        entry = candidates.setdefault(pair, {"score": 0.0, "reasons": []})
        if "email_match" not in entry["reasons"]:
            entry["score"] += 10.0
            entry["reasons"].append("email_match")

    for row in phone_matches:
        pair = (str(row["id_a"]), str(row["id_b"]))
        if is_excluded(*pair):
            continue
        entry = candidates.setdefault(pair, {"score": 0.0, "reasons": []})
        if "phone_match" not in entry["reasons"]:
            entry["score"] += 20.0
            entry["reasons"].append("phone_match")

    # Filter out candidates below the backend's minimum threshold (20)
    candidates = {k: v for k, v in candidates.items() if v["score"] >= 20.0}

    log.info("Candidate pairs (after exclusions): %d", len(candidates))

    if not candidates:
        log.info("✓ No duplicates detected.")
        return

    flagged_ids = set()
    for (id_a, id_b) in candidates:
        flagged_ids.add(id_a)
        flagged_ids.add(id_b)

    log.info("Total unique patients to flag: %d", len(flagged_ids))

    if dry_run:
        log.info("Dry run — would insert %d candidate pair(s) and flag %d patient(s).",
                 len(candidates), len(flagged_ids))
    else:
        with target_conn.cursor() as tcur:
            # Clear previous migration-generated candidates (status = 'pending' with no reviewer)
            tcur.execute(
                "DELETE FROM patient_duplicate_candidates WHERE status = 'pending' AND reviewed_by IS NULL"
            )
            deleted = tcur.rowcount
            if deleted:
                log.info("Cleared %d previous migration-generated candidate(s).", deleted)

            # Insert new candidates
            inserted = 0
            for (id_a, id_b), data in candidates.items():
                reason = ", ".join(data["reasons"])
                try:
                    tcur.execute(
                        """
                        INSERT INTO patient_duplicate_candidates
                            (source_patient_id, matched_patient_id, confidence_score, match_reason, status)
                        VALUES (%s, %s, %s::NUMERIC, %s, 'pending')
                        ON CONFLICT (LEAST(source_patient_id, matched_patient_id),
                                     GREATEST(source_patient_id, matched_patient_id))
                            WHERE status = 'pending'
                        DO UPDATE SET
                            confidence_score = GREATEST(
                                patient_duplicate_candidates.confidence_score, EXCLUDED.confidence_score
                            ),
                            match_reason = EXCLUDED.match_reason
                        """,
                        (id_a, id_b, data["score"], reason),
                    )
                    inserted += 1
                except Exception as exc:
                    log.warning("Failed to insert candidate (%s, %s): %s", id_a, id_b, exc)

            log.info("Inserted/updated %d candidate pair(s).", inserted)

            # Reset suspected_duplicate flag, then set for flagged patients
            tcur.execute("UPDATE patients SET suspected_duplicate = FALSE WHERE suspected_duplicate = TRUE")
            reset_count = tcur.rowcount
            if reset_count:
                log.info("Reset suspected_duplicate on %d previously-flagged patient(s).", reset_count)

            tcur.execute(
                "UPDATE patients SET suspected_duplicate = TRUE WHERE id = ANY(%s::uuid[])",
                (list(flagged_ids),),
            )
            log.info("Flagged %d patient(s) as suspected_duplicate.", tcur.rowcount)

        target_conn.commit()

    # Write local report
    report_path = Path(__file__).parent / "transform_duplicates_report.txt"
    with open(report_path, "w", encoding="utf-8") as f:
        f.write(f"# Duplicate patient detection report — {datetime.now().isoformat()}\n")
        f.write(f"# Total candidate pairs: {len(candidates)}\n")
        f.write(f"# Unique patients flagged: {len(flagged_ids)}\n")
        f.write("#\n")
        f.write("# FORMAT: SOURCE_ID\\tMATCHED_ID\\tSCORE\\tREASONS\n\n")
        for (id_a, id_b), data in sorted(candidates.items()):
            reason = ", ".join(data["reasons"])
            f.write(f"{id_a}\t{id_b}\t{data['score']:.1f}\t{reason}\n")

    log.info("Report written to %s", report_path)
    log.info("✓ Duplicate detection done.")


# ═══════════════════════════════════════════════════════════════════════════════
# TRANSFORM: Medical History
# ═══════════════════════════════════════════════════════════════════════════════


def transform_medical_history(staging_conn, target_conn, dry_run=False, slug_filter=None):
    """Transform staging_medical_history → patient_medical_history table."""
    log.info("── Transform: Medical History ──────────────────────────────")

    slug_map = load_slug_map()
    if not slug_map:
        log.error("slug_map.json is empty — run 'patients' transform first.")
        return

    with staging_conn.cursor(cursor_factory=psycopg2.extras.DictCursor) as cur:
        if slug_filter:
            cur.execute("SELECT * FROM staging_medical_history WHERE slug = %s", (slug_filter,))
        else:
            cur.execute("SELECT * FROM staging_medical_history ORDER BY slug")
        rows = cur.fetchall()

    log.info("Staging rows: %d", len(rows))

    if not rows:
        log.info("Nothing to transform.")
        return

    upserted = 0
    skipped = 0
    failures = []  # list of (slug, reason)

    # Pre-fetch existing patient IDs in target DB to avoid FK violations
    existing_patient_ids = set()
    if not dry_run:
        with target_conn.cursor() as tcur:
            tcur.execute("SELECT id::text FROM patients")
            existing_patient_ids = {r[0] for r in tcur.fetchall()}
        log.info("Found %d patient(s) in target database.", len(existing_patient_ids))

    for row in rows:
        slug = row["slug"]

        if slug not in slug_map:
            reason = "not in slug_map"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped += 1
            continue

        patient_id = slug_map[slug]

        # Verify patient exists in target database
        if not dry_run and patient_id not in existing_patient_ids:
            reason = f"patient {patient_id} not found in target database"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped += 1
            continue

        # Check if all fields are blank
        data_fields = [k for k in row.keys() if k not in ("slug", "seeded_at")]
        if all(blank_to_none(row[k]) is None for k in data_fields):
            log.debug("[%s]: all fields blank — skipped", slug)
            skipped += 1
            continue

        # Parse allergies and conditions
        allergy_fields = parse_allergies(row["allergies"])
        conditions = parse_conditions(row["diseases"])
        conditions_json = json.dumps(conditions)

        if dry_run:
            log.info("[%s]: → %s — would upsert", slug, patient_id)
            continue

        with target_conn.cursor() as tcur:
            try:
                tcur.execute("SAVEPOINT sp_medical")
                tcur.execute(
                    """
                    INSERT INTO patient_medical_history (
                        patient_id,
                        physician_name, physician_specialty, physician_address, physician_contact,
                        in_good_health, under_medical_treatment, treatment_condition,
                        has_serious_illness, illness_details,
                        has_been_hospitalized, hospitalization_details,
                        taking_medications, medications_list,
                        uses_tobacco, uses_drugs_alcohol,
                        allergic_local_anesthetic, allergic_penicillin, allergic_antibiotics,
                        allergic_sulfa_drugs, allergic_aspirin, allergic_latex,
                        allergies_other,
                        bleeding_time, blood_type, blood_pressure,
                        is_pregnant, is_nursing, on_birth_control,
                        conditions, conditions_other
                    ) VALUES (
                        %s,
                        %s, %s, %s, %s,
                        %s, %s, %s,
                        %s, %s,
                        %s, %s,
                        %s, %s,
                        %s, %s,
                        %s, %s, %s,
                        %s, %s, %s,
                        %s,
                        %s, %s, %s,
                        %s, %s, %s,
                        %s, %s
                    )
                    ON CONFLICT (patient_id) DO UPDATE SET
                        physician_name = EXCLUDED.physician_name,
                        physician_specialty = EXCLUDED.physician_specialty,
                        physician_address = EXCLUDED.physician_address,
                        physician_contact = EXCLUDED.physician_contact,
                        in_good_health = EXCLUDED.in_good_health,
                        under_medical_treatment = EXCLUDED.under_medical_treatment,
                        treatment_condition = EXCLUDED.treatment_condition,
                        has_serious_illness = EXCLUDED.has_serious_illness,
                        illness_details = EXCLUDED.illness_details,
                        has_been_hospitalized = EXCLUDED.has_been_hospitalized,
                        hospitalization_details = EXCLUDED.hospitalization_details,
                        taking_medications = EXCLUDED.taking_medications,
                        medications_list = EXCLUDED.medications_list,
                        uses_tobacco = EXCLUDED.uses_tobacco,
                        uses_drugs_alcohol = EXCLUDED.uses_drugs_alcohol,
                        allergic_local_anesthetic = EXCLUDED.allergic_local_anesthetic,
                        allergic_penicillin = EXCLUDED.allergic_penicillin,
                        allergic_antibiotics = EXCLUDED.allergic_antibiotics,
                        allergic_sulfa_drugs = EXCLUDED.allergic_sulfa_drugs,
                        allergic_aspirin = EXCLUDED.allergic_aspirin,
                        allergic_latex = EXCLUDED.allergic_latex,
                        allergies_other = EXCLUDED.allergies_other,
                        bleeding_time = EXCLUDED.bleeding_time,
                        blood_type = EXCLUDED.blood_type,
                        blood_pressure = EXCLUDED.blood_pressure,
                        is_pregnant = EXCLUDED.is_pregnant,
                        is_nursing = EXCLUDED.is_nursing,
                        on_birth_control = EXCLUDED.on_birth_control,
                        conditions = EXCLUDED.conditions,
                        conditions_other = EXCLUDED.conditions_other
                    """,
                    (
                        patient_id,
                        blank_to_none(row["physician"]),
                        blank_to_none(row["specialty"]),
                        blank_to_none(row["office_address"]),
                        blank_to_none(row["office_number"]),
                        yes_no_to_bool(row["good_health"]),
                        yes_no_to_bool(row["medical_treatment"]),
                        blank_to_none(row["medical_treatment_details"]),
                        yes_no_to_bool(row["illness_operation"]),
                        blank_to_none(row["illness_operation_details"]),
                        yes_no_to_bool(row["hospitalized"]),
                        blank_to_none(row["hospitalized_details"]),
                        yes_no_to_bool(row["medication"]),
                        blank_to_none(row["medication_details"]),
                        yes_no_to_bool(row["tobacco"]),
                        yes_no_to_bool(row["drugs"]),
                        allergy_fields["allergic_local_anesthetic"],
                        allergy_fields["allergic_penicillin"],
                        allergy_fields["allergic_antibiotics"],
                        allergy_fields["allergic_sulfa_drugs"],
                        allergy_fields["allergic_aspirin"],
                        allergy_fields["allergic_latex"],
                        blank_to_none(row["allergies_details"]),
                        blank_to_none(row["bleeding_time"]),
                        blank_to_none(row["blood_type"]),
                        blank_to_none(row["blood_pressure"]),
                        yes_no_to_bool(row["pregnant"]),
                        yes_no_to_bool(row["nursing"]),
                        yes_no_to_bool(row["pills"]),
                        conditions_json,
                        blank_to_none(row["diseases_details"]),
                    ),
                )
                tcur.execute("RELEASE SAVEPOINT sp_medical")
                upserted += 1
                log.info("[%s]: upserted → %s", slug, patient_id)
            except Exception as exc:
                tcur.execute("ROLLBACK TO SAVEPOINT sp_medical")
                reason = str(exc).strip()
                log.error("[%s]: DB error — %s", slug, reason)
                failures.append((slug, reason))
                skipped += 1

    if not dry_run:
        target_conn.commit()

    # Write failures to log file
    if failures:
        failures_path = Path(__file__).parent / "transform_medical_history_failures.txt"
        with open(failures_path, "w", encoding="utf-8") as f:
            f.write(f"# Medical history transform failures — {datetime.now().isoformat()}\n")
            f.write(f"# Total: {len(failures)}\n\n")
            for slug, reason in failures:
                f.write(f"{slug}\t{reason}\n")
        log.info("Failures written to %s", failures_path)

    log.info("✓ Medical history done. Upserted: %d, Skipped: %d", upserted, skipped)


# ═══════════════════════════════════════════════════════════════════════════════
# TRANSFORM: Notes
# ═══════════════════════════════════════════════════════════════════════════════


def transform_notes(staging_conn, target_conn, dry_run=False, slug_filter=None):
    """Transform staging_notes → patient_notes table."""
    log.info("── Transform: Notes ─────────────────────────────────────────")

    slug_map = load_slug_map()
    if not slug_map:
        log.error("slug_map.json is empty — run 'patients' transform first.")
        return

    with staging_conn.cursor(cursor_factory=psycopg2.extras.DictCursor) as cur:
        if slug_filter:
            cur.execute("SELECT * FROM staging_notes WHERE slug = %s", (slug_filter,))
        else:
            cur.execute("SELECT * FROM staging_notes ORDER BY slug")
        rows = cur.fetchall()

    log.info("Staging rows: %d", len(rows))

    if not rows:
        log.info("Nothing to transform.")
        return

    created = 0
    skipped_slugs = 0
    skipped_empty = 0
    failures = []  # list of (slug, reason)

    # Pre-fetch existing patient IDs in target DB to avoid FK violations
    existing_patient_ids = set()
    if not dry_run:
        with target_conn.cursor() as tcur:
            tcur.execute("SELECT id::text FROM patients")
            existing_patient_ids = {r[0] for r in tcur.fetchall()}

    for row in rows:
        slug = row["slug"]
        notes = row["notes"]  # TEXT[] array

        if slug not in slug_map:
            reason = "not in slug_map"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped_slugs += 1
            continue

        if not notes:
            skipped_empty += 1
            continue

        patient_id = slug_map[slug]

        # Verify patient exists in target database
        if not dry_run and patient_id not in existing_patient_ids:
            reason = f"patient {patient_id} not found in target database"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped_slugs += 1
            continue

        if dry_run:
            log.info("[%s]: → %s — %d note(s) would be inserted", slug, patient_id, len(notes))
            continue

        with target_conn.cursor() as tcur:
            try:
                tcur.execute("SAVEPOINT sp_notes")
                # Delete existing notes for this patient to avoid duplicates on re-run
                tcur.execute(
                    "DELETE FROM patient_notes WHERE patient_id = %s AND created_by IS NULL",
                    (patient_id,),
                )

                for note_content in notes:
                    content = blank_to_none(note_content)
                    if not content:
                        continue

                    # Truncate if too long
                    if len(content) > 5000:
                        content = content[:5000]

                    tcur.execute(
                        """
                        INSERT INTO patient_notes (patient_id, content)
                        VALUES (%s, %s)
                        """,
                        (patient_id, content),
                    )
                    created += 1

                tcur.execute("RELEASE SAVEPOINT sp_notes")
                log.info("[%s]: inserted %d note(s)", slug, len([n for n in notes if blank_to_none(n)]))
            except Exception as exc:
                tcur.execute("ROLLBACK TO SAVEPOINT sp_notes")
                reason = str(exc).strip()
                log.error("[%s]: DB error — %s", slug, reason)
                failures.append((slug, reason))
                skipped_slugs += 1

    if not dry_run:
        target_conn.commit()

    # Write failures to log file
    if failures:
        failures_path = Path(__file__).parent / "transform_notes_failures.txt"
        with open(failures_path, "w", encoding="utf-8") as f:
            f.write(f"# Notes transform failures — {datetime.now().isoformat()}\n")
            f.write(f"# Total: {len(failures)}\n\n")
            for slug, reason in failures:
                f.write(f"{slug}\t{reason}\n")
        log.info("Failures written to %s", failures_path)

    log.info("✓ Notes done. Created: %d, Skipped (no slug): %d, Skipped (empty): %d",
             created, skipped_slugs, skipped_empty)


# ═══════════════════════════════════════════════════════════════════════════════
# TRANSFORM: Attachments
# ═══════════════════════════════════════════════════════════════════════════════


def file_name_from_url(url):
    """Extract a human-readable file name from a URL path."""
    parsed = urlparse(url)
    path = unquote(parsed.path)
    name = Path(path).name
    return name if name else "unknown"


def guess_content_type(file_name):
    """Guess MIME type from file name/extension."""
    mime, _ = mimetypes.guess_type(file_name)
    return mime or "application/octet-stream"


def guess_category(content_type, file_name):
    """Infer attachment category from content type and file name."""
    lower_name = file_name.lower()

    if content_type == "application/pdf":
        return "document"

    if content_type.startswith("image/"):
        if any(kw in lower_name for kw in ("xray", "x-ray", "radiograph")):
            return "xray"
        return "photo"

    return "other"


def generate_s3_key(patient_id, file_name):
    """Generate an S3 key matching the backend key format."""
    ext = file_name.rsplit(".", 1)[-1].lower() if "." in file_name else "bin"
    return f"attachments/{patient_id}/{uuid.uuid4()}.{ext}"


def transform_attachments(staging_conn, target_conn, dry_run=False, slug_filter=None):
    """Transform staging_attachments → patient_attachments table (DB records only).

    Creates patient_attachments rows with generated S3 keys. Actual file upload
    to S3 must be handled separately (e.g. via ingest_attachments.py or a bulk
    upload script using the local files from scrape_attachment_files.py).
    """
    log.info("── Transform: Attachments ───────────────────────────────────")

    slug_map = load_slug_map()
    if not slug_map:
        log.error("slug_map.json is empty — run 'patients' transform first.")
        return

    with staging_conn.cursor(cursor_factory=psycopg2.extras.DictCursor) as cur:
        if slug_filter:
            cur.execute("SELECT * FROM staging_attachments WHERE slug = %s", (slug_filter,))
        else:
            cur.execute("SELECT * FROM staging_attachments ORDER BY slug")
        rows = cur.fetchall()

    log.info("Staging rows: %d", len(rows))

    if not rows:
        log.info("Nothing to transform.")
        return

    created = 0
    skipped = 0
    failures = []  # list of (slug, reason)

    # Pre-fetch existing patient IDs in target DB to avoid FK violations
    existing_patient_ids = set()
    if not dry_run:
        with target_conn.cursor() as tcur:
            tcur.execute("SELECT id::text FROM patients")
            existing_patient_ids = {r[0] for r in tcur.fetchall()}

    # Attachments directory (from scrape_attachment_files.py)
    attachments_dir = Path(__file__).parent.parent / "scraper" / "attachments"

    for row in rows:
        slug = row["slug"]
        urls = row["urls"] or []
        descriptions = row["descriptions"] or []

        if slug not in slug_map:
            reason = "not in slug_map"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped += 1
            continue

        patient_id = slug_map[slug]

        # Verify patient exists in target database
        if not dry_run and patient_id not in existing_patient_ids:
            reason = f"patient {patient_id} not found in target database"
            log.warning("[%s]: %s — skipped", slug, reason)
            failures.append((slug, reason))
            skipped += 1
            continue

        if not urls:
            continue

        if dry_run:
            log.info("[%s]: → %s — %d attachment(s) would be inserted", slug, patient_id, len(urls))
            continue

        with target_conn.cursor() as tcur:
            try:
                tcur.execute("SAVEPOINT sp_attach")
                # Delete existing migrated attachments for this patient to allow re-runs
                # (only those with uploaded_by IS NULL — i.e. system-migrated)
                tcur.execute(
                    "DELETE FROM patient_attachments WHERE patient_id = %s AND uploaded_by IS NULL",
                    (patient_id,),
                )

                for i, url in enumerate(urls):
                    if not url:
                        continue

                    file_name = file_name_from_url(url)
                    content_type = guess_content_type(file_name)
                    category = guess_category(content_type, file_name)
                    description = descriptions[i] if i < len(descriptions) else None
                    description = blank_to_none(description)

                    # Try to get actual file size from downloaded file
                    local_file = attachments_dir / slug / file_name
                    if local_file.exists():
                        file_size = local_file.stat().st_size
                    else:
                        file_size = 0  # placeholder — file not yet downloaded

                    s3_key = generate_s3_key(patient_id, file_name)

                    tcur.execute(
                        """
                        INSERT INTO patient_attachments (
                            patient_id, s3_key, file_name, content_type,
                            file_size, category, description
                        ) VALUES (%s, %s, %s, %s, %s, %s, %s)
                        """,
                        (patient_id, s3_key, file_name, content_type,
                         file_size, category, description),
                    )
                    created += 1

                tcur.execute("RELEASE SAVEPOINT sp_attach")
                log.info("[%s]: inserted %d attachment(s)", slug, len([u for u in urls if u]))
            except Exception as exc:
                tcur.execute("ROLLBACK TO SAVEPOINT sp_attach")
                reason = str(exc).strip()
                log.error("[%s]: DB error — %s", slug, reason)
                failures.append((slug, reason))
                skipped += 1

    if not dry_run:
        target_conn.commit()

    # Write failures to log file
    if failures:
        failures_path = Path(__file__).parent / "transform_attachments_failures.txt"
        with open(failures_path, "w", encoding="utf-8") as f:
            f.write(f"# Attachments transform failures — {datetime.now().isoformat()}\n")
            f.write(f"# Total: {len(failures)}\n\n")
            for slug, reason in failures:
                f.write(f"{slug}\t{reason}\n")
        log.info("Failures written to %s", failures_path)

    log.info("✓ Attachments done. Created: %d, Skipped: %d", created, skipped)


# ═══════════════════════════════════════════════════════════════════════════════
# Main
# ═══════════════════════════════════════════════════════════════════════════════


def main():
    parser = argparse.ArgumentParser(
        description="Transform staging data to production database (direct DB load)."
    )
    parser.add_argument(
        "domain",
        choices=["patients", "medical_history", "notes", "attachments", "duplicates", "all"],
        help="Which domain to transform",
    )
    parser.add_argument("--slug", default=None, help="Process a specific slug only")
    parser.add_argument("--dry-run", action="store_true", help="Validate and log without writing")
    args = parser.parse_args()

    # Connect to both databases
    log.info("Connecting to staging database...")
    staging_conn = get_staging_conn()
    log.info("Connecting to target database...")
    target_conn = get_target_conn()

    try:
        if args.domain in ("patients", "all"):
            transform_patients(staging_conn, target_conn, dry_run=args.dry_run, slug_filter=args.slug)

        if args.domain in ("patients", "duplicates", "all"):
            detect_duplicate_patients(target_conn, dry_run=args.dry_run)

        if args.domain in ("medical_history", "all"):
            transform_medical_history(staging_conn, target_conn, dry_run=args.dry_run, slug_filter=args.slug)

        if args.domain in ("notes", "all"):
            transform_notes(staging_conn, target_conn, dry_run=args.dry_run, slug_filter=args.slug)

        if args.domain in ("attachments", "all"):
            transform_attachments(staging_conn, target_conn, dry_run=args.dry_run, slug_filter=args.slug)

    except Exception:
        target_conn.rollback()
        raise
    finally:
        staging_conn.close()
        target_conn.close()

    log.info("═══ All done. ═══")


if __name__ == "__main__":
    main()
