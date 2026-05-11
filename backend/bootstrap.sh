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
  -- ═══════════════════════════════════════════════════════════════════════════
  -- 1. General Dentistry & Preventive Care
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Consultation',                         'General Dentistry',  30,     60000, FALSE),
  (gen_random_uuid(), 'Dental Certificate',                   'General Dentistry',  15,     30000, FALSE),
  (gen_random_uuid(), 'Oral Prophylaxis',                     'Preventive',         30,    100000, FALSE),
  (gen_random_uuid(), 'Pit and Fissure Sealant',              'Preventive',         30,    100000, FALSE),
  (gen_random_uuid(), 'Fluoride Treatment',                   'Preventive',         20,     80000, FALSE),
  (gen_random_uuid(), 'Tooth Splinting',                      'General Dentistry',  30,    200000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 2. Restorative Dentistry
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Restoration — Posterior',              'Restorative',        30,     80000, FALSE),
  (gen_random_uuid(), 'Restoration — Anterior',              'Restorative',        30,    100000, FALSE),
  (gen_random_uuid(), 'Onlay',                                'Restorative',        60,    500000, FALSE),
  (gen_random_uuid(), 'Inlay',                                'Restorative',        60,    500000, FALSE),
  (gen_random_uuid(), 'Direct Veneer',                        'Restorative',        60,    600000, FALSE),
  (gen_random_uuid(), 'Indirect Veneer',                      'Restorative',        60,   1200000, TRUE),
  (gen_random_uuid(), 'Post and Core Build-up',               'Restorative',        30,    300000, FALSE),
  (gen_random_uuid(), 'Diastema Closure',                     'Restorative',        30,    350000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 3. Oral Surgery
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Simple Extraction',                    'Oral Surgery',       30,    100000, FALSE),
  (gen_random_uuid(), 'Surgery',                              'Oral Surgery',       90,    500000, TRUE),
  (gen_random_uuid(), 'Impacted Tooth (Odontectomy)',         'Oral Surgery',       90,    700000, FALSE),
  (gen_random_uuid(), 'Frenectomy',                           'Oral Surgery',       45,    300000, FALSE),
  (gen_random_uuid(), 'Lip Reposition',                       'Oral Surgery',       60,    500000, FALSE),
  (gen_random_uuid(), 'Biopsy',                               'Oral Surgery',       60,    550000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 4. Endodontics
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Root Canal (Mono-rooted)',             'Endodontics',        60,    400000, FALSE),
  (gen_random_uuid(), 'Root Canal (Multi-rooted)',            'Endodontics',        90,    500000, TRUE),
  (gen_random_uuid(), 'Pulpotomy',                            'Endodontics',        30,    200000, FALSE),
  (gen_random_uuid(), 'Pulpectomy',                           'Endodontics',        45,    250000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 5. Periodontal
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Scaling and Root Planing',             'Periodontal',        60,    400000, FALSE),
  (gen_random_uuid(), 'Gingivectomy',                         'Periodontal',        30,    500000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 6. Prosthodontics — Crowns
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'PFM Crown',                            'Prosthodontics',     60,    800000, FALSE),
  (gen_random_uuid(), 'Ceramage Crown',                       'Prosthodontics',     60,    900000, FALSE),
  (gen_random_uuid(), 'Ti-Lite Crown',                        'Prosthodontics',     60,    900000, FALSE),
  (gen_random_uuid(), 'E-max Crown',                          'Prosthodontics',     60,   1200000, FALSE),
  (gen_random_uuid(), 'Zirconia Crown',                       'Prosthodontics',     60,   1500000, FALSE),
  (gen_random_uuid(), 'Fixed Bridge',                         'Prosthodontics',     90,   2000000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 7. Prosthodontics — Dentures
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Denture — Complete',                   'Prosthodontics',     90,    800000, TRUE),
  (gen_random_uuid(), 'Denture — Partial',                    'Prosthodontics',     90,    600000, TRUE),
  (gen_random_uuid(), 'Denture — Flexible',                   'Prosthodontics',     90,   1000000, TRUE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 8. Orthodontics — Metal Braces
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Metal Braces — Package 1 Installation',   'Orthodontics',   90,   2500000, TRUE),
  (gen_random_uuid(), 'Metal Braces — Package 2 Installation',   'Orthodontics',   90,   3500000, TRUE),
  (gen_random_uuid(), 'Metal Braces — Package 3 Installation',   'Orthodontics',   90,   5000000, TRUE),
  (gen_random_uuid(), 'Metal Braces — Adjustment',               'Orthodontics',   30,    150000, FALSE),
  (gen_random_uuid(), 'Metal Braces — Upper Only',               'Orthodontics',   60,   1500000, TRUE),
  (gen_random_uuid(), 'Metal Braces — Lower Only',               'Orthodontics',   60,   1500000, TRUE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 9. Orthodontics — Ceramic Braces
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Ceramic Braces — Installation',           'Orthodontics',   90,   4000000, TRUE),
  (gen_random_uuid(), 'Ceramic Braces — Adjustment',             'Orthodontics',   30,    200000, FALSE),
  (gen_random_uuid(), 'Ceramic Braces — Upper Only',             'Orthodontics',   60,   2500000, TRUE),
  (gen_random_uuid(), 'Ceramic Braces — Lower Only',             'Orthodontics',   60,   2500000, TRUE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 10. Orthodontics — Sapphire Braces
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Sapphire Braces — Installation',          'Orthodontics',   90,   5000000, TRUE),
  (gen_random_uuid(), 'Sapphire Braces — Adjustment',            'Orthodontics',   30,    250000, FALSE),
  (gen_random_uuid(), 'Sapphire Braces — Upper Only',            'Orthodontics',   60,   3000000, TRUE),
  (gen_random_uuid(), 'Sapphire Braces — Lower Only',            'Orthodontics',   60,   3000000, TRUE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 11. Orthodontics — Self-Ligating
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Self-Ligating Braces — Installation',     'Orthodontics',   90,   4500000, TRUE),
  (gen_random_uuid(), 'Self-Ligating Braces — Adjustment',       'Orthodontics',   30,    200000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 12. Orthodontics — Damon Self-Ligating
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Damon Self-Ligating — Installation',      'Orthodontics',   90,   6000000, TRUE),
  (gen_random_uuid(), 'Damon Self-Ligating — Adjustment',        'Orthodontics',   30,    300000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 13. Orthodontics — Other
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Rebracket',                               'Orthodontics',   30,    100000, FALSE),
  (gen_random_uuid(), 'Orthodontic Removal',                     'Orthodontics',   30,    300000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 14. Retainers & Appliances
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Hawley Retainer',                         'Orthodontics',   30,    400000, FALSE),
  (gen_random_uuid(), 'Invisible Retainer',                      'Orthodontics',   30,    500000, FALSE),
  (gen_random_uuid(), 'Lingual Retainer',                        'Orthodontics',   30,    600000, FALSE),
  (gen_random_uuid(), 'TMJ Splint',                              'Specialized',    60,   1000000, TRUE),
  (gen_random_uuid(), 'TMJ Adjustment',                          'Specialized',    30,    300000, FALSE),
  (gen_random_uuid(), 'Other Appliance',                         'Orthodontics',   30,    300000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 15. Diagnostics
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Dental X-ray (Periapical)',               'Diagnostics',    15,     50000, FALSE),
  (gen_random_uuid(), 'Panoramic X-ray',                         'Diagnostics',    15,    150000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 16. Specialized Services
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'Dental Implant',                          'Specialized',   120,   8000000, TRUE),
  (gen_random_uuid(), 'Bone Graft',                              'Specialized',    90,   4000000, FALSE),
  (gen_random_uuid(), 'Teeth Whitening',                         'Specialized',    60,   1400000, FALSE),

  -- ═══════════════════════════════════════════════════════════════════════════
  -- 17. Referrals
  -- ═══════════════════════════════════════════════════════════════════════════
  (gen_random_uuid(), 'TMJ Referral',                            'Referrals',      15,         0, FALSE),
  (gen_random_uuid(), 'Implant Referral',                        'Referrals',      15,         0, FALSE)
ON CONFLICT (name) DO NOTHING;
SQL

echo "✅ Treatment catalogue seeded."
echo ""

echo "─────────────────────────────────────────────────────────────────────────────"
echo "✅ Product bootstrap complete."
echo ""
echo "Next: run ./bootstrap-internal.sh to seed clinic-specific commission rules."
echo ""
