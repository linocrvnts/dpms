"""
Download attachment files listed in attachments.csv.

Reads attachments.csv (produced by scrape_attachments.py), downloads each
file via an authenticated session, and saves it under <slug>/<filename>.

CSV columns:
    slug         — patient slug (used as the output subdirectory)
    attachment   — pipe-delimited URLs/hrefs to download
    description  — pipe-delimited descriptions (not used here)

Output structure:
    attachments/<slug>/filename1.jpg
    attachments/<slug>/filename2.pdf

Usage:
    python3 scrape_attachment_files.py \
        --url https://example.com/login \
        --username myuser \
        --password mypass

Options:
    --csv           Path to attachments.csv (default: attachments.csv in script dir)
    --output-dir    Base directory for downloads (default: attachments/ in script dir)
    --resume-after  Skip all slugs up to and including this one, then resume
    --dry-run       Parse and print what would be downloaded without fetching files
"""

import argparse
import csv
import os
import time
from pathlib import Path
from urllib.parse import unquote, urljoin, urlparse

import requests
from bs4 import BeautifulSoup


def login(base_url: str, username: str, password: str) -> requests.Session:
    """
    Log in to the target site and return an authenticated session.

    Args:
        base_url: The URL of the login page (e.g. https://example.com/login).
        username: The username to submit.
        password: The password to submit.

    Returns:
        A requests.Session with the authenticated cookies.
    """
    session = requests.Session()

    session.headers.update({
        "User-Agent": (
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
            "AppleWebKit/537.36 (KHTML, like Gecko) "
            "Chrome/124.0.0.0 Safari/537.36"
        ),
        "Accept": (
            "text/html,application/xhtml+xml,application/xml;"
            "q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8"
        ),
        "Accept-Language": "en-US,en;q=0.9",
        "Accept-Encoding": "gzip, deflate, br",
        "Connection": "keep-alive",
        "Upgrade-Insecure-Requests": "1",
        "Sec-Fetch-Dest": "document",
        "Sec-Fetch-Mode": "navigate",
        "Sec-Fetch-Site": "same-origin",
        "Sec-Fetch-User": "?1",
        "Sec-Ch-Ua": '"Chromium";v="124", "Google Chrome";v="124", "Not-A.Brand";v="99"',
        "Sec-Ch-Ua-Mobile": "?0",
        "Sec-Ch-Ua-Platform": '"macOS"',
        "Cache-Control": "max-age=0",
    })

    # login_page = session.get(base_url)
    # login_page.raise_for_status()

    # soup = BeautifulSoup(login_page.text, "html.parser")
    # form = soup.find("form", action=f"{base_url}/login/validate")

    # if not form:
    #     raise ValueError("Could not find the login form on the page.")

    # payload = {}
    # for input_tag in form.find_all("input"):
    #     name = input_tag.get("name")
    #     if not name:
    #         continue
    #     if name == "username":
    #         payload[name] = username
    #     elif name == "password":
    #         payload[name] = password
    #     else:
    #         payload[name] = input_tag.get("value", "")

    # action = form.get("action", "")
    # if action.startswith("http"):
    #     post_url = action
    # else:
    #     post_url = urljoin(base_url, action)

    # response = session.post(post_url, data=payload)
    # response.raise_for_status()

    return session


def file_name_from_url(url: str) -> str:
    """Extract a human-readable file name from a URL path."""
    parsed = urlparse(url)
    path = unquote(parsed.path)
    name = Path(path).name
    return name if name else "unknown"


def parse_pipe_delimited(value: str) -> list[str]:
    """Split a pipe-delimited string into a list of stripped, non-empty values."""
    if not value or not value.strip():
        return []
    return [item.strip() for item in value.split("|") if item.strip()]


def download_file(session: requests.Session, url: str, dest_path: Path) -> int:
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
    parser = argparse.ArgumentParser(description="Download attachment files from attachments.csv")
    # parser.add_argument("--url", required=True, help="Login page URL")
    # parser.add_argument("--username", required=True, help="Username")
    # parser.add_argument("--password", required=True, help="Password")
    parser.add_argument("--csv", default=None, help="Path to attachments.csv (default: attachments.csv in script dir)")
    parser.add_argument("--output-dir", default=None, help="Base output directory (default: attachments/ in script dir)")
    parser.add_argument("--resume-after", default=None, help="Skip all slugs up to and including this one, then resume")
    parser.add_argument("--dry-run", action="store_true", help="Print what would be downloaded without fetching files")
    args = parser.parse_args()

    script_dir = os.path.dirname(__file__) or "."
    csv_path = args.csv or os.path.join(script_dir, "attachments.csv")
    output_dir = Path(args.output_dir or os.path.join(script_dir, "attachments"))

    if not os.path.isfile(csv_path):
        print(f"Error: CSV file not found: {csv_path}")
        print("Run scrape_attachments.py first to generate it.")
        raise SystemExit(1)

    # Read CSV
    with open(csv_path, newline="", encoding="utf-8-sig") as f:
        rows = list(csv.DictReader(f))

    print(f"Loaded {len(rows)} rows from {csv_path}")

    if not rows:
        print("CSV is empty — nothing to download.")
        raise SystemExit(0)

    # Build work items: (slug, url, filename)
    work_items = []
    skipping = args.resume_after is not None

    for row in rows:
        slug = (row.get("slug") or "").strip()
        if not slug:
            continue

        if skipping:
            if slug == args.resume_after:
                skipping = False
            continue

        urls = parse_pipe_delimited(row.get("attachment", ""))
        if not urls:
            continue

        for url in urls:
            file_name = file_name_from_url(url)
            work_items.append((slug, url, file_name))

    print(f"Attachments to download: {len(work_items)}")

    if args.dry_run:
        for slug, url, file_name in work_items:
            dest = output_dir / slug / file_name
            print(f"  {slug}/{file_name}  ←  {url}")
        print("Dry run — no files downloaded.")
        raise SystemExit(0)

    # Authenticate
    # print(f"Logging in to {args.url} …")
    # session = login(args.url, args.username, args.password)
    session = login("", "", "")

    # Verify login by fetching /home
    # home_url = urljoin(args.url, "/home")
    # home_response = session.get(home_url)
    # home_response.raise_for_status()
    # print("Authenticated.")

    # Download files
    downloaded = 0
    failed = 0

    for slug, url, file_name in work_items:
        slug_dir = output_dir / slug
        slug_dir.mkdir(parents=True, exist_ok=True)

        dest_path = slug_dir / file_name

        # Skip if already downloaded
        if dest_path.exists() and dest_path.stat().st_size > 0:
            print(f"  {slug}/{file_name}: already exists — skipped")
            downloaded += 1
            continue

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

    print(f"\nDone. Downloaded: {downloaded}, Failed: {failed}")
    print(f"Output directory: {output_dir}")


if __name__ == "__main__":
    main()
