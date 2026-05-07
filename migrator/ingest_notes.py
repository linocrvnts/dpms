"""
ingest_notes.py — Migrate patient notes from a CSV into GC Dental System.

Reads a CSV with two columns:
    slug  — patient slug (maps to patient_id via slug_map.json)
    notes — pipe-delimited notes (each segment becomes a separate patient note)

Resolves slugs to patient UUIDs via slug_map.json, then creates each note
via the createPatientNote GraphQL mutation.

Usage:
    python3 ingest_notes.py \
        --csv notes.csv \
        --slug-map slug_map.json \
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
from typing import Optional

import requests

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.WARNING,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("ingest_notes")

# ── GraphQL helpers ────────────────────────────────────────────────────────────

LOGIN_MUTATION = """
mutation Login($input: LoginInput!) {
    login(input: $input) {
        token
    }
}
"""

CREATE_PATIENT_NOTE_MUTATION = """
mutation CreatePatientNote($input: CreatePatientNoteInput!) {
    createPatientNote(input: $input) {
        id
        patientId
        content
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

def blank_to_none(value):
    # type: (Optional[str]) -> Optional[str]
    """Strip and return None for empty strings."""
    if value is None:
        return None
    value = value.strip()
    return value if value else None


def parse_pipe_delimited(value):
    # type: (Optional[str]) -> list[str]
    """Split a pipe-delimited string into a list of stripped, non-empty values."""
    val = blank_to_none(value)
    if val is None:
        return []
    return [item.strip() for item in val.split("|") if item.strip()]


# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Ingest patient notes CSV into GC Dental System")
    parser.add_argument("--csv", default="notes.csv", help="Path to notes CSV file")
    parser.add_argument("--slug-map", default="slug_map.json", help="Path to slug→patient_id mapping")
    parser.add_argument("--api-url", default="http://localhost:8080/graphql", help="GraphQL endpoint")
    parser.add_argument("--email", default="owner@clinic.local", help="Login email")
    parser.add_argument("--password", default="ChangeMe123!", help="Login password")
    parser.add_argument("--dry-run", action="store_true", help="Parse and validate without calling the API")
    args = parser.parse_args()

    csv_path = Path(args.csv)
    if not csv_path.exists():
        log.error("CSV file not found: %s", csv_path)
        sys.exit(1)

    slug_map_path = Path(args.slug_map)
    if not slug_map_path.exists():
        log.error("Slug map not found: %s — run ingest_patients.py first", slug_map_path)
        sys.exit(1)

    # ── Load slug map ──────────────────────────────────────────────────────────
    with open(slug_map_path, encoding="utf-8") as f:
        slug_map = json.load(f)

    log.info("Loaded %d slug mappings from %s", len(slug_map), slug_map_path)

    # ── Read CSV ───────────────────────────────────────────────────────────────
    with open(csv_path, newline="", encoding="utf-8-sig") as f:
        reader = csv.DictReader(f)
        rows = list(reader)

    log.info("Loaded %d rows from %s", len(rows), csv_path)

    if not rows:
        log.warning("CSV is empty — nothing to ingest.")
        sys.exit(0)

    # ── Validate rows and expand pipe-delimited notes ──────────────────────────
    work_items = []  # list of (csv_row_num, slug, patient_id, note_content)

    for i, row in enumerate(rows, start=1):
        slug = blank_to_none(row.get("slug"))

        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue

        if slug not in slug_map:
            log.warning("Row %d [%s]: slug not in slug_map — skipped", i, slug)
            continue

        patient_id = slug_map[slug]
        notes = parse_pipe_delimited(row.get("notes"))

        if not notes:
            log.debug("Row %d [%s]: no notes — skipped", i, slug)
            continue

        for note_content in notes:
            if len(note_content) > 5000:
                log.warning(
                    "Row %d [%s]: note exceeds 5000 chars (%d) — truncating",
                    i, slug, len(note_content),
                )
                note_content = note_content[:5000]

            work_items.append((i, slug, patient_id, note_content))

    log.info(
        "Valid notes: %d from %d rows",
        len(work_items), len(rows),
    )

    if args.dry_run:
        log.info("Dry run — skipping API calls.")
        for row_num, slug, patient_id, note_content in work_items:
            preview = note_content[:80] + ("…" if len(note_content) > 80 else "")
            log.info("Row %d [%s] → %s | %s", row_num, slug, patient_id, preview)
        sys.exit(0)

    # ── Authenticate ───────────────────────────────────────────────────────────
    session = requests.Session()
    log.info("Logging in as %s …", args.email)
    data = gql(args.api_url, LOGIN_MUTATION, {"input": {"email": args.email, "password": args.password}}, session=session)

    token = data["login"].get("token") or None
    if token:
        log.info("Authenticated (token mode).")
    elif session.cookies.get("token"):
        log.info("Authenticated (cookie mode).")
    else:
        log.error("Login succeeded but no token received (body or cookie). Check API configuration.")
        sys.exit(1)

    # ── Ingest ─────────────────────────────────────────────────────────────────
    created = 0
    skipped = 0
    error_summary = {}  # message → list of (row, slug)

    for row_num, slug, patient_id, note_content in work_items:
        try:
            result = gql(args.api_url, CREATE_PATIENT_NOTE_MUTATION, {
                "input": {
                    "patientId": patient_id,
                    "content": note_content,
                },
            }, token=token, session=session)
            created += 1
            note_id = result["createPatientNote"]["id"]
            preview = note_content[:60] + ("…" if len(note_content) > 60 else "")
            log.info("Row %d  ✓  [%s] → %s | %s", row_num, slug, note_id, preview)
        except RuntimeError as exc:
            msg = str(exc)
            log.error("Row %d  ✗  [%s] %s", row_num, slug, msg)
            skipped += 1
            error_summary.setdefault(msg, []).append((row_num, slug))

    log.info("Done. Created: %d, Skipped: %d", created, skipped)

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
