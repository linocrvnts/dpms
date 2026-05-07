"""
Scrape patient attachments into a CSV with pipe-delimited values.

Columns: slug, attachment (pipe-delimited hrefs), description (pipe-delimited texts)

Usage:
    python scrape_attachments.py --url https://example.com/login --username myuser --password mypass
"""

import argparse
import csv
import os
import time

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
        from urllib.parse import urljoin

        post_url = urljoin(base_url, action)

    # 4. POST the credentials
    response = session.post(post_url, data=payload)
    response.raise_for_status()

    return session


def main():
    parser = argparse.ArgumentParser(description="Scrape patient attachments.")
    parser.add_argument("--url", required=True, help="Login page URL")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    parser.add_argument("--resume-after", default=None, help="Skip all slugs up to and including this one, then resume")
    args = parser.parse_args()

    session = login(args.url, args.username, args.password)

    from urllib.parse import urljoin

    # Fetch /home after successful login
    home_url = urljoin(args.url, "/home")
    home_response = session.get(home_url)
    home_response.raise_for_status()

    # Load slugs from slugs.csv
    slugs_path = os.path.join(os.path.dirname(__file__) or ".", "slugs.csv")
    with open(slugs_path, "r", newline="", encoding="utf-8") as f:
        slug_entries = list(csv.DictReader(f))

    csv_path = os.path.join(os.path.dirname(__file__) or ".", "attachments.csv")

    if not args.resume_after and os.path.isfile(csv_path):
        os.remove(csv_path)

    for entry in slug_entries:
        slug = entry["slug"]

        # --resume-after: skip everything until we pass the target slug
        if args.resume_after:
            if slug == args.resume_after:
                args.resume_after = None  # found it — start processing from the next one
            continue

        # Visit the attachments page for this patient
        attachments_url = urljoin(args.url, f"/patient/attachments/{slug}")
        attachments_response = session.get(attachments_url)
        attachments_response.raise_for_status()

        attachments_soup = BeautifulSoup(attachments_response.text, "html.parser")
        table = attachments_soup.find("table")

        attachment_hrefs = []
        descriptions = []

        if table:
            rows = table.find("tbody")
            if rows:
                rows = rows.find_all("tr")
            else:
                rows = table.find_all("tr")[1:]  # skip header row

            for row in rows:
                tds = row.find_all("td")
                if len(tds) < 2:
                    continue

                # First td: attachment link
                a_tag = tds[0].find("a")
                if a_tag:
                    attachment_hrefs.append(a_tag.get("href", "").strip())
                else:
                    attachment_hrefs.append("")

                # Second td: description
                desc = tds[1].get_text(strip=True)
                descriptions.append(desc)

        # Pipe-delimit multiple attachments into single cells
        attachment_cell = "|".join(attachment_hrefs)
        description_cell = "|".join(descriptions)

        # Append to CSV; write headers only if file is empty/missing
        file_exists = os.path.isfile(csv_path) and os.path.getsize(csv_path) > 0

        with open(csv_path, "a", newline="", encoding="utf-8") as f:
            writer = csv.writer(f, quoting=csv.QUOTE_ALL)
            if not file_exists:
                writer.writerow(["slug", "attachment", "description"])
            writer.writerow([slug, attachment_cell, description_cell])

        print(f"{slug}: {len(attachment_hrefs)} attachment(s)")
        time.sleep(1)

    print(f"Done. Output: {csv_path}")


if __name__ == "__main__":
    main()
