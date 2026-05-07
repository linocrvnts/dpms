#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# GC Dental System Backend — Local Development Server
#
# Starts the Axum HTTP server for local development.
# Reads environment variables from .env if present.
#
# Usage:
#   ./serve.sh              # start on default port (8080)
#   PORT=9090 ./serve.sh    # start on a custom port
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
else
    echo "⚠️  No .env file found. Copy .env.example to .env and fill in your values."
    echo "   Continuing with environment variables already set in the shell."
fi

# ── Validate required variables ───────────────────────────────────────────────
: "${DATABASE_URL:?DATABASE_URL is required. Set it in .env or your shell.}"
: "${JWT_SECRET:?JWT_SECRET is required. Set it in .env or your shell.}"

# ── Run ───────────────────────────────────────────────────────────────────────
PORT="${PORT:-8080}"

echo ""
echo "🦷 Starting GC Dental System backend dev server..."
echo "   http://localhost:${PORT}/graphql  ← GraphiQL playground"
echo "   http://localhost:${PORT}/health   ← health check"
echo ""

exec cargo run --bin server
