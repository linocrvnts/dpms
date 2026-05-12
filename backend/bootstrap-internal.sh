#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# Bootstrap Internal — Clinic-Specific Data
#
# Seeds operational data specific to our clinic (not part of the SaaS product).
# This includes commission rules and their linkage to the treatment catalogue.
#
# Run ONCE after ./bootstrap.sh on a fresh database.
# Idempotent — safe to re-run (clears and re-inserts commission rules).
#
# Usage:
#   ./bootstrap-internal.sh
#
# Environment variables (set in .env or shell):
#   DATABASE_URL  — app connection string
#
# Run order:
#   ./migrate.sh → ./bootstrap.sh → ./bootstrap-internal.sh → (optionally) ./seed.sh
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

# ── Validate prerequisites ────────────────────────────────────────────────────
if ! psql "${DATABASE_URL}" -c "SELECT 1 FROM treatments LIMIT 0" > /dev/null 2>&1; then
    echo "❌ Treatments table is empty or missing."
    echo "   Run ./bootstrap.sh first (seeds the treatment catalogue)."
    exit 1
fi

# ── Extend staff clinical roles ────────────────────────────────────────────────
echo ""
echo "👥 Extending treatment_record_staff roles..."
echo ""

psql "${DATABASE_URL}" <<SQL
ALTER TABLE treatment_record_staff DROP CONSTRAINT IF EXISTS chk_staff_clinical_role;
ALTER TABLE treatment_record_staff ADD CONSTRAINT chk_staff_clinical_role
    CHECK (role IN ('primary', 'assisting', 'assistant', 'assistant_2', 'receptionist'));
SQL

echo "✅ Staff roles extended (primary, assisting, assistant, assistant_2, receptionist)."
echo ""

# ── Commission rules ──────────────────────────────────────────────────────────
echo ""
echo "💰 Seeding commission rules (internal)..."
echo ""

# Clear existing rules (idempotent — safe to re-run)
psql "${DATABASE_URL}" -c "DELETE FROM commission_rules WHERE TRUE;" > /dev/null 2>&1

psql "${DATABASE_URL}" < bootstrap-internal/001_commission_rules.sql

echo "✅ Commission rules seeded."
echo ""

# ── Link commission rules to treatments ───────────────────────────────────────
echo "🔗 Linking commission rules to treatments..."
echo ""

psql "${DATABASE_URL}" < bootstrap-internal/002_link_commission_rules_to_treatments.sql

echo "✅ Commission rules linked to treatments."
echo ""
echo "─────────────────────────────────────────────────────────────────────────────"
echo "✅ Internal bootstrap complete."
echo ""
