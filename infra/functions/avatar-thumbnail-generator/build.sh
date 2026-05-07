#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Build the avatar thumbnail Lambda deployment package.
#
# Usage:
#   ./build.sh
#
# What this does:
#   1. Installs production dependencies with correct platform binaries
#      for AWS Lambda (linux-arm64-glibc)
#   2. Creates a deterministic zip artifact at dist/function.zip
#
# The zip is consumed by Terraform via filename + source_code_hash.
# This script does NOT call aws lambda update-function-code.
# Run `terraform apply` after building to deploy the new code.
#
# Why --os=linux --cpu=arm64 --libc=glibc?
#   sharp uses platform-specific native binaries (@img/sharp-linux-arm64).
#   Without all three flags, npm may bundle the host OS binary (e.g. darwin)
#   instead of the Lambda runtime binary, causing:
#     "Could not load the sharp module using the linux-arm64 runtime"
#
# Prerequisites:
#   - Node.js 22+ and npm
# ─────────────────────────────────────────────────────────────────────────────

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="${SCRIPT_DIR}/dist"
BUILD_DIR="${SCRIPT_DIR}/.build"
ZIP_FILE="${DIST_DIR}/function.zip"

echo "📦 Building avatar-thumbnail-generator..."

# Clean previous build
rm -rf "${BUILD_DIR}" "${DIST_DIR}"
mkdir -p "${BUILD_DIR}/package" "${DIST_DIR}"

# Copy handler to package root (Lambda expects index.mjs at root)
cp "${SCRIPT_DIR}/src/index.mjs" "${BUILD_DIR}/package/"
cp "${SCRIPT_DIR}/package.json" "${BUILD_DIR}/package/"

# Install production dependencies for Lambda runtime (linux-arm64-glibc).
# All three platform flags are required for sharp to resolve the correct
# native binary: @img/sharp-linux-arm64
cd "${BUILD_DIR}/package"
npm install --omit=dev --os=linux --cpu=arm64 --libc=glibc 2>&1 | tail -5
cd "${SCRIPT_DIR}"

# Verify the correct sharp platform binary was installed
if [ ! -d "${BUILD_DIR}/package/node_modules/@img/sharp-linux-arm64" ]; then
  echo "❌ ERROR: @img/sharp-linux-arm64 not found in node_modules."
  echo "   The Lambda will fail at runtime. Check npm install output above."
  rm -rf "${BUILD_DIR}"
  exit 1
fi
echo "✔ sharp-linux-arm64 binary present"

# Create deterministic zip (sorted, no timestamps that vary across builds)
cd "${BUILD_DIR}/package"
find . -type f ! -name '.DS_Store' | sort | zip -X -@ "${ZIP_FILE}" > /dev/null
cd "${SCRIPT_DIR}"

# Clean up build intermediates (keep only dist/function.zip)
rm -rf "${BUILD_DIR}"

ZIP_SIZE=$(wc -c < "${ZIP_FILE}" | tr -d ' ')
ZIP_KB=$(( ZIP_SIZE / 1024 ))
echo "✅ Built ${ZIP_FILE} (${ZIP_KB} KB)"
echo ""
echo "Next: run 'terraform apply' to deploy the updated code."
