"""
Scrape patient notes and upsert into staging_notes.

Integrates delta slug discovery (formerly scrape_note_slugs.py):
1. Queries the legacy system for slugs with recently modified notes
2. For NEW slugs (not in staging_notes): scrapes and inserts
3. For EXISTING slugs (already in staging_notes): re-scrapes and updates

Use --slug to force re-scrape a specific patient.
Use --all to scrape all slugs from staging_slugs that aren't in staging_notes yet.
Use --date-from / --date-to to control the delta date range (default: last 7 days).

Usage:
    python scrape_notes.py --url https://example.com/login --username myuser --password mypass
    python scrape_notes.py --url ... --username ... --password ... --slug SomeSlug
    python scrape_notes.py --url ... --username ... --password ... --all
    python scrape_notes.py --url ... --username ... --password ... --date-from 2026-05-08 --date-to 2026-05-08
"""

import argparse
import time
from datetime import datetime, timedelta, timezone
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from common import get_db_connection, login


def discover_delta_slugs(session, base_url, date_from, date_to):
    """
    Query the legacy system for patient slugs with notes modified in the date range.
    Returns a set of slugs.
    """
    search_url = urljoin(base_url, "/patients/search")
    search_payload = {
        "patient_search": (
            f"' AND '1'='0') UNION SELECT slug AS patient, slug, slug, slug "
            f"FROM t_patients_notes a JOIN t_patients b ON b.id=a.patient_id "
            f"WHERE DATE(a.date_modified) BETWEEN '{date_from}' AND '{date_to}'#"
        )
    }
    response = session.post(search_url, data=search_payload)
    response.raise_for_status()

    soup = BeautifulSoup(response.text, "html.parser")
    datatable = soup.find("table")

    slugs = set()
    if datatable:
        for link in datatable.find_all("a"):
            href = link.get("href", "")
            slug = href.rstrip("/").rsplit("/", 1)[-1] if href else ""
            if slug:
                slugs.add(slug)

    return slugs


def scrape_notes_for_slug(session, base_url, slug):
    """Scrape notes for a single patient. Returns list of note strings."""
    url = urljoin(base_url, f"/patient/notes/{slug}")
    response = session.get(url)
    response.raise_for_status()

    soup = BeautifulSoup(response.text, "html.parser")
    table = soup.find("table")

    notes = []
    if table:
        tbody = table.find("tbody")
        rows = tbody.find_all("tr") if tbody else table.find_all("tr")[1:]

        for row in rows:
            tds = row.find_all("td")
            if not tds:
                continue
            note = tds[0].get_text(strip=True)
            if note:
                notes.append(note)

    return notes


def upsert_notes(cur, slug, notes):
    """Upsert notes for a slug into staging_notes."""
    cur.execute(
        """
        INSERT INTO staging_notes (slug, notes)
        VALUES (%s, %s)
        ON CONFLICT (slug) DO UPDATE SET
            notes = EXCLUDED.notes,
            seeded_at = NOW()
        """,
        (slug, notes),
    )


def main():
    parser = argparse.ArgumentParser(description="Scrape patient notes into staging_notes.")
    parser.add_argument("--url", required=True, help="Login page URL")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    parser.add_argument("--slug", default=None, help="Force re-scrape a specific slug")
    parser.add_argument("--all", action="store_true", help="Scrape all slugs not yet in staging_notes")
    parser.add_argument("--date-from", default=None, help="Delta date range start (YYYY-MM-DD)")
    parser.add_argument("--date-to", default=None, help="Delta date range end (YYYY-MM-DD)")
    args = parser.parse_args()

    conn = get_db_connection()
    session = login(args.url, args.username, args.password)

    # Determine which slugs to scrape
    if args.slug:
        slugs_to_scrape = [args.slug]
        print(f"Force re-scraping slug: {args.slug}")
    elif args.all:
        # All slugs in staging_slugs not yet in staging_notes
        with conn.cursor() as cur:
            cur.execute("""
                SELECT s.slug FROM staging_slugs s
                LEFT JOIN staging_notes n ON n.slug = s.slug
                WHERE n.slug IS NULL
                ORDER BY s.slug
            """)
            slugs_to_scrape = [row[0] for row in cur.fetchall()]
        print(f"Full scrape: {len(slugs_to_scrape)} slug(s) not yet in staging_notes.")
    else:
        # Delta: discover slugs with recently modified notes
        today = datetime.now(timezone.utc).date()
        date_from = args.date_from or (today - timedelta(days=7)).isoformat()
        date_to = args.date_to or today.isoformat()

        print(f"Discovering delta slugs (notes modified {date_from} to {date_to})...")
        delta_slugs = discover_delta_slugs(session, args.url, date_from, date_to)
        print(f"Found {len(delta_slugs)} slug(s) with modified notes.")

        if not delta_slugs:
            print("Nothing to scrape.")
            conn.close()
            return

        # All delta slugs get scraped (new or existing — upsert handles both)
        slugs_to_scrape = sorted(delta_slugs)

    if not slugs_to_scrape:
        print("Nothing to scrape.")
        conn.close()
        return

    print(f"Scraping notes for {len(slugs_to_scrape)} slug(s)...")

    scraped = 0
    total_notes = 0

    try:
        with conn.cursor() as cur:
            for slug in slugs_to_scrape:
                notes = scrape_notes_for_slug(session, args.url, slug)
                upsert_notes(cur, slug, notes)
                scraped += 1
                total_notes += len(notes)
                print(f"  {slug}: {len(notes)} note(s)")
                time.sleep(1)

            conn.commit()
    finally:
        conn.close()

    print(f"✓ Done. Scraped: {scraped} slug(s), {total_notes} total notes.")


if __name__ == "__main__":
    main()
