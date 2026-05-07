"""
ingest_medical_history.py — Migrate medical history from medical_history.csv into GC Dental System.

Reads medical_history.csv, resolves slugs to patient UUIDs via slug_map.json,
maps columns to the upsertMedicalHistory GraphQL mutation, and ingests each row
via the API.

Usage:
    python3 ingest_medical_history.py \
        --csv medical_history.csv \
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
log = logging.getLogger("ingest_medical_history")

# ── Placeholder signature ──────────────────────────────────────────────────────
# Pre-rendered 1200×480 PNG (3× retina) with "FOR RE-SIGN" in Tabler ghost color.
RESIGN_SIGNATURE = (
    "data:image/png;base64,"
    "iVBORw0KGgoAAAANSUhEUgAABLAAAAHgCAYAAAC1l5SfAAAlT0lEQVR4nO3d6ZYcxbku4JAE"
    "AsQsQICZRw9g4+nPvp78lzeQ15A3kP/yavbZZ3vb2AYMBgxmFCAxgyRACKnPCk70OY1sKrO7"
    "qyq/rHqetXJpYZXcqehSVMebX3xxZGdnJwEAAABAVEenvgEAAAAAWESABQAAAEBoAiwAAAAA"
    "QhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgC"
    "LAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUA"
    "AABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAA"
    "CE2ABQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJ"
    "sAAAAAAITYAFAAAAQGgCLAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYA"
    "AAAAoQmwAAAAAAhNgAUAAABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAA"
    "IDQBFgAAAAChCbAAAAAACE2ABQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAISG"
    "AAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgCLAAAAABCE2AB"
    "AAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIsAAAA"
    "AEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAACE2ABQAAAEBI"
    "AiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAF"
    "AAAAQGgCLAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAA"
    "AAhNgAUAAABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAACh"
    "CbAAAAAACE2ABQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEW"
    "AAAAAKEJsAAAAAAITYAFAAAAQGgCLAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAA"
    "ACA0ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACE"
    "JsACAAAAIDQBFgAAAAChCbAAAAAACE2ABQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARY"
    "AAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgCLAAAAABCE2ABAAAAEJoACwAA"
    "AIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIsAAAAAEITYAEAAAAQ"
    "mgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAACE2ABQAAAEBoAiwAAAAAQhNg"
    "AQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgCLAAA"
    "AABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUAAABA"
    "aAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAACE2A"
    "BQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAA"
    "AAAITYA1AAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgCLAAAAABCE2ABAAAA"
    "EJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIsAAAAAEIT"
    "YAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAACE2ABQAAAEBoAiwA"
    "AAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAA"
    "QGgCLAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhN"
    "gAUAAABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAA"
    "AAAACE2ABQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAA"
    "AKEJsAAAAAAITYAFAAAAQGgCLAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0"
    "ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsAC"
    "AAAAIDQBFgAAAAChCbAAAAAACE2ABQAAAEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAA"
    "AIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgCLAAAAABCE2ABAAAAEJoACwAAAIDQ"
    "BFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIsAAAAAEITYAEAAAAQmgAL"
    "AAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAACE2ABQAAAEBoAiwAAAAAQhNgAQAA"
    "ABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAITYAFAAAAQGgCLAAAAABC"
    "E2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmwAAAAAAhNgAUAAABAaAIs"
    "AAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAAAAChCbAAAAAACE2ABQAA"
    "AEBoAiwAAAAAQhNgAQAAABCaAAsAAACA0ARYAAAAAIQmwAIAAAAgNAEWAAAAAKEJsAAAAAAI"
    "TYAFAAAAQGgCLAAAAABCE2ABAAAAEJoACwAAAIDQBFgAAAAAhCbAAgAAACA0ARYAAAAAoQmw"
    "AAAAAAhNgAUAAABAaAIsAAAAAEITYAEAAAAQmgALAAAAgNAEWAAAAACEJsACAAAAIDQBFgAA"
    "AACh/R8AAP//Q79DhEmvzAQAAAAASUVORK5CYII="
)

# ── GraphQL helpers ────────────────────────────────────────────────────────────

LOGIN_MUTATION = """
mutation Login($input: LoginInput!) {
    login(input: $input) {
        token
    }
}
"""

UPSERT_MEDICAL_HISTORY_MUTATION = """
mutation UpsertMedicalHistory($patientId: UUID!, $input: UpsertMedicalHistoryInput!) {
    upsertMedicalHistory(patientId: $patientId, input: $input) {
        patientId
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


def yes_no_to_bool(value):
    # type: (Optional[str]) -> Optional[bool]
    """Convert 'Yes'/'No' strings to bool. Returns None for blank/unknown."""
    val = blank_to_none(value)
    if val is None:
        return None
    lower = val.lower()
    if lower == "yes":
        return True
    if lower == "no":
        return False
    log.warning("Unexpected yes/no value: %s — treating as None", val)
    return None


# ── Allergy mapping ───────────────────────────────────────────────────────────
# CSV allergies[] column contains comma-separated display labels.
# Map each label to the corresponding boolean field in the mutation input.

ALLERGY_FIELD_MAP = {
    "local anesthetic (ex.lidocaine)": "allergicLocalAnesthetic",
    "penicillin antibiotics":          "allergicPenicillin",
    "antibiotics":                     "allergicAntibiotics",
    "sulfa drugs":                     "allergicSulfaDrugs",
    "aspirin":                         "allergicAspirin",
    "latex":                           "allergicLatex",
}


def parse_allergies(raw):
    # type: (Optional[str]) -> dict
    """Parse the allergies[] CSV column into individual boolean fields."""
    result = {field: False for field in ALLERGY_FIELD_MAP.values()}
    val = blank_to_none(raw)
    if val is None:
        return result

    for label in val.split(","):
        label_lower = label.strip().lower()
        field = ALLERGY_FIELD_MAP.get(label_lower)
        if field:
            result[field] = True
        else:
            log.warning("Unknown allergy label: %s", label.strip())

    return result


# ── Condition (disease) mapping ───────────────────────────────────────────────
# CSV diseases[] column contains comma-separated display labels.
# Map each to the snake_case condition key used in the JSONB array.

CONDITION_KEY_MAP = {
    "high blood pressure":            "high_blood_pressure",
    "low blood pressure":             "low_blood_pressure",
    "epilepsy or convulsions":        "epilepsy_convulsions",
    "aids or hiv":                    "aids_hiv",
    "sexually transmitted disease":   "sexually_transmitted_disease",
    "stomach troubles or ulcers":     "stomach_troubles_ulcers",
    "fainting seizure":               "fainting_seizure",
    "rapid weight loss":              "rapid_weight_loss",
    "radiation therapy":              "radiation_therapy",
    "joint replacement or implant":   "joint_replacement_implant",
    "heart surgery":                  "heart_surgery",
    "heart attack":                   "heart_attack",
    "thyroid problem":                "thyroid_problem",
    "heart disease":                  "heart_disease",
    "heart murmur":                   "heart_murmur",
    "hepatitis or liver disease":     "hepatitis_liver_disease",
    "rheumatic fever":                "rheumatic_fever",
    "hay fever or allergies":         "hay_fever_allergies",
    "respiratory problems":           "respiratory_problems",
    "hepatitis or jaundice":          "hepatitis_jaundice",
    "tuberculosis":                   "tuberculosis",
    "swollen ankles":                 "swollen_ankles",
    "kidney disease":                 "kidney_disease",
    "diabetes":                       "diabetes",
    "chest pain":                     "chest_pain",
    "stroke":                         "stroke",
    "cancer or tumors":               "cancer_tumors",
    "anemia":                         "anemia",
    "angina":                         "angina",
    "asthma":                         "asthma",
    "emphysema":                      "emphysema",
    "emphysemia":                     "emphysema",
    "bleeding problems":              "bleeding_problems",
    "head injuries":                  "head_injuries",
    "arthritis or rheumatism":        "arthritis_rheumatism",
}


def parse_conditions(raw):
    # type: (Optional[str]) -> list
    """Parse the diseases[] CSV column into a list of condition keys."""
    val = blank_to_none(raw)
    if val is None:
        return []

    conditions = []
    for label in val.split(","):
        label_lower = label.strip().lower()
        key = CONDITION_KEY_MAP.get(label_lower)
        if key:
            conditions.append(key)
        else:
            log.warning("Unknown condition label: %s", label.strip())

    return conditions


# ── Row → mutation input ───────────────────────────────────────────────────────

def row_to_input(row: dict) -> dict:
    """
    Map a CSV row to an UpsertMedicalHistoryInput dict.

    CSV columns → system fields:
        physician                   → physicianName
        specialty                   → physicianSpecialty
        office_address              → physicianAddress
        office_number               → physicianContact
        good_health                 → inGoodHealth
        medical_treatment           → underMedicalTreatment
        medical_treatment_details   → treatmentCondition
        illness_operation           → hasSeriousIllness
        illness_operation_details   → illnessDetails
        hospitalized                → hasBeenHospitalized
        hospitalized_details        → hospitalizationDetails
        medication                  → takingMedications
        medication_details          → medicationsList
        tobacco                     → usesTobacco
        drugs                       → usesDrugsAlcohol
        allergies[]                 → allergicLocalAnesthetic, allergicPenicillin, etc.
        allergies_details           → allergiesOther
        bleeding_time               → bleedingTime
        pregnant                    → isPregnant
        nursing                     → isNursing
        pills                       → onBirthControl
        blood_type                  → bloodType
        blood_pressure              → bloodPressure
        diseases[]                  → conditions (JSONB array)
        diseases_details            → conditionsOther
    """
    allergy_fields = parse_allergies(row.get("allergies[]"))
    conditions = parse_conditions(row.get("diseases[]"))

    inp = {
        # Physician
        "physicianName":            blank_to_none(row.get("physician")),
        "physicianSpecialty":        blank_to_none(row.get("specialty")),
        "physicianAddress":         blank_to_none(row.get("office_address")),
        "physicianContact":         blank_to_none(row.get("office_number")),

        # General health
        "inGoodHealth":             yes_no_to_bool(row.get("good_health")),
        "underMedicalTreatment":    yes_no_to_bool(row.get("medical_treatment")),
        "treatmentCondition":       blank_to_none(row.get("medical_treatment_details")),
        "hasSeriousIllness":        yes_no_to_bool(row.get("illness_operation")),
        "illnessDetails":           blank_to_none(row.get("illness_operation_details")),
        "hasBeenHospitalized":      yes_no_to_bool(row.get("hospitalized")),
        "hospitalizationDetails":   blank_to_none(row.get("hospitalized_details")),
        "takingMedications":        yes_no_to_bool(row.get("medication")),
        "medicationsList":          blank_to_none(row.get("medication_details")),

        # Lifestyle
        "usesTobacco":              yes_no_to_bool(row.get("tobacco")),
        "usesDrugsAlcohol":         yes_no_to_bool(row.get("drugs")),

        # Allergies
        **allergy_fields,
        "allergiesOther":           blank_to_none(row.get("allergies_details")),

        # Vitals
        "bleedingTime":             blank_to_none(row.get("bleeding_time")),
        "bloodType":                blank_to_none(row.get("blood_type")),
        "bloodPressure":            blank_to_none(row.get("blood_pressure")),

        # Women only
        "isPregnant":               yes_no_to_bool(row.get("pregnant")),
        "isNursing":                yes_no_to_bool(row.get("nursing")),
        "onBirthControl":           yes_no_to_bool(row.get("pills")),

        # Conditions
        "conditions":               conditions,
        "conditionsOther":          blank_to_none(row.get("diseases_details")),

        # Signature — placeholder image reading "FOR RE-SIGN"
        "signatureData":            RESIGN_SIGNATURE,
    }

    return inp


def is_empty_row(row: dict) -> bool:
    """Check if a medical history row has no meaningful data (all fields blank)."""
    skip_keys = {"slug"}
    return all(
        blank_to_none(v) is None
        for k, v in row.items()
        if k not in skip_keys
    )


# ── Main ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(description="Ingest medical_history.csv into GC Dental System")
    parser.add_argument("--csv", default="medical_history.csv", help="Path to medical_history.csv")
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

    # ── Validate rows ─────────────────────────────────────────────────────────
    valid_rows = []
    for i, row in enumerate(rows, start=1):
        slug = blank_to_none(row.get("slug"))

        if not slug:
            log.debug("Row %d: no slug — skipped", i)
            continue

        if slug not in slug_map:
            log.warning("Row %d [%s]: slug not in slug_map — skipped", i, slug)
            continue

        if is_empty_row(row):
            log.debug("Row %d [%s]: all fields blank — skipped", i, slug)
            continue

        valid_rows.append((i, row))

    log.info("Valid rows: %d / %d (skipped %d)", len(valid_rows), len(rows), len(rows) - len(valid_rows))

    if args.dry_run:
        log.info("Dry run — skipping API calls.")
        for i, row in valid_rows:
            slug = row["slug"].strip()
            inp = row_to_input(row)
            log.info("Row %d [%s] → %s", i, slug, slug_map[slug])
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
    upserted = 0
    skipped = 0
    error_summary = {}  # message → list of (row, slug)

    for i, row in valid_rows:
        slug = row["slug"].strip()
        patient_id = slug_map[slug]
        inp = row_to_input(row)

        try:
            gql(args.api_url, UPSERT_MEDICAL_HISTORY_MUTATION, {
                "patientId": patient_id,
                "input": inp,
            }, token=token, session=session)
            upserted += 1
            log.info("Row %d  ✓  [%s] → %s", i, slug, patient_id)
        except RuntimeError as exc:
            msg = str(exc)
            log.error("Row %d  ✗  [%s] %s", i, slug, msg)
            skipped += 1
            error_summary.setdefault(msg, []).append((i, slug))

    log.info("Done. Upserted: %d, Skipped: %d", upserted, skipped)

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
