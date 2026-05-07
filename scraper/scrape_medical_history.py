"""
Scrape patient medical history and upsert into staging_medical_history.

Delta: only scrapes slugs that exist in staging_slugs but not yet in staging_medical_history.
Use --slug to force re-scrape a specific patient.

Usage:
    python scrape_medical_history.py --url https://example.com/login --username myuser --password mypass
    python scrape_medical_history.py --url ... --username ... --password ... --slug SomeSlug
"""

import argparse
import re
import time
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from common import get_db_connection, login


def scrape_medical_history(session, base_url, slug):
    """Scrape medical history for a single patient. Returns dict of field values or None."""
    url = urljoin(base_url, f"/patient/medical/history/{slug}")
    response = session.get(url)
    response.raise_for_status()

    soup = BeautifulSoup(response.text, "html.parser")
    form = soup.find(
        "form",
        class_="form-horizontal",
        action=re.compile(r"/patient/medical/history/save$"),
    )

    if not form:
        return None

    data = {}
    form_groups = form.find_all("div", class_="form-group")
    for group in form_groups:
        # Check for form-control fields (text, select, textarea)
        field = group.find(["input", "select", "textarea"], class_="form-control")
        if field:
            name = field.get("name", "")
            if not name:
                continue
            if field.name == "select":
                selected = field.find("option", selected=True)
                value = selected.get_text(strip=True) if selected else ""
            elif field.name == "textarea":
                value = field.get_text(strip=True)
            else:
                value = field.get("value", "")
            data[name] = value
            continue

        # Check for radio buttons — capture the checked value
        radios = group.find_all("input", attrs={"type": "radio"})
        if radios:
            name = radios[0].get("name", "")
            value = ""
            for radio in radios:
                if radio.has_attr("checked"):
                    value = radio.get("value", "")
                    break
            if name:
                data[name] = value
            continue

        # Check for checkboxes — capture comma-separated checked values
        checkboxes = group.find_all("input", attrs={"type": "checkbox"})
        if checkboxes:
            name = checkboxes[0].get("name", "")
            checked_values = [
                cb.get("value", "checked")
                for cb in checkboxes
                if cb.has_attr("checked")
            ]
            value = ",".join(checked_values) if checked_values else ""
            if name:
                data[name] = value

    return data


def upsert_medical_history(cur, slug, data):
    """Upsert a medical history row into staging_medical_history."""
    cur.execute(
        """
        INSERT INTO staging_medical_history (
            slug, physician, specialty, office_address, office_number,
            good_health, medical_treatment, medical_treatment_details,
            illness_operation, illness_operation_details,
            hospitalized, hospitalized_details,
            medication, medication_details,
            tobacco, drugs,
            allergies, allergies_details,
            bleeding_time, pregnant, nursing, pills,
            blood_type, blood_pressure,
            diseases, diseases_details
        ) VALUES (
            %(slug)s, %(physician)s, %(specialty)s, %(office_address)s, %(office_number)s,
            %(good_health)s, %(medical_treatment)s, %(medical_treatment_details)s,
            %(illness_operation)s, %(illness_operation_details)s,
            %(hospitalized)s, %(hospitalized_details)s,
            %(medication)s, %(medication_details)s,
            %(tobacco)s, %(drugs)s,
            %(allergies)s, %(allergies_details)s,
            %(bleeding_time)s, %(pregnant)s, %(nursing)s, %(pills)s,
            %(blood_type)s, %(blood_pressure)s,
            %(diseases)s, %(diseases_details)s
        )
        ON CONFLICT (slug) DO UPDATE SET
            physician = EXCLUDED.physician,
            specialty = EXCLUDED.specialty,
            office_address = EXCLUDED.office_address,
            office_number = EXCLUDED.office_number,
            good_health = EXCLUDED.good_health,
            medical_treatment = EXCLUDED.medical_treatment,
            medical_treatment_details = EXCLUDED.medical_treatment_details,
            illness_operation = EXCLUDED.illness_operation,
            illness_operation_details = EXCLUDED.illness_operation_details,
            hospitalized = EXCLUDED.hospitalized,
            hospitalized_details = EXCLUDED.hospitalized_details,
            medication = EXCLUDED.medication,
            medication_details = EXCLUDED.medication_details,
            tobacco = EXCLUDED.tobacco,
            drugs = EXCLUDED.drugs,
            allergies = EXCLUDED.allergies,
            allergies_details = EXCLUDED.allergies_details,
            bleeding_time = EXCLUDED.bleeding_time,
            pregnant = EXCLUDED.pregnant,
            nursing = EXCLUDED.nursing,
            pills = EXCLUDED.pills,
            blood_type = EXCLUDED.blood_type,
            blood_pressure = EXCLUDED.blood_pressure,
            diseases = EXCLUDED.diseases,
            diseases_details = EXCLUDED.diseases_details,
            seeded_at = NOW()
        """,
        {
            "slug": slug,
            "physician": data.get("physician") or None,
            "specialty": data.get("specialty") or None,
            "office_address": data.get("office_address") or None,
            "office_number": data.get("office_number") or None,
            "good_health": data.get("good_health") or None,
            "medical_treatment": data.get("medical_treatment") or None,
            "medical_treatment_details": data.get("medical_treatment_details") or None,
            "illness_operation": data.get("illness_operation") or None,
            "illness_operation_details": data.get("illness_operation_details") or None,
            "hospitalized": data.get("hospitalized") or None,
            "hospitalized_details": data.get("hospitalized_details") or None,
            "medication": data.get("medication") or None,
            "medication_details": data.get("medication_details") or None,
            "tobacco": data.get("tobacco") or None,
            "drugs": data.get("drugs") or None,
            "allergies": data.get("allergies[]") or None,
            "allergies_details": data.get("allergies_details") or None,
            "bleeding_time": data.get("bleeding_time") or None,
            "pregnant": data.get("pregnant") or None,
            "nursing": data.get("nursing") or None,
            "pills": data.get("pills") or None,
            "blood_type": data.get("blood_type") or None,
            "blood_pressure": data.get("blood_pressure") or None,
            "diseases": data.get("diseases[]") or None,
            "diseases_details": data.get("diseases_details") or None,
        },
    )


def main():
    parser = argparse.ArgumentParser(description="Scrape medical history into staging_medical_history.")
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
        # Delta: slugs in staging_slugs but not in staging_medical_history
        with conn.cursor() as cur:
            cur.execute("""
                SELECT s.slug FROM staging_slugs s
                LEFT JOIN staging_medical_history m ON m.slug = s.slug
                WHERE m.slug IS NULL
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
                data = scrape_medical_history(session, args.url, slug)
                if data is None:
                    print(f"  {slug}: no form found — skipped")
                    skipped += 1
                    continue

                upsert_medical_history(cur, slug, data)
                scraped += 1
                print(f"  {slug}: scraped")
                time.sleep(1)

            conn.commit()
    finally:
        conn.close()

    print(f"✓ Done. Scraped: {scraped}, Skipped: {skipped}.")


if __name__ == "__main__":
    main()
