"""
Scrape patient attachments and upsert into staging_attachments.

Integrates delta slug discovery (formerly scrape_attachment_slugs.py):
1. Queries the legacy system for slugs with recently modified attachments
2. For NEW slugs (not in staging_attachments): scrapes and inserts
3. For EXISTING slugs (already in staging_attachments): re-scrapes and updates

Use --slug to force re-scrape a specific patient.
Use --all to scrape all slugs from staging_slugs that aren't in staging_attachments yet.
Use --date-from / --date-to to control the delta date range (default: last 7 days).

Usage:
    python scrape_attachments.py --url https://example.com/login --username myuser --password mypass
    python scrape_attachments.py --url ... --username ... --password ... --slug SomeSlug
    python scrape_attachments.py --url ... --username ... --password ... --all
    python scrape_attachments.py --url ... --username ... --password ... --date-from 2026-05-08 --date-to 2026-05-08
"""

import argparse
import time
from datetime import datetime, timedelta, timezone
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from common import get_db_connection, login


def discover_delta_slugs(session, base_url, date_from, date_to):
    """
    Query the legacy system for patient slugs with attachments modified in the date range.
    Returns a set of slugs.
    """
    search_url = urljoin(base_url, "/patients/search")
    search_payload = {
        "patient_search": (
            f"' AND '1'='0') UNION SELECT slug AS patient, slug, slug, slug "
            f"FROM t_patients_attachments a JOIN t_patients b ON b.id=a.patient_id "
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


def scrape_attachments_for_slug(session, base_url, slug):
    """Scrape attachments for a single patient. Returns (urls, descriptions) lists."""
    url = urljoin(base_url, f"/patient/attachments/{slug}")
    response = session.get(url)
    response.raise_for_status()

    soup = BeautifulSoup(response.text, "html.parser")
    table = soup.find("table")

    urls = []
    descriptions = []

    if table:
        tbody = table.find("tbody")
        rows = tbody.find_all("tr") if tbody else table.find_all("tr")[1:]

        for row in rows:
            tds = row.find_all("td")
            if len(tds) < 2:
                continue

            # First td: attachment link
            a_tag = tds[0].find("a")
            if a_tag:
                urls.append(a_tag.get("href", "").strip())
            else:
                urls.append("")

            # Second td: description
            desc = tds[1].get_text(strip=True)
            descriptions.append(desc)

    return urls, descriptions


def upsert_attachments(cur, slug, urls, descriptions):
    """Upsert attachments for a slug into staging_attachments."""
    cur.execute(
        """
        INSERT INTO staging_attachments (slug, urls, descriptions)
        VALUES (%s, %s, %s)
        ON CONFLICT (slug) DO UPDATE SET
            urls = EXCLUDED.urls,
            descriptions = EXCLUDED.descriptions,
            seeded_at = NOW()
        """,
        (slug, urls, descriptions),
    )


def main():
    parser = argparse.ArgumentParser(description="Scrape patient attachments into staging_attachments.")
    parser.add_argument("--url", required=True, help="Login page URL")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    parser.add_argument("--slug", default=None, help="Force re-scrape a specific slug")
    parser.add_argument("--all", action="store_true", help="Scrape all slugs not yet in staging_attachments")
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
        # All slugs in staging_slugs not yet in staging_attachments
        with conn.cursor() as cur:
            cur.execute("""
                SELECT s.slug FROM staging_slugs s
                LEFT JOIN staging_attachments a ON a.slug = s.slug
                WHERE a.slug IS NULL
                ORDER BY s.slug
            """)
            slugs_to_scrape = [row[0] for row in cur.fetchall()]
        print(f"Full scrape: {len(slugs_to_scrape)} slug(s) not yet in staging_attachments.")
    else:
        # Delta: discover slugs with recently modified attachments
        today = datetime.now(timezone.utc).date()
        date_from = args.date_from or (today - timedelta(days=7)).isoformat()
        date_to = args.date_to or today.isoformat()

        print(f"Discovering delta slugs (attachments modified {date_from} to {date_to})...")
        delta_slugs = discover_delta_slugs(session, args.url, date_from, date_to)
        print(f"Found {len(delta_slugs)} slug(s) with modified attachments.")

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

    print(f"Scraping attachments for {len(slugs_to_scrape)} slug(s)...")

    scraped = 0
    total_attachments = 0

    try:
        with conn.cursor() as cur:
            for slug in slugs_to_scrape:
                urls, descriptions = scrape_attachments_for_slug(session, args.url, slug)
                upsert_attachments(cur, slug, urls, descriptions)
                scraped += 1
                total_attachments += len(urls)
                print(f"  {slug}: {len(urls)} attachment(s)")
                time.sleep(1)

            conn.commit()
    finally:
        conn.close()

    print(f"✓ Done. Scraped: {scraped} slug(s), {total_attachments} total attachments.")


if __name__ == "__main__":
    main()
