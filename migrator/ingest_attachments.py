"""
ingest_attachments.py — Migrate patient attachments from attachments.csv into GC Dental System.

Reads attachments.csv, resolves slugs to patient UUIDs via slug_map.json,
downloads each file from its HTTPS URL, uploads it to S3 via boto3, then
links it to the patient via the addPatientAttachment GraphQL mutation.

CSV columns:
    slug         — patient slug (maps to patient_id via slug_map.json)
    attachment   — pipe-delimited HTTPS URLs to download
    description  — pipe-delimited descriptions (positionally matched to attachments)

Usage:
    python3 ingest_attachments.py \
        --csv attachments.csv \
        --slug-map slug_map.json \
        --bucket gcds-patient-records-storage-dev \
        --api-url http://localhost:8080/graphql \
        --email owner@clinic.local \
        --password 'ChangeMe123!'

Requirements:
    pip install requests boto3
"""

import argparse
import csv
import json
import logging
import mimetypes
import os
import sys
import tempfile
import uuid
from pathlib import Path
from typing import Optional
from urllib.parse import unquote, urlparse

import boto3
import requests

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.WARNING,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("ingest_attachments")

# ── GraphQL helpers ────────────────────────────────────────────────────────────

LOGIN_MUTATION = """
mutation Login($input: LoginInput!) {
    login(input: $input) {
        token
    }
}
"""

ADD_PATIENT_ATTACHMENT_MUTATION = """
mutation AddPatientAttachment($input: AddPatientAttachmentInput!) {
    addPatientAttachment(input: $input) {
        id
        fileName
        category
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


# ── File helpers ───────────────────────────────────────────────────────────────

# Allowed MIME types for the "attachment" upload purpose (mirrors backend config).
ALLOWED_CONTENT_TYPES = {"image/jpeg", "image/png", "image/webp", "application/pdf"}

# Maximum file size: 20 MB (mirrors backend config).
MAX_FILE_SIZE = 20 * 1024 * 1024

# HTTP timeout for downloading files (seconds).
DOWNLOAD_TIMEOUT = 60


def guess_content_type(file_name):
    # type: (str) -> str
    """Guess MIME type from file name/extension. Falls back to application/octet-stream."""
    mime, _ = mimetypes.guess_type(file_name)
    return mime or "application/octet-stream"


def guess_category(content_type, file_name):
    # type: (str, str) -> str
    """Infer attachment category from content type and file name."""
    lower_name = file_name.lower()

    if content_type == "application/pdf":
        return "document"

    if content_type.startswith("image/"):
        # Heuristic: file names containing "xray", "x-ray", or "radiograph" → xray
        if any(kw in lower_name for kw in ("xray", "x-ray", "radiograph")):
            return "xray"
        return "photo"

    return "other"


def file_name_from_url(url):
    # type: (str) -> str
    """Extract a human-readable file name from a URL path."""
    parsed = urlparse(url)
    path = unquote(parsed.path)
    name = Path(path).name
    return name if name else "unknown"


def download_file(url, dest_path):
    # type: (str, Path) -> int
    """Download a file from a URL to a local path. Returns file size in bytes."""
    resp = requests.get(url, stream=True, timeout=DOWNLOAD_TIMEOUT)
    resp.raise_for_status()

    size = 0
    with open(dest_path, "wb") as f:
        for chunk in resp.iter_content(chunk_size=8192):
            f.write(chunk)
            size += len(chunk)

    return size


# ── S3 key generation ──────────────────────────────────────────────────────────

def generate_s3_key(patient_id, file_name):
    # type: (str, str) -> str
    """Generate an S3 key matching the backend key format.

    Layout: attachments/{patient_id}/{uuid}.{ext}
    """
    ext = file_name.rsplit(".", 1)[-1].lower() if "." in file_name else "bin"
    return f"attachments/{patient_id}/{uuid.uuid4()}.{ext}"


# ── Upload logic ───────────────────────────────────────────────────────────────

def upload_from_url(api_url, token, patient_id, file_url, description=None,
                    skip_s3=False, s3_client=None, bucket=None, session=None):
    # type: (str, str, str, str, Optional[str], bool, Optional[object], Optional[str], Optional[requests.Session]) -> dict
    """
    Download a file from a URL, upload it to S3 via boto3, and link it to a patient.

    Steps:
        1. Download file from URL to a temp file
        2. Validate content type and size
        3. Upload to S3 with boto3  (skipped when skip_s3=True)
        4. addPatientAttachment → link to patient record
    """
    file_name = file_name_from_url(file_url)
    content_type = guess_content_type(file_name)
    category = guess_category(content_type, file_name)

    # Validate content type before downloading
    if content_type not in ALLOWED_CONTENT_TYPES:
        raise ValueError(
            f"Content type '{content_type}' not allowed for '{file_name}'. "
            f"Accepted: {', '.join(sorted(ALLOWED_CONTENT_TYPES))}"
        )

    # Download to a temp file
    with tempfile.NamedTemporaryFile(delete=False, suffix=Path(file_name).suffix) as tmp:
        tmp_path = Path(tmp.name)

    try:
        file_size = download_file(file_url, tmp_path)

        # Validate file size
        if file_size == 0:
            raise ValueError(f"Downloaded file '{file_name}' is empty (0 bytes)")

        if file_size > MAX_FILE_SIZE:
            raise ValueError(
                f"File '{file_name}' is {file_size / (1024*1024):.1f} MB, "
                f"exceeds maximum of {MAX_FILE_SIZE / (1024*1024):.0f} MB"
            )

        # Generate S3 key
        s3_key = generate_s3_key(patient_id, file_name)

        # Upload to S3 via boto3 (unless skipped)
        if not skip_s3:
            if s3_client is None or bucket is None:
                raise ValueError("s3_client and bucket are required when S3 upload is enabled")
            s3_client.upload_file(
                str(tmp_path),
                bucket,
                s3_key,
                ExtraArgs={"ContentType": content_type},
            )

        # Link attachment to patient
        result = gql(api_url, ADD_PATIENT_ATTACHMENT_MUTATION, {
            "input": {
                "patientId": patient_id,
                "key": s3_key,
                "fileName": file_name,
                "contentType": content_type,
                "fileSize": file_size,
                "category": category,
                "description": description,
            },
        }, token=token, session=session)

        return result["addPatientAttachment"]
    finally:
        # Clean up temp file
        try:
            tmp_path.unlink()
        except OSError:
            pass


# ── Row parsing ────────────────────────────────────────────────────────────────

def parse_pipe_delimited(value):
    # type: (Optional[str]) -> list[str]
    """Split a pipe-delimited string into a list of stripped, non-empty values."""
    val = blank_to_none(value)
    if val is None:
        return []
    return [item.strip() for item in val.split("|") if item.strip()]


# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Ingest attachments.csv into GC Dental System")
    parser.add_argument("--csv", default="attachments.csv", help="Path to attachments.csv")
    parser.add_argument("--slug-map", default="slug_map.json", help="Path to slug→patient_id mapping")
    parser.add_argument("--api-url", default="http://localhost:8080/graphql", help="GraphQL endpoint")
    parser.add_argument("--email", default="owner@clinic.local", help="Login email")
    parser.add_argument("--password", default="ChangeMe123!", help="Login password")
    parser.add_argument("--bucket", default=None, help="S3 bucket for patient files (PATIENT_FILES_BUCKET). Required unless --skip-s3")
    parser.add_argument("--s3-region", default="ap-southeast-1", help="AWS region for S3 (default: ap-southeast-1)")
    parser.add_argument("--skip-s3", action="store_true", help="Skip S3 upload — create DB records with placeholder keys only (files must be uploaded separately)")
    parser.add_argument("--dry-run", action="store_true", help="Parse and validate without downloading or calling the API")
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

    # ── Validate rows and expand pipe-delimited fields ─────────────────────────
    work_items = []  # list of (csv_row_num, slug, patient_id, url, file_name, description)

    for i, row in enumerate(rows, start=1):
        slug = blank_to_none(row.get("slug"))

        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue

        if slug not in slug_map:
            log.warning("Row %d [%s]: slug not in slug_map — skipped", i, slug)
            continue

        patient_id = slug_map[slug]
        urls = parse_pipe_delimited(row.get("attachment"))
        descriptions = parse_pipe_delimited(row.get("description"))

        if not urls:
            log.debug("Row %d [%s]: no attachments — skipped", i, slug)
            continue

        for j, url in enumerate(urls):
            description = descriptions[j] if j < len(descriptions) else None

            # Basic URL validation
            parsed = urlparse(url)
            if parsed.scheme not in ("http", "https"):
                log.warning("Row %d [%s]: invalid URL scheme '%s' for %s — skipped", i, slug, parsed.scheme, url)
                continue

            file_name = file_name_from_url(url)
            content_type = guess_content_type(file_name)

            if content_type not in ALLOWED_CONTENT_TYPES:
                log.warning(
                    "Row %d [%s]: unsupported type '%s' for %s — skipped",
                    i, slug, content_type, file_name,
                )
                continue

            work_items.append((i, slug, patient_id, url, file_name, description))

    log.info(
        "Valid attachments: %d from %d rows",
        len(work_items), len(rows),
    )

    if args.dry_run:
        log.info("Dry run — skipping downloads and API calls.")
        for row_num, slug, patient_id, url, file_name, description in work_items:
            category = guess_category(guess_content_type(file_name), file_name)
            log.info(
                "Row %d [%s] → %s | %s (%s) | %s",
                row_num, slug, patient_id, file_name, category,
                description or "(no description)",
            )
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

    # ── S3 client ──────────────────────────────────────────────────────────────
    s3_client = None
    bucket = args.bucket

    if args.skip_s3:
        log.info("--skip-s3 enabled — S3 uploads will be skipped, DB records only.")
    else:
        if not bucket:
            log.error("--bucket is required when S3 upload is enabled (omit only with --skip-s3)")
            sys.exit(1)
        s3_client = boto3.client("s3", region_name=args.s3_region)
        log.info("S3 client ready — bucket: %s, region: %s", bucket, args.s3_region)

    # ── Ingest ─────────────────────────────────────────────────────────────────
    uploaded = 0
    skipped = 0
    error_summary = {}  # message → list of (row, slug, filename)

    for row_num, slug, patient_id, url, file_name, description in work_items:
        try:
            result = upload_from_url(
                args.api_url, token, patient_id, url, description,
                skip_s3=args.skip_s3,
                s3_client=s3_client,
                bucket=bucket,
                session=session,
            )
            uploaded += 1
            log.info(
                "Row %d  ✓  [%s] %s → %s (category: %s)",
                row_num, slug, file_name, result["id"], result["category"],
            )
        except (RuntimeError, ValueError, requests.RequestException) as exc:
            msg = str(exc)
            log.error("Row %d  ✗  [%s] %s — %s", row_num, slug, file_name, msg)
            skipped += 1
            error_summary.setdefault(msg, []).append((row_num, slug, file_name))

    log.info("Done. Uploaded: %d, Skipped: %d", uploaded, skipped)

    # ── Error summary ──────────────────────────────────────────────────────────
    if error_summary:
        print("\n── Error Summary ────────────────────────────────────────────")
        for msg, occurrences in sorted(error_summary.items(), key=lambda x: -len(x[1])):
            print(f"\n  [{len(occurrences)}x] {msg}")
            for row_num, slug, filename in occurrences:
                print(f"        Row {row_num}  [{slug}]  {filename}")
        print(f"\n  Total unique errors: {len(error_summary)}")
        print(f"  Total failed rows:   {sum(len(v) for v in error_summary.values())}")
        print("─────────────────────────────────────────────────────────────")
    else:
        print("\n✓ No errors encountered.")


if __name__ == "__main__":
    main()
