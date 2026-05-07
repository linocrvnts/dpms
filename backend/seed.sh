#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# GC Dental System Backend — Database Seeder
#
# Thin wrapper around `cargo run --bin seed`. All real logic is in Rust.
# This script handles .env loading, environment validation, and passes
# arguments through to the Rust binary.
#
# Usage:
#   ./seed.sh                          # seed with full profile
#   ./seed.sh --profile minimal        # seed with minimal profile
#   ./seed.sh --reset                  # truncate + re-seed (prompts)
#   ./seed.sh --reset --yes            # truncate + re-seed (no prompt)
#   ./seed.sh --reset-only             # truncate only
#   ./seed.sh --help                   # show help
#
# Environment variables (set in .env or shell):
#   DATABASE_URL   — PostgreSQL connection string (required)
#
# Prerequisites:
#   - Rust toolchain (cargo)
#   - Database must exist and have migrations applied (run ./migrate.sh first)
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

# ── Validate environment ──────────────────────────────────────────────────────
if [ -z "${DATABASE_URL}" ]; then
    echo "❌ DATABASE_URL is not set."
    echo "   Set it in .env or your shell, then try again."
    echo ""
    echo "   Example:"
    echo "     DATABASE_URL=postgres://dental_app:password@localhost/dental"
    exit 1
fi

# Quick connectivity check — fail fast before cargo build
if ! psql "${DATABASE_URL}" -c "SELECT 1" > /dev/null 2>&1; then
    echo "❌ Cannot connect to database."
    echo "   URL: ${DATABASE_URL%%@*}@..."
    echo ""
    echo "   Is PostgreSQL running? Have you run ./migrate.sh?"
    exit 1
fi

# Check that migrations have been applied (users table must exist)
if ! psql "${DATABASE_URL}" -c "SELECT 1 FROM users LIMIT 0" > /dev/null 2>&1; then
    echo "❌ Database schema not found (missing 'users' table)."
    echo "   Run ./migrate.sh first, then try again."
    exit 1
fi

# ── Run the Rust seeder ───────────────────────────────────────────────────────
echo ""
exec cargo run --bin seed -- "$@"
