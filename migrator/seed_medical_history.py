"""
seed_medical_history.py — Insert medical history from medical_history.csv into staging_medical_history.

Reads medical_history.csv and upserts each row into the staging_medical_history table.
All columns are stored as-is (TEXT) for later transformation during promotion.

Usage:
    python3 seed_medical_history.py --csv medical_history.csv --database-url postgres://...
    python3 seed_medical_history.py --csv medical_history.csv  # uses DATABASE_URL env var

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
log = logging.getLogger("seed_medical_history")

# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Seed staging_medical_history from medical_history.csv")
    parser.add_argument("--csv", default="medical_history.csv", help="Path to medical_history.csv")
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
            log.info("  %s", row.get("slug"))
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
                    INSERT INTO staging_medical_history (
                        slug, physician, specialty, office_address, office_number,
                        good_health, medical_treatment, medical_treatment_details,
                        illness_operation, illness_operation_details,
                        hospitalized, hospitalized_details,
                        medication, medication_details,
                        tobacco, drugs,
                        allergies, allergies_details,
                        bleeding_time, pregnant, nursing, pills,
                        blood_type, blood_pressure,
                        diseases, diseases_details
                    ) VALUES (
                        %(slug)s, %(physician)s, %(specialty)s, %(office_address)s, %(office_number)s,
                        %(good_health)s, %(medical_treatment)s, %(medical_treatment_details)s,
                        %(illness_operation)s, %(illness_operation_details)s,
                        %(hospitalized)s, %(hospitalized_details)s,
                        %(medication)s, %(medication_details)s,
                        %(tobacco)s, %(drugs)s,
                        %(allergies)s, %(allergies_details)s,
                        %(bleeding_time)s, %(pregnant)s, %(nursing)s, %(pills)s,
                        %(blood_type)s, %(blood_pressure)s,
                        %(diseases)s, %(diseases_details)s
                    )
                    ON CONFLICT (slug) DO UPDATE SET
                        physician = EXCLUDED.physician,
                        specialty = EXCLUDED.specialty,
                        office_address = EXCLUDED.office_address,
                        office_number = EXCLUDED.office_number,
                        good_health = EXCLUDED.good_health,
                        medical_treatment = EXCLUDED.medical_treatment,
                        medical_treatment_details = EXCLUDED.medical_treatment_details,
                        illness_operation = EXCLUDED.illness_operation,
                        illness_operation_details = EXCLUDED.illness_operation_details,
                        hospitalized = EXCLUDED.hospitalized,
                        hospitalized_details = EXCLUDED.hospitalized_details,
                        medication = EXCLUDED.medication,
                        medication_details = EXCLUDED.medication_details,
                        tobacco = EXCLUDED.tobacco,
                        drugs = EXCLUDED.drugs,
                        allergies = EXCLUDED.allergies,
                        allergies_details = EXCLUDED.allergies_details,
                        bleeding_time = EXCLUDED.bleeding_time,
                        pregnant = EXCLUDED.pregnant,
                        nursing = EXCLUDED.nursing,
                        pills = EXCLUDED.pills,
                        blood_type = EXCLUDED.blood_type,
                        blood_pressure = EXCLUDED.blood_pressure,
                        diseases = EXCLUDED.diseases,
                        diseases_details = EXCLUDED.diseases_details,
                        seeded_at = NOW()
                    """,
                    {
                        "slug": slug,
                        "physician": (row.get("physician") or "").strip() or None,
                        "specialty": (row.get("specialty") or "").strip() or None,
                        "office_address": (row.get("office_address") or "").strip() or None,
                        "office_number": (row.get("office_number") or "").strip() or None,
                        "good_health": (row.get("good_health") or "").strip() or None,
                        "medical_treatment": (row.get("medical_treatment") or "").strip() or None,
                        "medical_treatment_details": (row.get("medical_treatment_details") or "").strip() or None,
                        "illness_operation": (row.get("illness_operation") or "").strip() or None,
                        "illness_operation_details": (row.get("illness_operation_details") or "").strip() or None,
                        "hospitalized": (row.get("hospitalized") or "").strip() or None,
                        "hospitalized_details": (row.get("hospitalized_details") or "").strip() or None,
                        "medication": (row.get("medication") or "").strip() or None,
                        "medication_details": (row.get("medication_details") or "").strip() or None,
                        "tobacco": (row.get("tobacco") or "").strip() or None,
                        "drugs": (row.get("drugs") or "").strip() or None,
                        "allergies": (row.get("allergies[]") or "").strip() or None,
                        "allergies_details": (row.get("allergies_details") or "").strip() or None,
                        "bleeding_time": (row.get("bleeding_time") or "").strip() or None,
                        "pregnant": (row.get("pregnant") or "").strip() or None,
                        "nursing": (row.get("nursing") or "").strip() or None,
                        "pills": (row.get("pills") or "").strip() or None,
                        "blood_type": (row.get("blood_type") or "").strip() or None,
                        "blood_pressure": (row.get("blood_pressure") or "").strip() or None,
                        "diseases": (row.get("diseases[]") or "").strip() or None,
                        "diseases_details": (row.get("diseases_details") or "").strip() or None,
                    },
                )

            conn.commit()
            log.info("Upserted %d rows into staging_medical_history.", len(valid_rows))
    finally:
        conn.close()

    print(f"✓ Done. Seeded {len(valid_rows)} rows into staging_medical_history.")


if __name__ == "__main__":
    main()
