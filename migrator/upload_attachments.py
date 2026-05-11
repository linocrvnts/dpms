"""
upload_attachments.py — Single-pass attachment migration: S3 upload + DB insert.

Reads staging_attachments from the staging DB, resolves slug → patient_id via
slug_map.json, uploads local files to S3, and inserts patient_attachments rows
in the target DB.

Prerequisites:
    - transform.py patients must have been run (slug_map.json exists)
    - scrape_attachment_files.py must have downloaded files to scraper/attachments/

Idempotent: skips files already linked to the patient (by patient_id + file_name).

Usage:
    python3 upload_attachments.py
    python3 upload_attachments.py --slug SomeSlug
    python3 upload_attachments.py --dry-run
    python3 upload_attachments.py --skip-s3   # DB records only, no S3 upload

Environment (.env):
    STAGING_DATABASE_URL=postgres://...
    TARGET_DATABASE_URL=postgres://...
    PATIENT_FILES_BUCKET=cervantiq-patient-records-storage-dev
    S3_REGION=us-west-2
"""

import argparse
import json
import logging
import mimetypes
import os
import sys
import uuid
from datetime import datetime
from pathlib import Path
from urllib.parse import unquote, urlparse

import boto3
import psycopg2
import psycopg2.extras
from dotenv import load_dotenv

load_dotenv()

# ── Logging ────────────────────────────────────────────────────────────────────

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s  %(levelname)-7s  %(message)s",
    datefmt="%H:%M:%S",
)
log = logging.getLogger("upload_attachments")

# ── Database connections ───────────────────────────────────────────────────────


def get_staging_conn():
    url = os.environ.get("STAGING_DATABASE_URL")
    if not url:
        raise RuntimeError("STAGING_DATABASE_URL not set.")
    return psycopg2.connect(url)


def get_target_conn():
    url = os.environ.get("TARGET_DATABASE_URL")
    if not url:
        raise RuntimeError("TARGET_DATABASE_URL not set.")
    return psycopg2.connect(url)


# ── Slug map ───────────────────────────────────────────────────────────────────

SLUG_MAP_PATH = Path(__file__).parent / "slug_map.json"


def load_slug_map():
    if SLUG_MAP_PATH.exists():
        with open(SLUG_MAP_PATH, encoding="utf-8") as f:
            return json.load(f)
    return {}


# ── File helpers ───────────────────────────────────────────────────────────────

ATTACHMENTS_DIR = Path(__file__).parent.parent / "scraper" / "attachments"


def file_name_from_url(url):
    """Extract a human-readable file name from a URL path."""
    parsed = urlparse(url)
    path = unquote(parsed.path)
    name = Path(path).name
    return name if name else "unknown"


def guess_content_type(file_name):
    """Guess MIME type from file name/extension."""
    mime, _ = mimetypes.guess_type(file_name)
    return mime or "application/octet-stream"


def guess_category(content_type, file_name):
    """Infer attachment category from content type and file name."""
    lower_name = file_name.lower()

    if content_type == "application/pdf":
        return "document"

    if content_type.startswith("image/"):
        if any(kw in lower_name for kw in ("xray", "x-ray", "radiograph")):
            return "xray"
        return "photo"

    return "other"


def generate_s3_key(patient_id, file_name):
    """Generate an S3 key matching the backend key format."""
    ext = file_name.rsplit(".", 1)[-1].lower() if "." in file_name else "bin"
    return f"attachments/{patient_id}/{uuid.uuid4()}.{ext}"


def blank_to_none(value):
    if value is None:
        return None
    value = value.strip()
    return value if value else None


# ── Main ───────────────────────────────────────────────────────────────────────


def main():
    parser = argparse.ArgumentParser(
        description="Upload attachment files to S3 and create DB records."
    )
    parser.add_argument("--slug", default=None, help="Process a specific slug only")
    parser.add_argument("--dry-run", action="store_true", help="Validate without uploading or writing")
    parser.add_argument("--skip-s3", action="store_true", help="Create DB records only (no S3 upload)")
    parser.add_argument("--bucket", default=None, help="S3 bucket (overrides PATIENT_FILES_BUCKET env)")
    parser.add_argument("--region", default=None, help="S3 region (overrides S3_REGION env)")
    args = parser.parse_args()

    # ── Load slug map ──────────────────────────────────────────────────────────
    slug_map = load_slug_map()
    if not slug_map:
        log.error("slug_map.json is empty — run 'transform.py patients' first.")
        sys.exit(1)

    log.info("Loaded %d slug mappings.", len(slug_map))

    # ── S3 setup ───────────────────────────────────────────────────────────────
    bucket = args.bucket or os.environ.get("PATIENT_FILES_BUCKET")
    region = args.region or os.environ.get("S3_REGION", "us-west-2")
    s3_client = None

    if not args.skip_s3 and not args.dry_run:
        if not bucket:
            log.error("No S3 bucket specified. Use --bucket or set PATIENT_FILES_BUCKET.")
            sys.exit(1)
        s3_client = boto3.client("s3", region_name=region)
        log.info("S3 ready — bucket: %s, region: %s", bucket, region)

    # ── Connect to databases ───────────────────────────────────────────────────
    staging_conn = get_staging_conn()
    target_conn = get_target_conn()

    # ── Read staging attachments ───────────────────────────────────────────────
    with staging_conn.cursor(cursor_factory=psycopg2.extras.DictCursor) as cur:
        if args.slug:
            cur.execute("SELECT * FROM staging_attachments WHERE slug = %s", (args.slug,))
        else:
            cur.execute("SELECT * FROM staging_attachments ORDER BY slug")
        rows = cur.fetchall()

    log.info("Staging rows: %d", len(rows))

    if not rows:
        log.info("Nothing to process.")
        staging_conn.close()
        target_conn.close()
        return

    # ── Pre-fetch existing patient IDs and already-uploaded attachments ────────
    existing_patient_ids = set()
    existing_attachments = set()  # (patient_id, file_name) pairs

    with target_conn.cursor() as tcur:
        tcur.execute("SELECT id::text FROM patients")
        existing_patient_ids = {r[0] for r in tcur.fetchall()}

        # Get already-uploaded attachments to skip duplicates
        tcur.execute(
            "SELECT patient_id::text, file_name FROM patient_attachments WHERE deleted_at IS NULL"
        )
        existing_attachments = {(r[0], r[1]) for r in tcur.fetchall()}

    log.info("Target DB: %d patients, %d existing attachments.", len(existing_patient_ids), len(existing_attachments))

    # ── Process ────────────────────────────────────────────────────────────────
    uploaded = 0
    skipped = 0
    failed = 0
    failures = []  # (slug, file_name, reason)

    for row in rows:
        slug = row["slug"]
        urls = row["urls"] or []
        descriptions = row["descriptions"] or []

        if slug not in slug_map:
            for url in urls:
                if url:
                    failures.append((slug, file_name_from_url(url), "not in slug_map"))
            skipped += len(urls)
            continue

        patient_id = slug_map[slug]

        if patient_id not in existing_patient_ids:
            for url in urls:
                if url:
                    failures.append((slug, file_name_from_url(url), "patient not in target DB"))
            skipped += len(urls)
            continue

        for i, url in enumerate(urls):
            if not url:
                continue

            file_name = file_name_from_url(url)
            description = descriptions[i] if i < len(descriptions) else None
            description = blank_to_none(description)

            # Skip if already uploaded
            if (patient_id, file_name) in existing_attachments:
                log.debug("[%s]: %s already exists — skipped", slug, file_name)
                skipped += 1
                continue

            # Check local file exists
            local_file = ATTACHMENTS_DIR / slug / file_name
            if not local_file.exists():
                reason = f"local file not found: {local_file}"
                log.warning("[%s]: %s — %s", slug, file_name, reason)
                failures.append((slug, file_name, reason))
                failed += 1
                continue

            file_size = local_file.stat().st_size
            if file_size == 0:
                reason = "local file is empty (0 bytes)"
                log.warning("[%s]: %s — %s", slug, file_name, reason)
                failures.append((slug, file_name, reason))
                failed += 1
                continue

            content_type = guess_content_type(file_name)
            category = guess_category(content_type, file_name)
            s3_key = generate_s3_key(patient_id, file_name)

            if args.dry_run:
                log.info("[%s]: %s (%s, %d bytes) → %s — would upload", slug, file_name, category, file_size, s3_key)
                uploaded += 1
                continue

            # Upload to S3
            if not args.skip_s3:
                try:
                    s3_client.upload_file(
                        str(local_file),
                        bucket,
                        s3_key,
                        ExtraArgs={"ContentType": content_type},
                    )
                except Exception as exc:
                    reason = f"S3 upload failed: {exc}"
                    log.error("[%s]: %s — %s", slug, file_name, reason)
                    failures.append((slug, file_name, reason))
                    failed += 1
                    continue

            # Insert DB record
            with target_conn.cursor() as tcur:
                try:
                    tcur.execute("SAVEPOINT sp_attach")
                    tcur.execute(
                        """
                        INSERT INTO patient_attachments (
                            patient_id, s3_key, file_name, content_type,
                            file_size, category, description
                        ) VALUES (%s, %s, %s, %s, %s, %s, %s)
                        """,
                        (patient_id, s3_key, file_name, content_type,
                         file_size, category, description),
                    )
                    tcur.execute("RELEASE SAVEPOINT sp_attach")
                    uploaded += 1
                    log.info("[%s]: %s → %s (%s, %d bytes)", slug, file_name, s3_key, category, file_size)
                except Exception as exc:
                    tcur.execute("ROLLBACK TO SAVEPOINT sp_attach")
                    reason = f"DB insert failed: {exc}"
                    log.error("[%s]: %s — %s", slug, file_name, reason)
                    failures.append((slug, file_name, reason))
                    failed += 1

                    # If S3 upload succeeded but DB failed, try to clean up the orphan
                    if not args.skip_s3:
                        try:
                            s3_client.delete_object(Bucket=bucket, Key=s3_key)
                        except Exception:
                            log.warning("[%s]: failed to clean up orphaned S3 key: %s", slug, s3_key)

    # ── Commit ─────────────────────────────────────────────────────────────────
    if not args.dry_run:
        target_conn.commit()

    staging_conn.close()
    target_conn.close()

    # ── Write failures ─────────────────────────────────────────────────────────
    if failures:
        failures_path = Path(__file__).parent / "upload_attachments_failures.txt"
        with open(failures_path, "w", encoding="utf-8") as f:
            f.write(f"# Attachment upload failures — {datetime.now().isoformat()}\n")
            f.write(f"# Total: {len(failures)}\n\n")
            for slug, fname, reason in failures:
                f.write(f"{slug}\t{fname}\t{reason}\n")
        log.info("Failures written to %s", failures_path)

    # ── Summary ────────────────────────────────────────────────────────────────
    log.info("═══════════════════════════════════════════════════════════════")
    log.info("✓ Done. Uploaded: %d, Skipped: %d, Failed: %d", uploaded, skipped, failed)
    if args.dry_run:
        log.info("  (dry run — no actual uploads or DB writes)")
    if args.skip_s3:
        log.info("  (--skip-s3 — DB records only, no S3 uploads)")


if __name__ == "__main__":
    main()
