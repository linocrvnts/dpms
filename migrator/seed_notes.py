"""
seed_notes.py — Insert patient notes from notes.csv into the staging_notes table.

Reads notes.csv (slug, notes — pipe-delimited) and upserts into staging_notes.
Each slug gets one row with notes stored as a TEXT array.

Usage:
    python3 seed_notes.py --csv notes.csv --database-url postgres://...
    python3 seed_notes.py --csv notes.csv  # uses DATABASE_URL env var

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
from psycopg2.extras import execute_values

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("seed_notes")

# ── Helpers ────────────────────────────────────────────────────────────────────

def parse_pipe_delimited(value):
    """Split a pipe-delimited string into a list of stripped, non-empty values."""
    if not value or not value.strip():
        return []
    return [item.strip() for item in value.split("|") if item.strip()]


# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Seed staging_notes from notes.csv")
    parser.add_argument("--csv", default="notes.csv", help="Path to notes.csv")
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
    values = []
    total_notes = 0
    for i, row in enumerate(rows, start=1):
        slug = (row.get("slug") or "").strip()
        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue

        notes = parse_pipe_delimited(row.get("notes"))
        total_notes += len(notes)
        values.append((slug, notes))

    log.info("Valid rows: %d (%d total notes)", len(values), total_notes)

    if args.dry_run:
        log.info("Dry run — no database writes.")
        for slug, notes in values[:10]:
            log.info("  %s: %d note(s)", slug, len(notes))
        if len(values) > 10:
            log.info("  ... and %d more", len(values) - 10)
        sys.exit(0)

    # ── Insert into staging table ──────────────────────────────────────────────
    conn = psycopg2.connect(database_url)
    try:
        with conn.cursor() as cur:
            execute_values(
                cur,
                """
                INSERT INTO staging_notes (slug, notes)
                VALUES %s
                ON CONFLICT (slug) DO UPDATE SET
                    notes = EXCLUDED.notes,
                    seeded_at = NOW()
                """,
                values,
                template="(%s, %s::TEXT[])",
                page_size=500,
            )
            conn.commit()
            log.info("Upserted %d rows into staging_notes.", len(values))
    finally:
        conn.close()

    print(f"✓ Done. Seeded {len(values)} rows ({total_notes} notes) into staging_notes.")


if __name__ == "__main__":
    main()
