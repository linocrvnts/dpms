#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# Dental Clinic Backend — Fresh Migration Script
#
# Drops and recreates the database with correct ownership and permissions,
# then runs all migrations from scratch.
#
# Usage:
#   ./migrate.sh              — run migrations
#   ./migrate.sh --truncate   — truncate all tables (preserves _sqlx_migrations)
#
# Environment variables (set in .env or shell):
#   DATABASE_URL      — app connection string  (postgres://dental_app:...@host/dental)
#   SUPERUSER_URL     — superuser connection   (postgres://postgres:...@host/postgres)
#                       Defaults to postgres://postgres@localhost/postgres if not set.
#
# Prerequisites:
#   - sqlx-cli: cargo install sqlx-cli --no-default-features --features postgres
# ─────────────────────────────────────────────────────────────────────────────
set -e

cd "$(dirname "$0")"

# ── Load .env ─────────────────────────────────────────────────────────────────
if [ -f .env ]; then
    echo "📄 Loading .env"
    set -a
    # shellcheck disable=SC1091
    source .env
    set +a
fi

: "${DATABASE_URL:?DATABASE_URL is required. Set it in .env or your shell.}"

# ── Parse names from DATABASE_URL ─────────────────────────────────────────────
# Format: postgres://user:pass@host:port/dbname
DB_NAME="${DATABASE_URL##*/}"
DB_NAME="${DB_NAME%%\?*}"   # strip query string if present

DB_USER="${DATABASE_URL#*://}"        # strip scheme
DB_USER="${DB_USER%%:*}"              # keep only user part

# Superuser URL — equivalent to `psql postgres` (current OS user, no password)
# SUPERUSER_URL="${SUPERUSER_URL:-postgres://localhost/postgres}"

# echo ""
# echo "🗄️  Fresh migration"
# echo "   Database : ${DB_NAME}"
# echo "   App user : ${DB_USER}"
# echo ""

# ── Drop ──────────────────────────────────────────────────────────────────────
# echo "🗑️  Dropping database '${DB_NAME}' (if exists)..."
# psql "${SUPERUSER_URL}" -c "DROP DATABASE IF EXISTS \"${DB_NAME}\";"

# ── Create + grant ────────────────────────────────────────────────────────────
# echo "✨ Creating database '${DB_NAME}'..."
# psql "${SUPERUSER_URL}" <<SQL
# CREATE DATABASE "${DB_NAME}";
# GRANT ALL PRIVILEGES ON DATABASE "${DB_NAME}" TO "${DB_USER}";
# SQL

echo "🔑 Granting schema privileges..."
# Connect directly to the new database as superuser to grant schema access
# SUPERUSER_DB_URL="${SUPERUSER_URL%/*}/${DB_NAME}"
# psql "${SUPERUSER_DB_URL}" -c "GRANT ALL ON SCHEMA public TO \"${DB_USER}\";"

# ── Truncate (optional) ───────────────────────────────────────────────────────
truncate_all_tables() {
  echo ""
  echo "⚠️  WARNING: This will TRUNCATE all tables in '${DB_NAME}'."
  echo "   All data will be permanently deleted."
  echo ""
  read -rp "   Type YES to confirm: " confirm
  if [[ "$confirm" != "YES" ]]; then
    echo "   Aborted."
    exit 0
  fi

  echo "🗑️  Truncating all tables..."
  psql "${DATABASE_URL}" <<SQL
DO \$\$
DECLARE
  r RECORD;
BEGIN
  FOR r IN (
    SELECT tablename FROM pg_tables
    WHERE schemaname = 'public'
      AND tablename != '_sqlx_migrations'
  ) LOOP
    EXECUTE 'TRUNCATE TABLE public.' || quote_ident(r.tablename) || ' CASCADE';
  END LOOP;
END\$\$;
SQL

  echo "✅ All tables truncated (migrations table preserved)."
  echo ""
}

reseed_required_data() {
  echo "🌱 Re-inserting required data (clinic_settings, clinic_hours, branches, petty_cash_fund, consent)..."
  psql "${DATABASE_URL}" <<'SQL'
-- clinic_settings (singleton, app panics without it)
INSERT INTO clinic_settings (id, name, audit_retention_days, appointment_interval_minutes)
VALUES (1, 'My Dental Clinic', 2190, 30);

-- clinic_hours (Mon–Fri 9am–6pm, Sat 9am–1pm, Sun closed)
INSERT INTO clinic_hours (day_of_week, is_open, open_time, close_time) VALUES
    (0, FALSE, NULL,    NULL   ),
    (1, TRUE,  '09:00', '18:00'),
    (2, TRUE,  '09:00', '18:00'),
    (3, TRUE,  '09:00', '18:00'),
    (4, TRUE,  '09:00', '18:00'),
    (5, TRUE,  '09:00', '18:00'),
    (6, TRUE,  '09:00', '13:00');

-- Main Branch (well-known UUID)
INSERT INTO branches (id, name)
VALUES ('00000000-0000-0000-0000-000000000001', 'Main Branch');

-- Petty cash fund (global, ₱500 replenishment)
INSERT INTO petty_cash_fund (branch_id, balance_cents, replenishment_amount_cents)
VALUES (NULL, 0, 50000);

-- Consent template + statements (PDA Informed Consent v1.0)
INSERT INTO consent_templates (id, branch_id, version, title, is_active)
VALUES ('10000000-0000-0000-0000-000000000001', NULL, '1.0', 'Informed Consent', TRUE);

INSERT INTO consent_statements (template_id, sort_order, title, body, requires_initials, is_closing) VALUES
  ('10000000-0000-0000-0000-000000000001', 1,
   'Treatment to be done',
   'I understand and consent to have any treatment done by the dentist after the procedure, the risks & benefits & cost have been fully explained. These treatments include, but are not limited to, x-rays, cleanings, periodontal treatments, fillings, crowns, bridges, all types of extraction, root canals, &/or dentures, local anesthetics & surgical cases.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 2,
   'Drugs & medications',
   'I understand that antibiotics, analgesics & other medications can cause allergic reactions like redness & swelling of tissues, pain, itching, vomiting, &/or anaphylactic shock.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 3,
   'Changes in treatment plan',
   'I understand that during treatment it may be necessary to change/add procedures because of conditions found while working on the teeth that was not discovered during examination. For example, root canal therapy may be needed following routine restorative procedures. I give my permission to the dentist to make any/all changes and additions as necessary with my responsibility to pay all the costs agreed.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 4,
   'Radiograph',
   'I understand that an x-ray shot or a radiograph may be necessary as part of diagnostic aid to come up with a tentative diagnosis of my dental problem and to make a good treatment plan, but this will not give me a 100% assurance for the accuracy of the treatment since all dental treatments are subject to unpredictable complications that later on may lead to sudden change of treatment plan and subject to new charges.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 5,
   'Removal of teeth',
   'I understand that alternatives to tooth removal (root canal therapy, crowns & periodontal surgery, etc.) & I completely understand these alternatives, including their risk & benefits prior to authorizing the dentist to remove teeth & any other structures necessary for reasons above. I understand that removing teeth does not always remove all the infections, if present, & it may be necessary to have further treatment. I understand the risk involved in having teeth removed, such as pain, swelling, spread of infection, dry socket, fractured jaw, loss of feeling on the teeth, lips, tongue & surrounding tissue that can last for an indefinite period of time. I understand that I may need further treatment under a specialist if complications arise during or following treatment.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 6,
   'Crowns (caps) & bridges',
   'Preparing a tooth may irritate the nerve tissue in the center of the tooth, leaving the tooth extra sensitive to heat, cold & pressure. Treating such irritation may involve using special toothpastes, mouth rinses or root canal therapy. I understand that sometimes it is not possible to match the color of natural teeth exactly with artificial teeth. I further understand that I may be wearing temporary crowns, which may come off easily & that I must be careful to ensure that they are kept on until the permanent crowns are delivered. It is my responsibility to return for permanent cementation within 20 days from tooth preparation, as excessive delay may allow for tooth movement, which may necessitate a remake of the crown, bridge/cap. I understand there will be additional charges for remakes due to my delaying of permanent cementation, & I realize that the final opportunity to make changes in my new crown, bridges or cap (including shape, fit, size, & color) will be before permanent cementation.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 7,
   'Endodontics (root canal)',
   'I understand there is no guarantee that a root canal treatment will save a tooth & that complications can occur from the treatment & that occasionally root canal filling materials may extend through the tooth which does not necessarily affect the success of the treatment. I understand that endodontic files & drills are very fine instruments & stresses vented in their manufacture & calcifications present in teeth can cause them to break during use. I understand that referral to the endodontist for additional treatments may be necessary following any root canal treatment & I agree that I am responsible for any additional cost for treatment performed by the endodontist. I understand that a tooth may require removal in spite of all efforts to save it.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 8,
   'Periodontal disease',
   'I understand that periodontal disease is a serious condition causing gum & bone inflammation &/or loss & that can lead eventually to the loss of my teeth. I understand the alternative treatment plans to correct periodontal disease, including gum surgery, tooth extractions with or without replacement. I understand that undertaking any dental procedures may have future adverse effect on my periodontal conditions.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 9,
   'Fillings',
   'I understand that care must be exercised in chewing on fillings, especially during the first 24 hours to avoid breakage. I understand that a more extensive filling or a crown may be required, as additional decay or fracture may become evident after initial excavation. I understand that significant sensitivity is a common, but usually temporary, after-effect of a newly placed filling. I further understand that filling a tooth may irritate the nerve tissue creating sensitivity & treating such sensitivity could require root canal therapy or extractions.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 10,
   'Dentures',
   'I understand that wearing of dentures can be difficult. Sore spots, altered speech & difficulty in eating are common problems. Immediate dentures (placement of denture immediately after extractions) may be painful. Immediate dentures may require considerable adjusting & several relines. I understand that it is my responsibility to return for delivery of dentures. I understand that failure to keep my delivery appointment may result in poorly fitted dentures. If a remake is required due to my delays of more than 30 days there will be additional charges. A permanent reline will be needed later, which is not included in the initial fee. I understand that all adjustment or alterations of any kind after this initial period is subject to charges.',
   TRUE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 11,
   NULL,
   'I understand that dentistry is not an exact science and that no dentist can properly guarantee accurate results all the time.',
   FALSE, FALSE),
  ('10000000-0000-0000-0000-000000000001', 12,
   NULL,
   'I hereby authorize any of the doctors/dental auxiliaries to proceed with & perform the dental restorations & treatments as explained to me. I understand that these are subject to modification depending on undiagnosable circumstances that may arise during the course of treatment. I understand that regardless of any dental insurance coverage I may have, I am responsible for payment of dental fees. I agree to pay any attorney''s fees, collection fee, or court costs that may be incurred to satisfy any obligation to this office. All treatment were properly explained to me & any untoward circumstances that may arise during the procedure, the attending dentist will not be held liable since it is my free will, with full trust & confidence in him/her, to undergo dental treatment under his/her care.',
   FALSE, TRUE);
SQL

  echo "✅ Required data re-inserted."
}

if [[ "${1:-}" == "--truncate" ]]; then
  truncate_all_tables
  reseed_required_data
  exit 0
fi

# ── Migrate ───────────────────────────────────────────────────────────────────
echo "🚀 Running migrations..."
sqlx migrate run

echo ""
echo "✅ Done. '${DB_NAME}' is ready."
echo ""
