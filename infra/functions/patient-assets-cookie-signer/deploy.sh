#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Deploy the patient-assets-cookie-signer Lambda.
#
# Usage:
#   ./deploy.sh <env>
#
# This script:
#   1. Builds the zip (calls build.sh)
#   2. Updates the Lambda function code
#   3. Updates the Lambda environment variables
#
# The Lambda function must already exist (created by Terraform).
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP=cervantiq
ENV="${1:-}"

if [ -z "$ENV" ]; then
  echo "❌ Usage: ./deploy.sh <dev|uat|internal|prod>"
  exit 1
fi

case "$ENV" in
  dev|uat|internal|prod) ;;
  *) echo "❌ Invalid environment '$ENV'."; exit 1 ;;
esac

# Production safety gate
case "$ENV" in
  internal|prod)
    read -r -p "⚠️  Deploy patient-assets to ${ENV}? Type 'yes': " CONFIRM
    [ "$CONFIRM" = "yes" ] || { echo "Aborted."; exit 1; }
    ;;
esac

# Load backend env file for the shared secrets
BACKEND_ENV="${SCRIPT_DIR}/../../../backend/.env.${ENV}"
if [ ! -f "$BACKEND_ENV" ]; then
  echo "❌ Backend env file not found: $BACKEND_ENV"
  exit 1
fi

set -a
source "$BACKEND_ENV"
set +a

FUNCTION_NAME="${APP}-patient-assets-${ENV}"
REGION="${REGION:-us-west-2}"
ZIP_FILE="${SCRIPT_DIR}/dist/function.zip"

# Validate required variables
: "${JWT_SECRET:?JWT_SECRET is required}"
: "${PATIENT_ASSETS_DOMAIN:?PATIENT_ASSETS_DOMAIN is required}"
: "${PATIENT_ASSETS_KEY_PAIR_ID:?PATIENT_ASSETS_KEY_PAIR_ID is required}"
: "${PATIENT_ASSETS_PRIVATE_KEY_PARAM:?PATIENT_ASSETS_PRIVATE_KEY_PARAM is required}"

# Build
echo "🔨 Building..."
"${SCRIPT_DIR}/build.sh"

# Deploy code
echo "🚀 Deploying $FUNCTION_NAME (env: $ENV)"

aws lambda update-function-code \
  --function-name "$FUNCTION_NAME" \
  --region "$REGION" \
  --zip-file "fileb://${ZIP_FILE}" \
  --output text --query 'FunctionArn' > /dev/null

echo "⏳ Waiting for update..."
aws lambda wait function-updated --function-name "$FUNCTION_NAME" --region "$REGION"

# Build env vars string
ENV_VARS="JWT_SECRET=$JWT_SECRET"
ENV_VARS="$ENV_VARS,PATIENT_ASSETS_DOMAIN=$PATIENT_ASSETS_DOMAIN"
ENV_VARS="$ENV_VARS,PATIENT_ASSETS_KEY_PAIR_ID=$PATIENT_ASSETS_KEY_PAIR_ID"
ENV_VARS="$ENV_VARS,PATIENT_ASSETS_PRIVATE_KEY_PARAM=$PATIENT_ASSETS_PRIVATE_KEY_PARAM"
ENV_VARS="$ENV_VARS,PATIENT_ASSETS_COOKIE_TTL_SECONDS=${PATIENT_ASSETS_COOKIE_TTL_SECONDS:-900}"
ENV_VARS="$ENV_VARS,CORS_ORIGIN=${CORS_ORIGIN:-*}"
ENV_VARS="$ENV_VARS,AUTH_COOKIE_MODE=${AUTH_COOKIE_MODE:-false}"
ENV_VARS="$ENV_VARS,S3_REGION=${S3_REGION:-$REGION}"
ENV_VARS="$ENV_VARS,LOG_LEVEL=${LOG_LEVEL:-warn}"
[ -n "${PATIENT_ASSETS_COOKIE_DOMAIN:-}" ] && ENV_VARS="$ENV_VARS,PATIENT_ASSETS_COOKIE_DOMAIN=$PATIENT_ASSETS_COOKIE_DOMAIN"

echo "⚙️  Applying configuration..."
aws lambda update-function-configuration \
  --function-name "$FUNCTION_NAME" \
  --region "$REGION" \
  --environment "Variables={$ENV_VARS}" \
  --output text --query 'FunctionArn' > /dev/null

echo "✅ Deployed $FUNCTION_NAME"
