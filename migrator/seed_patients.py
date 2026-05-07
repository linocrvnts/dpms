"""
seed_patients.py — Insert patient data from patients.csv into the staging_patients table.

Reads patients.csv and upserts each row into the staging_patients table.
All columns are stored as-is (TEXT) for later transformation during promotion.

Usage:
    python3 seed_patients.py --csv patients.csv --database-url postgres://...
    python3 seed_patients.py --csv patients.csv  # uses DATABASE_URL env var

Requirements:
    pip install psycopg2-binary
"""

import argparse
import csv
import logging
import os
import sys
from pathlib import Path

from dotenv import load_dotenv
import psycopg2

load_dotenv()

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("seed_patients")

# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Seed staging_patients from patients.csv")
    parser.add_argument("--csv", default="patients.csv", help="Path to patients.csv")
    parser.add_argument("--database-url", default=None, help="PostgreSQL connection URL (default: DATABASE_URL env)")
    parser.add_argument("--dry-run", action="store_true", help="Parse and validate without writing to DB")
    args = parser.parse_args()

    csv_path = Path(args.csv)
    if not csv_path.exists():
        log.error("CSV file not found: %s", csv_path)
        sys.exit(1)

    database_url = args.database_url or os.environ.get("DATABASE_URL")
    if not database_url and not args.dry_run:
        log.error("No database URL provided. Use --database-url or set DATABASE_URL env var.")
        sys.exit(1)

    # ── Read CSV ───────────────────────────────────────────────────────────────
    with open(csv_path, newline="", encoding="utf-8-sig") as f:
        reader = csv.DictReader(f)
        rows = list(reader)

    log.info("Loaded %d rows from %s", len(rows), csv_path)

    if not rows:
        log.warning("CSV is empty — nothing to seed.")
        sys.exit(0)

    # ── Prepare values ─────────────────────────────────────────────────────────
    valid_rows = []
    for i, row in enumerate(rows, start=1):
        slug = (row.get("slug") or "").strip()
        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue
        valid_rows.append(row)

    log.info("Valid rows: %d", len(valid_rows))

    if args.dry_run:
        log.info("Dry run — no database writes.")
        for row in valid_rows[:5]:
            log.info("  %s: %s %s", row.get("slug"), row.get("first_name"), row.get("last_name"))
        if len(valid_rows) > 5:
            log.info("  ... and %d more", len(valid_rows) - 5)
        sys.exit(0)

    # ── Insert into staging table ──────────────────────────────────────────────
    conn = psycopg2.connect(database_url)
    try:
        with conn.cursor() as cur:
            for row in valid_rows:
                slug = row["slug"].strip()
                cur.execute(
                    """
                    INSERT INTO staging_patients (
                        slug, first_name, middle_name, last_name, nickname,
                        date_of_birth, gender, civil_status, religion, nationality,
                        home_address, home_number, mobile_number, email_address,
                        fax_number, fb_url, company, occupation, office_number,
                        school, school_year, referred_by, referred_by_contact_number,
                        emergency_contact_name, emergency_contact_relationship,
                        emergency_contact_phone
                    ) VALUES (
                        %(slug)s, %(first_name)s, %(middle_name)s, %(last_name)s, %(nickname)s,
                        %(date_of_birth)s, %(gender)s, %(civil_status)s, %(religion)s, %(nationality)s,
                        %(home_address)s, %(home_number)s, %(mobile_number)s, %(email_address)s,
                        %(fax_number)s, %(fb_url)s, %(company)s, %(occupation)s, %(office_number)s,
                        %(school)s, %(school_year)s, %(referred_by)s, %(referred_by_contact_number)s,
                        %(name)s, %(relationship)s, %(contact_number)s
                    )
                    ON CONFLICT (slug) DO UPDATE SET
                        first_name = EXCLUDED.first_name,
                        middle_name = EXCLUDED.middle_name,
                        last_name = EXCLUDED.last_name,
                        nickname = EXCLUDED.nickname,
                        date_of_birth = EXCLUDED.date_of_birth,
                        gender = EXCLUDED.gender,
                        civil_status = EXCLUDED.civil_status,
                        religion = EXCLUDED.religion,
                        nationality = EXCLUDED.nationality,
                        home_address = EXCLUDED.home_address,
                        home_number = EXCLUDED.home_number,
                        mobile_number = EXCLUDED.mobile_number,
                        email_address = EXCLUDED.email_address,
                        fax_number = EXCLUDED.fax_number,
                        fb_url = EXCLUDED.fb_url,
                        company = EXCLUDED.company,
                        occupation = EXCLUDED.occupation,
                        office_number = EXCLUDED.office_number,
                        school = EXCLUDED.school,
                        school_year = EXCLUDED.school_year,
                        referred_by = EXCLUDED.referred_by,
                        referred_by_contact_number = EXCLUDED.referred_by_contact_number,
                        emergency_contact_name = EXCLUDED.emergency_contact_name,
                        emergency_contact_relationship = EXCLUDED.emergency_contact_relationship,
                        emergency_contact_phone = EXCLUDED.emergency_contact_phone,
                        seeded_at = NOW()
                    """,
                    {
                        "slug": slug,
                        "first_name": (row.get("first_name") or "").strip() or None,
                        "middle_name": (row.get("middle_name") or "").strip() or None,
                        "last_name": (row.get("last_name") or "").strip() or None,
                        "nickname": (row.get("nickname") or "").strip() or None,
                        "date_of_birth": (row.get("date_of_birth") or "").strip() or None,
                        "gender": (row.get("gender") or "").strip() or None,
                        "civil_status": (row.get("civil_status") or "").strip() or None,
                        "religion": (row.get("religion") or "").strip() or None,
                        "nationality": (row.get("nationality") or "").strip() or None,
                        "home_address": (row.get("home_address") or "").strip() or None,
                        "home_number": (row.get("home_number") or "").strip() or None,
                        "mobile_number": (row.get("mobile_number") or "").strip() or None,
                        "email_address": (row.get("email_address") or "").strip() or None,
                        "fax_number": (row.get("fax_number") or "").strip() or None,
                        "fb_url": (row.get("fb_url") or "").strip() or None,
                        "company": (row.get("company") or "").strip() or None,
                        "occupation": (row.get("occupation") or "").strip() or None,
                        "office_number": (row.get("office_number") or "").strip() or None,
                        "school": (row.get("school") or "").strip() or None,
                        "school_year": (row.get("school_year") or "").strip() or None,
                        "referred_by": (row.get("referred_by") or "").strip() or None,
                        "referred_by_contact_number": (row.get("referred_by_contact_number") or "").strip() or None,
                        "name": (row.get("name") or "").strip() or None,
                        "relationship": (row.get("relationship") or "").strip() or None,
                        "contact_number": (row.get("contact_number") or "").strip() or None,
                    },
                )

            conn.commit()
            log.info("Upserted %d rows into staging_patients.", len(valid_rows))
    finally:
        conn.close()

    print(f"✓ Done. Seeded {len(valid_rows)} patients into staging_patients.")


if __name__ == "__main__":
    main()
