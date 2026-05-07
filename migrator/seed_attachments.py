"""
seed_attachments.py — Insert attachment metadata from attachments.csv into staging_attachments.

Reads attachments.csv (slug, attachment, description — pipe-delimited) and
upserts into staging_attachments. Each slug gets one row with arrays.

Usage:
    python3 seed_attachments.py --csv attachments.csv --database-url postgres://...
    python3 seed_attachments.py --csv attachments.csv  # uses DATABASE_URL env var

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
log = logging.getLogger("seed_attachments")

# ── Helpers ────────────────────────────────────────────────────────────────────

def parse_pipe_delimited(value):
    """Split a pipe-delimited string into a list of stripped, non-empty values."""
    if not value or not value.strip():
        return []
    return [item.strip() for item in value.split("|") if item.strip()]


# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Seed staging_attachments from attachments.csv")
    parser.add_argument("--csv", default="attachments.csv", help="Path to attachments.csv")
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
    total_attachments = 0
    for i, row in enumerate(rows, start=1):
        slug = (row.get("slug") or "").strip()
        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue

        urls = parse_pipe_delimited(row.get("attachment"))
        descriptions = parse_pipe_delimited(row.get("description"))
        total_attachments += len(urls)
        values.append((slug, urls, descriptions))

    log.info("Valid rows: %d (%d total attachments)", len(values), total_attachments)

    if args.dry_run:
        log.info("Dry run — no database writes.")
        for slug, urls, descriptions in values[:10]:
            log.info("  %s: %d attachment(s)", slug, len(urls))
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
                INSERT INTO staging_attachments (slug, urls, descriptions)
                VALUES %s
                ON CONFLICT (slug) DO UPDATE SET
                    urls = EXCLUDED.urls,
                    descriptions = EXCLUDED.descriptions,
                    seeded_at = NOW()
                """,
                values,
                template="(%s, %s::TEXT[], %s::TEXT[])",
                page_size=500,
            )
            conn.commit()
            log.info("Upserted %d rows into staging_attachments.", len(values))
    finally:
        conn.close()

    print(f"✓ Done. Seeded {len(values)} rows ({total_attachments} attachments) into staging_attachments.")


if __name__ == "__main__":
    main()
