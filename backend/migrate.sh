#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# Dental Clinic Backend — Migration Script
#
# Usage:
#   ./migrate.sh          — run pending migrations only
#   ./migrate.sh --fresh  — drop all tables, re-run migrations, bootstrap seed data
#
# Environment variables (set in .env or shell):
#   DATABASE_URL  — app connection string (postgres://dental_app:...@host/dental)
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

# ── Parse DB name from URL ────────────────────────────────────────────────────
DB_NAME="${DATABASE_URL##*/}"
DB_NAME="${DB_NAME%%\?*}"

# ── --fresh: drop everything, migrate, bootstrap ──────────────────────────────
if [[ "${1:-}" == "--fresh" ]]; then
  echo ""
  echo "⚠️  WARNING: This will DROP ALL TABLES in '${DB_NAME}' and re-create from scratch."
  echo "   All data will be permanently deleted."
  echo ""
  read -rp "   Type YES to confirm: " confirm
  if [[ "$confirm" != "YES" ]]; then
    echo "   Aborted."
    exit 0
  fi

  echo ""
  echo "🗑️  Dropping and recreating public schema..."
  psql "${DATABASE_URL}" <<SQL
DROP SCHEMA public CASCADE;
CREATE SCHEMA public;
GRANT ALL ON SCHEMA public TO current_user;
SQL

  echo "✅ Schema reset."
  echo ""

  echo "🚀 Running all migrations from scratch..."
  sqlx migrate run
  echo "✅ Migrations applied."
  echo ""
  echo "🌱 Now run ./bootstrap.sh to seed data."
  echo ""
  exit 0
fi

# ── Default: run pending migrations only ──────────────────────────────────────
echo ""
echo "🚀 Running pending migrations on '${DB_NAME}'..."
sqlx migrate run
echo ""
echo "✅ Migrations up to date."
echo ""
