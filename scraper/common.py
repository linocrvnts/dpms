"""
Shared utilities for scraper scripts.
"""

import os
from urllib.parse import urljoin

import psycopg2
import requests
from bs4 import BeautifulSoup
from dotenv import load_dotenv

load_dotenv()


def get_db_connection():
    """Get a psycopg2 connection from DATABASE_URL env var."""
    database_url = os.environ.get("DATABASE_URL")
    if not database_url:
        raise RuntimeError("DATABASE_URL not set. Add it to .env or export it.")
    return psycopg2.connect(database_url)


def login(base_url, username, password):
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

    # GET the login page to pick up cookies / CSRF tokens
    login_page = session.get(base_url)
    login_page.raise_for_status()

    soup = BeautifulSoup(login_page.text, "html.parser")
    form = soup.find("form", action=f"{base_url}/login/validate")

    if not form:
        raise ValueError("Could not find the login form on the page.")

    # Build the POST payload from the form's input fields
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

    # Resolve the form action to an absolute URL
    action = form.get("action", "")
    if action.startswith("http"):
        post_url = action
    else:
        post_url = urljoin(base_url, action)

    # POST the credentials
    response = session.post(post_url, data=payload)
    response.raise_for_status()

    # Verify by fetching /home
    home_url = urljoin(base_url, "/home")
    home_response = session.get(home_url)
    home_response.raise_for_status()

    return session
