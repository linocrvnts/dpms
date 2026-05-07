"""
ingest_patients.py — Migrate patient data from patients.csv into GC Dental System.

Reads patients.csv, maps columns to the system's createPatient GraphQL mutation,
and ingests each row via the API. Produces a slug→patient_id mapping file
(slug_map.json) for use by subsequent CSV migrations.

Usage:
    python3 ingest_patients.py \
        --csv patients.csv \
        --api-url http://localhost:8080/graphql \
        --email owner@clinic.local \
        --password 'ChangeMe123!'

Requirements:
    pip install requests
"""

import argparse
import csv
import json
import logging
import sys
from pathlib import Path
from typing import Dict, Optional

import requests

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.WARNING,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("ingest_patients")

# ── GraphQL helpers ────────────────────────────────────────────────────────────

LOGIN_MUTATION = """
mutation Login($input: LoginInput!) {
    login(input: $input) {
        token
    }
}
"""

CREATE_PATIENT_MUTATION = """
mutation CreatePatient($input: CreatePatientInput!) {
    createPatient(input: $input) {
        id
        firstName
        lastName
    }
}
"""


def gql(url, query, variables, token=None, session=None):
    # type: (str, str, dict, Optional[str], Optional[requests.Session]) -> dict
    """Execute a GraphQL request and return the data dict. Raises on errors."""
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"

    client = session or requests
    resp = client.post(url, json={"query": query, "variables": variables}, headers=headers)
    resp.raise_for_status()
    body = resp.json()

    if body.get("errors"):
        raise RuntimeError(body["errors"][0]["message"])

    return body["data"]


# ── Value normalisation ────────────────────────────────────────────────────────

GENDER_MAP = {
    "male":   "MALE",
    "female": "FEMALE",
    "m":      "MALE",
    "f":      "FEMALE",
    "other":  "OTHER",
}

CIVIL_STATUS_MAP = {
    "single":    "SINGLE",
    "married":   "MARRIED",
    "widowed":   "WIDOWED",
    "separated": "SEPARATED",
    "divorced":  "DIVORCED",
    "annulled":  "ANNULLED",
}


def blank_to_none(value):
    # type: (Optional[str]) -> Optional[str]
    """Strip, collapse double spaces, return None for empty strings."""
    if value is None:
        return None
    import re
    value = value.strip()
    value = re.sub(r"\s{2,}", " ", value)
    return value if value else None


def clean_name(value):
    # type: (Optional[str]) -> Optional[str]
    """Proper-case a name field (strip + collapse spaces + title case)."""
    val = blank_to_none(value)
    if val is None:
        return None
    return val.title()


def clean_email(value):
    # type: (Optional[str]) -> Optional[str]
    """Lowercase an email field."""
    val = blank_to_none(value)
    if val is None:
        return None
    return val.lower()


def normalise_gender(raw):
    # type: (Optional[str]) -> Optional[str]
    val = blank_to_none(raw)
    if val is None:
        return None
    return GENDER_MAP.get(val.lower())


def normalise_civil_status(raw):
    # type: (Optional[str]) -> Optional[str]
    val = blank_to_none(raw)
    if val is None:
        return None
    return CIVIL_STATUS_MAP.get(val.lower())


def normalise_date(raw):
    # type: (Optional[str]) -> Optional[str]
    """Accept common date formats and return YYYY-MM-DD or None."""
    val = blank_to_none(raw)
    if val is None:
        return None

    from datetime import datetime

    for fmt in ("%Y-%m-%d", "%m/%d/%Y", "%d/%m/%Y", "%m-%d-%Y", "%d-%m-%Y"):
        try:
            return datetime.strptime(val, fmt).strftime("%Y-%m-%d")
        except ValueError:
            continue

    log.warning("Unparseable date: %s — skipping", val)
    return None


# ── Row → mutation input ───────────────────────────────────────────────────────

def row_to_input(row: dict) -> dict:
    """
    Map a CSV row to a CreatePatientInput dict.

    CSV columns → system fields:
        first_name                  → firstName
        middle_name                 → middleName
        last_name                   → lastName
        nickname                    → nickname
        date_of_birth               → dateOfBirth
        gender                      → gender
        civil_status                → civilStatus
        religion                    → religion
        nationality                 → nationality
        home_address                → address
        mobile_number               → phone
        email_address               → email
        name (emergency contact)    → emergencyContactName
        relationship                → emergencyContactRelationship
        contact_number              → emergencyContactPhone
        school                      → school
        company                     → company
        occupation                  → occupation
        office_number               → officePhone
        referred_by                 → referredByName
        referred_by_contact_number  → referredByPhone

    Skipped (no system equivalent):
        slug, home_number, fax_number, fb_url, school_year
    """
    return {
        "firstName":                    clean_name(row.get("first_name")),
        "middleName":                   clean_name(row.get("middle_name")),
        "lastName":                     clean_name(row.get("last_name")),
        "nickname":                     clean_name(row.get("nickname")),
        "dateOfBirth":                  normalise_date(row.get("date_of_birth")),
        "gender":                       normalise_gender(row.get("gender")) or "OTHER",
        "civilStatus":                  normalise_civil_status(row.get("civil_status")),
        "religion":                     blank_to_none(row.get("religion")),
        "nationality":                  blank_to_none(row.get("nationality")),
        "address":                      blank_to_none(row.get("home_address")),
        "phone":                        blank_to_none(row.get("mobile_number")),
        "email":                        clean_email(row.get("email_address")),
        "emergencyContactName":         clean_name(row.get("name")),
        "emergencyContactRelationship": blank_to_none(row.get("relationship")),
        "emergencyContactPhone":        blank_to_none(row.get("contact_number")),
        "school":                       blank_to_none(row.get("school")),
        "company":                      blank_to_none(row.get("company")),
        "occupation":                   blank_to_none(row.get("occupation")),
        "officePhone":                  blank_to_none(row.get("office_number")),
        "referredByName":               clean_name(row.get("referred_by")),
        "referredByPhone":              blank_to_none(row.get("referred_by_contact_number")),
    }


# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Ingest patients.csv into GC Dental System")
    parser.add_argument("--csv", default="patients.csv", help="Path to patients.csv")
    parser.add_argument("--api-url", default="http://localhost:8080/graphql", help="GraphQL endpoint")
    parser.add_argument("--email", default="owner@clinic.local", help="Login email")
    parser.add_argument("--password", default="ChangeMe123!", help="Login password")
    parser.add_argument("--output", default="slug_map.json", help="Output slug→id mapping file")
    parser.add_argument("--dry-run", action="store_true", help="Parse and validate without calling the API")
    args = parser.parse_args()

    csv_path = Path(args.csv)
    if not csv_path.exists():
        log.error("CSV file not found: %s", csv_path)
        sys.exit(1)

    # ── Read CSV ───────────────────────────────────────────────────────────────
    with open(csv_path, newline="", encoding="utf-8-sig") as f:
        reader = csv.DictReader(f)
        rows = list(reader)

    log.info("Loaded %d rows from %s", len(rows), csv_path)

    if not rows:
        log.warning("CSV is empty — nothing to ingest.")
        sys.exit(0)

    # ── Validate required fields — skip empty/incomplete rows ─────────────────
    valid_rows = []
    for i, row in enumerate(rows, start=1):
        slug = blank_to_none(row.get("slug"))
        first = blank_to_none(row.get("first_name"))
        last = blank_to_none(row.get("last_name"))
        dob = normalise_date(row.get("date_of_birth"))
        gender = normalise_gender(row.get("gender"))

        # Completely empty row (no slug, no name) — silently skip
        if not slug and not first and not last:
            log.debug("Row %d: blank row — skipped", i)
            continue

        # Has a slug but missing critical fields — warn and skip
        missing = []
        if not slug:
            missing.append("slug")
        if not first:
            missing.append("first_name")
        if not last:
            missing.append("last_name")
        if not dob:
            missing.append("date_of_birth")

        if missing:
            log.warning("Row %d [%s]: missing %s — skipped", i, slug or "?", ", ".join(missing))
            continue

        if not gender:
            log.warning("Row %d [%s]: missing gender — will default to OTHER", i, slug)

        valid_rows.append((i, row))

    log.info("Valid rows: %d / %d (skipped %d)", len(valid_rows), len(rows), len(rows) - len(valid_rows))

    if args.dry_run:
        log.info("Dry run — skipping API calls.")
        for i, row in valid_rows:
            inp = row_to_input(row)
            log.info("Row %d [%s]: %s %s", i, row["slug"], inp["firstName"], inp["lastName"])
        sys.exit(0)

    # ── Authenticate ───────────────────────────────────────────────────────────
    # Use a requests.Session so that Set-Cookie headers from the login response
    # are automatically sent back on subsequent requests. This handles cookie-mode
    # deployments where the token is stripped from the body and set as HttpOnly.
    session = requests.Session()
    log.info("Logging in as %s …", args.email)
    data = gql(args.api_url, LOGIN_MUTATION, {"input": {"email": args.email, "password": args.password}}, session=session)

    # Local mode returns the token in the body; cookie mode returns it via Set-Cookie.
    token = data["login"].get("token") or None
    if token:
        log.info("Authenticated (token mode).")
    elif session.cookies.get("token"):
        log.info("Authenticated (cookie mode).")
    else:
        log.error("Login succeeded but no token received (body or cookie). Check API configuration.")
        sys.exit(1)

    # ── Ingest ─────────────────────────────────────────────────────────────────
    slug_map = {}  # type: Dict[str, str]
    created = 0
    skipped = 0
    error_summary = {}  # type: Dict[str, list]  # message → list of (row, slug)

    for i, row in valid_rows:
        slug = row["slug"].strip()
        inp = row_to_input(row)

        try:
            result = gql(args.api_url, CREATE_PATIENT_MUTATION, {"input": inp}, token=token, session=session)
            patient_id = result["createPatient"]["id"]
            slug_map[slug] = patient_id
            created += 1
            log.info(
                "Row %d  ✓  [%s] → %s  (%s %s)",
                i, slug, patient_id, inp["firstName"], inp["lastName"],
            )
        except RuntimeError as exc:
            msg = str(exc)
            if "same name and date of birth already exists" in msg:
                log.warning("Row %d  ⊘  [%s] duplicate — %s %s (skipped)", i, slug, inp["firstName"], inp["lastName"])
                skipped += 1
            else:
                log.error("Row %d  ✗  [%s] %s", i, slug, msg)
                skipped += 1
            error_summary.setdefault(msg, []).append((i, slug))

    # ── Write slug map ─────────────────────────────────────────────────────────
    output_path = Path(args.output)
    with open(output_path, "w", encoding="utf-8") as f:
        json.dump(slug_map, f, indent=2)

    log.info("Done. Created: %d, Skipped: %d", created, skipped)
    log.info("Slug map written to %s", output_path)

    # ── Error summary ──────────────────────────────────────────────────────────
    if error_summary:
        print("\n── Error Summary ────────────────────────────────────────────")
        for msg, occurrences in sorted(error_summary.items(), key=lambda x: -len(x[1])):
            print(f"\n  [{len(occurrences)}x] {msg}")
            for row_num, slug in occurrences:
                print(f"        Row {row_num}  [{slug}]")
        print(f"\n  Total unique errors: {len(error_summary)}")
        print(f"  Total failed rows:   {sum(len(v) for v in error_summary.values())}")
        print("─────────────────────────────────────────────────────────────")
    else:
        print("\n✓ No errors encountered.")


if __name__ == "__main__":
    main()
