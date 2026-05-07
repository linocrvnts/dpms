"""
seed_attachment_slugs.py — Insert attachment slugs from attachment_slugs.csv into staging_attachment_slugs.

Reads attachment_slugs.csv and upserts each row. This tracks which patients have
attachments that need to be scraped (subset of all slugs).

Usage:
    python3 seed_attachment_slugs.py --csv attachment_slugs.csv --database-url postgres://...
    python3 seed_attachment_slugs.py --csv attachment_slugs.csv  # uses DATABASE_URL env var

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
log = logging.getLogger("seed_attachment_slugs")

# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Seed staging_attachment_slugs from attachment_slugs.csv")
    parser.add_argument("--csv", default="attachment_slugs.csv", help="Path to attachment_slugs.csv")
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
    for i, row in enumerate(rows, start=1):
        slug = (row.get("slug") or "").strip()
        scraped_at = (row.get("scraped_at") or "").strip() or None

        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue

        values.append((slug, scraped_at))

    log.info("Valid rows: %d", len(values))

    if args.dry_run:
        log.info("Dry run — no database writes.")
        for slug, scraped_at in values[:10]:
            log.info("  %s (scraped_at: %s)", slug, scraped_at)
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
                INSERT INTO staging_attachment_slugs (slug, scraped_at)
                VALUES %s
                ON CONFLICT (slug) DO UPDATE SET
                    scraped_at = EXCLUDED.scraped_at
                """,
                values,
                page_size=500,
            )
            conn.commit()
            log.info("Upserted %d rows into staging_attachment_slugs.", len(values))
    finally:
        conn.close()

    print(f"✓ Done. Seeded {len(values)} slugs into staging_attachment_slugs.")


if __name__ == "__main__":
    main()
