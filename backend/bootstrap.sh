#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# Bootstrap Clinic
#
# Seeds the essential data required to start using the system:
#   1. Owner account (first login)
#   2. Treatment catalogue (procedure price list)
#
# Run ONCE after ./migrate.sh on a fresh database.
# The owner should change their password immediately after first login.
#
# Usage:
#   ./bootstrap.sh
#
# Environment variables (set in .env or shell):
#   DATABASE_URL  — app connection string
# ─────────────────────────────────────────────────────────────────────────────
set -e

cd "$(dirname "$0")"

# ── Load .env ─────────────────────────────────────────────────────────────────
if [ -f .env ]; then
    echo "📄 Loading .env"
    set -a
    source .env
    set +a
fi

: "${DATABASE_URL:?DATABASE_URL is required. Set it in .env or your shell.}"

echo ""
echo "👤 Creating bootstrap owner account..."
echo ""

# Argon2id hash for "ChangeMe123!" — OWASP recommended algorithm.
# ⚠️  Change this password immediately after first login.
HASH='$argon2id$v=19$m=4096,t=3,p=1$HD0CUKc9gD+RPgq1gm98pA$ylnMRZfOnNr2HQaS0ZSQy3dVem9559fPQ6ghTp+bffw'

psql "${DATABASE_URL}" <<SQL
INSERT INTO users (id, first_name, last_name, email, password_hash, role, must_change_password)
VALUES (
    gen_random_uuid(),
    'Clinic',
    'Owner',
    'owner@clinic.local',
    '${HASH}',
    'owner',
    TRUE
)
ON CONFLICT (email) DO NOTHING;
SQL

echo ""
echo "✅ Owner account ready."
echo "   Email:    owner@clinic.local"
echo "   Password: ChangeMe123!"
echo ""
echo "⚠️  Change this password immediately after first login."
echo ""

# ── Treatment catalogue ───────────────────────────────────────────────────────
echo "🦷 Seeding treatment catalogue..."
echo ""

psql "${DATABASE_URL}" <<SQL
INSERT INTO treatments (id, name, category, duration_minutes, base_price_cents, is_multi_session) VALUES
  -- 1. General Dentistry & Preventive Care
  (gen_random_uuid(), 'Consultation',                         'General Dentistry',  30,     60000, FALSE),
  (gen_random_uuid(), 'Oral Prophylaxis',                     'Preventive',         30,    100000, FALSE),
  (gen_random_uuid(), 'Pit and Fissure Sealant',              'Preventive',         30,    100000, FALSE),
  (gen_random_uuid(), 'Fluoride Treatment',                   'Preventive',         20,     80000, FALSE),
  (gen_random_uuid(), 'Restoration',                          'Restorative',        30,     60000, FALSE),
  (gen_random_uuid(), 'Tooth Splinting',                      'General Dentistry',  30,    200000, FALSE),
  -- 2. Restorative Dentistry (Pasta)
  (gen_random_uuid(), 'Direct Veneer',                         'Restorative',        60,    600000, FALSE),
  (gen_random_uuid(), 'Indirect Veneer',                       'Restorative',        60,   1200000, TRUE),
  (gen_random_uuid(), 'Post and Core Build-up',               'Restorative',        30,    300000, FALSE),
  (gen_random_uuid(), 'Diastema Closure',                     'Restorative',        30,    350000, FALSE),
  -- 3. Oral Surgery & Endodontics
  (gen_random_uuid(), 'Simple Extraction',                    'Oral Surgery',       30,    100000, FALSE),
  (gen_random_uuid(), 'Surgery',                              'Oral Surgery',       90,    500000, TRUE),
  (gen_random_uuid(), 'Impacted Tooth (Odontectomy)',         'Oral Surgery',       90,    700000, FALSE),
  (gen_random_uuid(), 'Root Canal (Mono-rooted)',             'Endodontics',        60,    400000, FALSE),
  (gen_random_uuid(), 'Root Canal (Multi-rooted)',            'Endodontics',        90,    500000, TRUE),
  (gen_random_uuid(), 'Pulpotomy',                            'Endodontics',        30,    200000, FALSE),
  (gen_random_uuid(), 'Pulpectomy',                           'Endodontics',        45,    250000, FALSE),
  (gen_random_uuid(), 'Biopsy',                               'Oral Surgery',       60,    550000, FALSE),
  -- 4. Periodontal
  (gen_random_uuid(), 'Scaling and Root Planing',             'Periodontal',        60,    400000, FALSE),
  (gen_random_uuid(), 'Gingivectomy',                         'Periodontal',        30,    500000, FALSE),
  -- 5. Prosthodontics & Orthodontics
  (gen_random_uuid(), 'Dental Crown',                          'Prosthodontics',     60,    800000, FALSE),
  (gen_random_uuid(), 'Denture',                              'Prosthodontics',     90,    800000, TRUE),
  (gen_random_uuid(), 'Fixed Bridge',                          'Prosthodontics',     90,   2000000, FALSE),
  (gen_random_uuid(), 'Orthodontic Treatment (Braces)',       'Orthodontics',       60,   5000000, TRUE),
  (gen_random_uuid(), 'Retainers (Per Arch)',                 'Orthodontics',       30,    600000, TRUE),
  -- 6. Diagnostics
  (gen_random_uuid(), 'Dental X-ray (Periapical)',            'Diagnostics',        15,     50000, FALSE),
  (gen_random_uuid(), 'Panoramic X-ray',                      'Diagnostics',        15,    150000, FALSE),
  -- 7. Other Specialized Services
  (gen_random_uuid(), 'Dental Implant',                       'Specialized',       120,   8000000, TRUE),
  (gen_random_uuid(), 'Bone Graft',                           'Specialized',        90,   4000000, FALSE),
  (gen_random_uuid(), 'Teeth Whitening',                      'Specialized',        60,   1400000, FALSE),
  (gen_random_uuid(), 'TMJ Splint',                           'Specialized',        60,   1000000, TRUE)
ON CONFLICT (name) DO NOTHING;
SQL

echo "✅ 31 treatments seeded."
echo ""
