"""
Download attachment files from URLs stored in staging_attachments.

Reads URLs from the staging_attachments table (populated by scrape_attachments.py)
and downloads them to disk, overwriting existing files.

Delta: use --date-from / --date-to to discover slugs with recently modified attachments
from the legacy system (same mechanism as scrape_attachments.py), then download
files only for those slugs.

Output structure:
    attachments/<slug>/filename1.jpg
    attachments/<slug>/filename2.pdf

Usage:
    python3 scrape_attachment_files.py --url https://example.com/login --username myuser --password mypass
    python3 scrape_attachment_files.py --url ... --username ... --password ... --slug SomeSlug
    python3 scrape_attachment_files.py --url ... --username ... --password ... --date-from 2026-05-07 --date-to 2026-05-08
    python3 scrape_attachment_files.py --url ... --username ... --password ... --dry-run

Options:
    --output-dir    Base directory for downloads (default: attachments/ in script dir)
    --slug          Download files for a specific slug only
    --date-from     Delta date range start (YYYY-MM-DD) — queries legacy system
    --date-to       Delta date range end (YYYY-MM-DD) — queries legacy system
    --dry-run       Print what would be downloaded without fetching files
"""

import argparse
import os
import time
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.parse import unquote, urljoin, urlparse

import requests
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


def file_name_from_url(url):
    """Extract a human-readable file name from a URL path."""
    parsed = urlparse(url)
    path = unquote(parsed.path)
    name = Path(path).name
    return name if name else "unknown"


def download_file(session, url, dest_path):
    """Download a file using the authenticated session. Returns file size in bytes."""
    resp = session.get(url, stream=True, timeout=60)
    resp.raise_for_status()

    size = 0
    with open(dest_path, "wb") as f:
        for chunk in resp.iter_content(chunk_size=8192):
            f.write(chunk)
            size += len(chunk)

    return size


def main():
    parser = argparse.ArgumentParser(description="Download attachment files from staging_attachments.")
    parser.add_argument("--url", required=True, help="Login page URL (base URL for resolving relative paths)")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    parser.add_argument("--output-dir", default=None, help="Base output directory (default: attachments/ in script dir)")
    parser.add_argument("--slug", default=None, help="Download files for a specific slug only")
    parser.add_argument("--date-from", default=None, help="Delta date range start (YYYY-MM-DD) — queries legacy system")
    parser.add_argument("--date-to", default=None, help="Delta date range end (YYYY-MM-DD) — queries legacy system")
    parser.add_argument("--dry-run", action="store_true", help="Print what would be downloaded without fetching files")
    args = parser.parse_args()

    script_dir = os.path.dirname(__file__) or "."
    output_dir = Path(args.output_dir or os.path.join(script_dir, "attachments"))

    # Authenticate first (needed for delta discovery and downloads)
    session = login(args.url, args.username, args.password)

    # Determine which slugs to process
    if args.slug:
        target_slugs = {args.slug}
        print(f"Targeting slug: {args.slug}")
    elif args.date_from or args.date_to:
        # Delta: discover slugs from legacy system by date range
        today = datetime.now(timezone.utc).date()
        date_from = args.date_from or (today - timedelta(days=7)).isoformat()
        date_to = args.date_to or today.isoformat()

        print(f"Discovering delta slugs (attachments modified {date_from} to {date_to})...")
        target_slugs = discover_delta_slugs(session, args.url, date_from, date_to)
        print(f"Found {len(target_slugs)} slug(s) with modified attachments.")
    else:
        target_slugs = None  # means: all slugs in staging_attachments

    # Load attachment URLs from staging_attachments
    conn = get_db_connection()
    try:
        with conn.cursor() as cur:
            if target_slugs is not None:
                if not target_slugs:
                    print("No slugs to process.")
                    return
                cur.execute(
                    "SELECT slug, urls FROM staging_attachments WHERE slug = ANY(%s) ORDER BY slug",
                    (list(target_slugs),),
                )
            else:
                cur.execute("SELECT slug, urls FROM staging_attachments ORDER BY slug")
            rows = cur.fetchall()
    finally:
        conn.close()

    if not rows:
        print("No attachments found in staging_attachments.")
        return

    # Build work items: (slug, url, filename)
    work_items = []

    for slug, urls in rows:
        if not urls:
            continue

        for url in urls:
            if not url:
                continue
            file_name = file_name_from_url(url)
            work_items.append((slug, url, file_name))

    print(f"Slugs from DB: {len(rows)}")
    print(f"Files to download: {len(work_items)}")

    if not work_items:
        print("Nothing to download.")
        return

    if args.dry_run:
        for slug, url, file_name in work_items:
            print(f"  {slug}/{file_name}  ←  {url}")
        print(f"\nDry run — {len(work_items)} file(s) would be downloaded.")
        return

    # Download files
    downloaded = 0
    failed = 0

    for slug, url, file_name in work_items:
        slug_dir = output_dir / slug
        slug_dir.mkdir(parents=True, exist_ok=True)

        dest_path = slug_dir / file_name

        # Resolve relative URLs against the base
        if url.startswith("/"):
            download_url = urljoin(args.url, url)
        elif url.startswith("http"):
            download_url = url
        else:
            download_url = urljoin(args.url, "/" + url)

        try:
            size = download_file(session, download_url, dest_path)
            downloaded += 1
            print(f"  {slug}/{file_name}: {size:,} bytes")
        except (requests.RequestException, OSError) as exc:
            failed += 1
            print(f"  {slug}/{file_name}: FAILED — {exc}")
            # Remove partial file
            if dest_path.exists():
                dest_path.unlink()

        time.sleep(0.5)

    print(f"\n✓ Done. Downloaded: {downloaded}, Failed: {failed}")
    print(f"Output directory: {output_dir}")


if __name__ == "__main__":
    main()
