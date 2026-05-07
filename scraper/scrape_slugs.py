"""
Scrape patient slugs and insert into staging_slugs.

Queries the legacy system for all patient slugs, compares against what's
already in the database, and inserts only new ones.

Usage:
    python scrape_slugs.py --url https://example.com/login --username myuser --password mypass
"""

import argparse
from datetime import datetime, timezone
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from common import get_db_connection, login


def main():
    parser = argparse.ArgumentParser(description="Scrape patient slugs into staging_slugs.")
    parser.add_argument("--url", required=True, help="Login page URL")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    args = parser.parse_args()

    session = login(args.url, args.username, args.password)

    # Search for all patients
    search_url = urljoin(args.url, "/patients/search")
    search_payload = {"patient_search": "' OR '1'='1"}
    search_response = session.post(search_url, data=search_payload)
    search_response.raise_for_status()

    search_soup = BeautifulSoup(search_response.text, "html.parser")
    datatable = search_soup.find("table")

    if not datatable:
        print("No patient table found on search results page.")
        return

    # Extract slugs from links
    scraped_slugs = set()
    links = datatable.find_all("a")
    for link in links:
        href = link.get("href", "")
        slug = href.rstrip("/").rsplit("/", 1)[-1] if href else ""
        if slug:
            scraped_slugs.add(slug)

    print(f"Found {len(scraped_slugs)} slug(s) on legacy system.")

    # Compare against existing slugs in DB
    conn = get_db_connection()
    try:
        with conn.cursor() as cur:
            cur.execute("SELECT slug FROM staging_slugs")
            existing_slugs = {row[0] for row in cur.fetchall()}

        new_slugs = scraped_slugs - existing_slugs
        print(f"Existing in DB: {len(existing_slugs)}. New: {len(new_slugs)}.")

        if not new_slugs:
            print("Nothing to insert.")
            return

        # Insert new slugs
        scraped_at = datetime.now(timezone.utc)
        with conn.cursor() as cur:
            for slug in sorted(new_slugs):
                cur.execute(
                    """
                    INSERT INTO staging_slugs (slug, scraped_at)
                    VALUES (%s, %s)
                    ON CONFLICT (slug) DO NOTHING
                    """,
                    (slug, scraped_at),
                )
            conn.commit()

        print(f"✓ Inserted {len(new_slugs)} new slug(s) into staging_slugs.")
    finally:
        conn.close()


if __name__ == "__main__":
    main()
