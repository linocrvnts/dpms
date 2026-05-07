#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Build the patient-assets-cookie-signer Lambda deployment package.
#
# Usage:
#   ./build.sh
#
# What this does:
#   1. Installs production dependencies (AWS SDK SSM client)
#   2. Creates a deterministic zip artifact at dist/function.zip
#
# The zip is consumed by Terraform via filename + source_code_hash.
# Run `terraform apply` after building to deploy the new code.
#
# Prerequisites:
#   - Node.js 22+ and npm
# ─────────────────────────────────────────────────────────────────────────────

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="${SCRIPT_DIR}/dist"
BUILD_DIR="${SCRIPT_DIR}/.build"
ZIP_FILE="${DIST_DIR}/function.zip"

echo "📦 Building patient-assets-cookie-signer..."

# Clean previous build
rm -rf "${BUILD_DIR}" "${DIST_DIR}"
mkdir -p "${BUILD_DIR}/package" "${DIST_DIR}"

# Copy handler to package root
cp "${SCRIPT_DIR}/src/index.mjs" "${BUILD_DIR}/package/"
cp "${SCRIPT_DIR}/package.json" "${BUILD_DIR}/package/"

# Install production dependencies for Lambda runtime
cd "${BUILD_DIR}/package"
npm install --omit=dev 2>&1 | tail -5
cd "${SCRIPT_DIR}"

# Create deterministic zip
cd "${BUILD_DIR}/package"
find . -type f ! -name '.DS_Store' | sort | zip -X -@ "${ZIP_FILE}" > /dev/null
cd "${SCRIPT_DIR}"

# Clean up build intermediates
rm -rf "${BUILD_DIR}"

ZIP_SIZE=$(wc -c < "${ZIP_FILE}" | tr -d ' ')
ZIP_KB=$(( ZIP_SIZE / 1024 ))
echo "✅ Built ${ZIP_FILE} (${ZIP_KB} KB)"
echo ""
echo "Next: run 'terraform apply' to deploy the updated code."
