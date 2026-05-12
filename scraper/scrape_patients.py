"""
Scrape patient personal information and upsert into staging_patients.

Delta: only scrapes slugs that exist in staging_slugs but not yet in staging_patients.
Use --slug to force re-scrape a specific patient.

Usage:
    python scrape_patients.py --url https://example.com/login --username myuser --password mypass
    python scrape_patients.py --url ... --username ... --password ... --slug SomeSlug
"""

import argparse
import re
import time
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from common import get_db_connection, login


def scrape_patient(session, base_url, slug):
    """Scrape personal info for a single patient. Returns dict of field values or None."""
    url = urljoin(base_url, f"/patient/personal/{slug}")
    response = session.get(url)
    response.raise_for_status()

    soup = BeautifulSoup(response.text, "html.parser")
    form = soup.find(
        "form",
        class_="form-horizontal",
        action=re.compile(r"/patient/personal/save$"),
    )

    if not form:
        return None

    data = {}
    form_groups = form.find_all("div", class_="form-group")
    for group in form_groups:
        field = group.find(["input", "select", "textarea"], class_="form-control")
        if not field:
            continue
        name = field.get("name", "")
        if not name:
            continue

        if name == "date_of_birth":
            # Parse date from initializeDatepicker script call
            scripts = soup.find_all("script")
            value = field.get("value", "")
            for script in scripts:
                script_text = script.string or ""
                match = re.search(
                    r'initializeDatepicker\(\s*"date_of_birth"\s*,\s*"([^"]+)"\s*\)',
                    script_text,
                )
                if match:
                    value = match.group(1)
                    break
        elif field.name == "select":
            selected = field.find("option", selected=True)
            value = selected.get_text(strip=True) if selected else ""
        elif field.name == "textarea":
            value = field.get_text(strip=True)
        else:
            value = field.get("value", "")

        data[name] = value

    return data


def upsert_patient(cur, slug, data):
    """Upsert a patient row into staging_patients."""
    cur.execute(
        """
        INSERT INTO staging_patients (
            slug, first_name, middle_name, last_name, nickname,
            date_of_birth, gender, civil_status, religion, nationality,
            home_address, home_number, mobile_number, email_address,
            fax_number, fb_url, company, occupation, office_number,
            school, school_year, referred_by, referred_by_contact_number,
            emergency_contact_name, emergency_contact_relationship,
            emergency_contact_phone
        ) VALUES (
            %(slug)s, %(first_name)s, %(middle_name)s, %(last_name)s, %(nickname)s,
            %(date_of_birth)s, %(gender)s, %(civil_status)s, %(religion)s, %(nationality)s,
            %(home_address)s, %(home_number)s, %(mobile_number)s, %(email_address)s,
            %(fax_number)s, %(fb_url)s, %(company)s, %(occupation)s, %(office_number)s,
            %(school)s, %(school_year)s, %(referred_by)s, %(referred_by_contact_number)s,
            %(name)s, %(relationship)s, %(contact_number)s
        )
        ON CONFLICT (slug) DO UPDATE SET
            first_name = EXCLUDED.first_name,
            middle_name = EXCLUDED.middle_name,
            last_name = EXCLUDED.last_name,
            nickname = EXCLUDED.nickname,
            date_of_birth = EXCLUDED.date_of_birth,
            gender = EXCLUDED.gender,
            civil_status = EXCLUDED.civil_status,
            religion = EXCLUDED.religion,
            nationality = EXCLUDED.nationality,
            home_address = EXCLUDED.home_address,
            home_number = EXCLUDED.home_number,
            mobile_number = EXCLUDED.mobile_number,
            email_address = EXCLUDED.email_address,
            fax_number = EXCLUDED.fax_number,
            fb_url = EXCLUDED.fb_url,
            company = EXCLUDED.company,
            occupation = EXCLUDED.occupation,
            office_number = EXCLUDED.office_number,
            school = EXCLUDED.school,
            school_year = EXCLUDED.school_year,
            referred_by = EXCLUDED.referred_by,
            referred_by_contact_number = EXCLUDED.referred_by_contact_number,
            emergency_contact_name = EXCLUDED.emergency_contact_name,
            emergency_contact_relationship = EXCLUDED.emergency_contact_relationship,
            emergency_contact_phone = EXCLUDED.emergency_contact_phone,
            seeded_at = NOW()
        """,
        {
            "slug": slug,
            "first_name": data.get("first_name") or None,
            "middle_name": data.get("middle_name") or None,
            "last_name": data.get("last_name") or None,
            "nickname": data.get("nickname") or None,
            "date_of_birth": data.get("date_of_birth") or None,
            "gender": data.get("gender") or None,
            "civil_status": data.get("civil_status") or None,
            "religion": data.get("religion") or None,
            "nationality": data.get("nationality") or None,
            "home_address": data.get("home_address") or None,
            "home_number": data.get("home_number") or None,
            "mobile_number": data.get("mobile_number") or None,
            "email_address": data.get("email_address") or None,
            "fax_number": data.get("fax_number") or None,
            "fb_url": data.get("fb_url") or None,
            "company": data.get("company") or None,
            "occupation": data.get("occupation") or None,
            "office_number": data.get("office_number") or None,
            "school": data.get("school") or None,
            "school_year": data.get("school_year") or None,
            "referred_by": data.get("referred_by") or None,
            "referred_by_contact_number": data.get("referred_by_contact_number") or None,
            "name": data.get("name") or None,
            "relationship": data.get("relationship") or None,
            "contact_number": data.get("contact_number") or None,
        },
    )


def main():
    parser = argparse.ArgumentParser(description="Scrape patient data into staging_patients.")
    parser.add_argument("--url", required=True, help="Login page URL")
    parser.add_argument("--username", required=True, help="Username")
    parser.add_argument("--password", required=True, help="Password")
    parser.add_argument("--slug", default=None, help="Force re-scrape a specific slug")
    args = parser.parse_args()

    conn = get_db_connection()

    # Determine which slugs to scrape
    if args.slug:
        slugs_to_scrape = [args.slug]
    else:
        # Delta: slugs in staging_slugs but not in staging_patients
        with conn.cursor() as cur:
            cur.execute("""
                SELECT s.slug FROM staging_slugs s
                LEFT JOIN staging_patients p ON p.slug = s.slug
                WHERE p.slug IS NULL
                ORDER BY s.slug
            """)
            slugs_to_scrape = [row[0] for row in cur.fetchall()]

    if not slugs_to_scrape:
        print("All slugs already scraped. Nothing to do.")
        conn.close()
        return

    print(f"Slugs to scrape: {len(slugs_to_scrape)}")

    session = login(args.url, args.username, args.password)

    scraped = 0
    skipped = 0

    try:
        with conn.cursor() as cur:
            for slug in slugs_to_scrape:
                data = scrape_patient(session, args.url, slug)
                if data is None:
                    print(f"  {slug}: no form found — skipped")
                    skipped += 1
                    continue

                upsert_patient(cur, slug, data)
                scraped += 1
                print(f"  {slug}: scraped")
                time.sleep(1)

            conn.commit()
    finally:
        conn.close()

    print(f"✓ Done. Scraped: {scraped}, Skipped: {skipped}.")


if __name__ == "__main__":
    main()
