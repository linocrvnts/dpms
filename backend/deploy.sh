#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Lambda Deploy Script
#
# Usage:
#   ./deploy.sh <env>
#   ENV=internal ./deploy.sh
#
# Environments: dev, uat, internal, prod
# ─────────────────────────────────────────────────────────────────────────────
set -e

# ── Environment ───────────────────────────────────────────────────────────────

APP=cervantiq
ENV="${1:-${ENV:-}}"

if [ -z "$ENV" ]; then
    echo "❌ Environment required. Usage: ./deploy.sh <dev|uat|internal|prod>"
    exit 1
fi

case "$ENV" in
    dev|uat|internal|prod) ;;
    *)
        echo "❌ Invalid environment '$ENV'. Must be: dev, uat, internal, prod"
        exit 1
        ;;
esac

# Production safety gate
case "$ENV" in
    internal|prod)
        read -r -p "⚠️  You are about to deploy to ${ENV}. Type 'yes' to continue: " CONFIRM
        if [ "$CONFIRM" != "yes" ]; then
            echo "Aborted."
            exit 1
        fi
        ;;
esac

# ── Load environment-specific config ──────────────────────────────────────────

ENV_FILE=".env.${ENV}"
if [ ! -f "$ENV_FILE" ]; then
    echo "❌ Environment file '$ENV_FILE' not found."
    echo "   Create it from .env.example: cp .env.example $ENV_FILE"
    exit 1
fi

# Source the env file (only sets vars not already in environment)
set -a
source "$ENV_FILE"
set +a

# ── Derived names ─────────────────────────────────────────────────────────────

FUNCTION_NAME="${APP}-api-${ENV}"
REGION="${REGION:-us-west-2}"
MEMORY_MB="${MEMORY_MB:-512}"
TIMEOUT_SECS="${TIMEOUT_SECS:-30}"

# ── Validate required variables ───────────────────────────────────────────────

: "${JWT_SECRET:?JWT_SECRET is required in $ENV_FILE}"
: "${FRONTEND_URL:?FRONTEND_URL is required in $ENV_FILE}"

# ── Fetch secrets from Parameter Store ────────────────────────────────────────

echo "🔑 Fetching DATABASE_URL from Parameter Store..."
DATABASE_URL=$(aws ssm get-parameter \
    --name "/${ENV}/cervantiq/database-url" \
    --with-decryption \
    --region "$REGION" \
    --query 'Parameter.Value' \
    --output text)

if [ -z "$DATABASE_URL" ]; then
    echo "❌ Failed to fetch DATABASE_URL from /${ENV}/cervantiq/database-url"
    exit 1
fi

# ── Build ─────────────────────────────────────────────────────────────────────

echo ""
echo "🔨 Building Lambda function (arm64 release)..."
SQLX_OFFLINE=true cargo lambda build --release --arm64 --no-default-features --bin bootstrap

echo "📦 Creating deployment package..."
cd target/lambda/bootstrap
zip -q function.zip bootstrap
cd ../../..

# ── Build ENV_VARS ────────────────────────────────────────────────────────────

ENV_VARS="DATABASE_URL=$DATABASE_URL"
ENV_VARS="$ENV_VARS,JWT_SECRET=$JWT_SECRET"
ENV_VARS="$ENV_VARS,JWT_EXPIRY_SECS=${JWT_EXPIRY_SECS:-86400}"
ENV_VARS="$ENV_VARS,AUTH_COOKIE_MODE=${AUTH_COOKIE_MODE:-false}"
[ -n "${AUTH_COOKIE_DOMAIN:-}" ]    && ENV_VARS="$ENV_VARS,AUTH_COOKIE_DOMAIN=$AUTH_COOKIE_DOMAIN"
ENV_VARS="$ENV_VARS,CORS_ORIGIN=${CORS_ORIGIN:-*}"
ENV_VARS="$ENV_VARS,DISABLE_INTROSPECTION=${DISABLE_INTROSPECTION:-true}"
ENV_VARS="$ENV_VARS,FRONTEND_URL=$FRONTEND_URL"
ENV_VARS="$ENV_VARS,EMAIL_DELIVERY_MODE=${EMAIL_DELIVERY_MODE:-sync}"
ENV_VARS="$ENV_VARS,LOG_LEVEL=${LOG_LEVEL:-warn}"

[ -n "${ENABLED_DOMAINS:-}" ]        && ENV_VARS="$ENV_VARS,ENABLED_DOMAINS=$ENABLED_DOMAINS"
[ -n "${PUBLIC_ASSETS_BUCKET:-}" ]  && ENV_VARS="$ENV_VARS,PUBLIC_ASSETS_BUCKET=$PUBLIC_ASSETS_BUCKET,S3_REGION=${S3_REGION:-$REGION}"
[ -n "${PATIENT_FILES_BUCKET:-}" ]  && ENV_VARS="$ENV_VARS,PATIENT_FILES_BUCKET=$PATIENT_FILES_BUCKET"
[ -n "${CDN_DOMAIN:-}" ]            && ENV_VARS="$ENV_VARS,CDN_DOMAIN=$CDN_DOMAIN"
[ -n "${SES_FROM_EMAIL:-}" ]        && ENV_VARS="$ENV_VARS,SES_FROM_EMAIL=$SES_FROM_EMAIL,SES_REGION=${SES_REGION:-$REGION}"
[ -n "${SES_FROM_NAME:-}" ]         && ENV_VARS="$ENV_VARS,SES_FROM_NAME=$SES_FROM_NAME"
[ -n "${EVENTS_BUCKET:-}" ]         && ENV_VARS="$ENV_VARS,EVENTS_BUCKET=$EVENTS_BUCKET,MAILER_JOBS_PREFIX=${MAILER_JOBS_PREFIX:-mailer/jobs/},MAILER_FAILED_PREFIX=${MAILER_FAILED_PREFIX:-mailer/failed/}"
[ -n "${APP_NAME:-}" ]              && ENV_VARS="$ENV_VARS,APP_NAME=$APP_NAME"
[ -n "${APP_SHORT_NAME:-}" ]        && ENV_VARS="$ENV_VARS,APP_SHORT_NAME=$APP_SHORT_NAME"
[ -n "${RESET_EXPIRY_SECS:-}" ]     && ENV_VARS="$ENV_VARS,RESET_EXPIRY_SECS=$RESET_EXPIRY_SECS"

# Patient assets CDN domain — used by the API Lambda to construct photo URLs
[ -n "${PATIENT_ASSETS_DOMAIN:-}" ] && ENV_VARS="$ENV_VARS,PATIENT_ASSETS_DOMAIN=$PATIENT_ASSETS_DOMAIN"

# ── Deploy ────────────────────────────────────────────────────────────────────

# Resolve IAM role — prefer explicit IAM_ROLE, then auto-derive from AWS account
ROLE="${IAM_ROLE:-}"
if [ -z "$ROLE" ]; then
    ACCOUNT_ID=$(aws sts get-caller-identity --query Account --output text 2>/dev/null || true)
    if [ -z "$ACCOUNT_ID" ]; then
        echo "❌ Cannot determine AWS account ID. Set IAM_ROLE explicitly or configure AWS credentials."
        exit 1
    fi
    ROLE="arn:aws:iam::${ACCOUNT_ID}:role/${APP}-api-execution-role-${ENV}"
fi

echo "🚀 Deploying $FUNCTION_NAME (env: $ENV, ${MEMORY_MB}MB)"
echo "   Region:    $REGION"
echo "   Env file:  $ENV_FILE"

if aws lambda get-function --function-name "$FUNCTION_NAME" --region "$REGION" &>/dev/null; then
    echo "🚀 Updating existing Lambda: $FUNCTION_NAME"

    aws lambda update-function-code \
        --function-name "$FUNCTION_NAME" \
        --region "$REGION" \
        --zip-file fileb://target/lambda/bootstrap/function.zip \
        --output text --query 'FunctionArn' > /dev/null

    echo "⏳ Waiting for update..."
    aws lambda wait function-updated --function-name "$FUNCTION_NAME" --region "$REGION"

    echo "⚙️  Applying configuration..."
    aws lambda update-function-configuration \
        --function-name "$FUNCTION_NAME" \
        --region "$REGION" \
        --environment "Variables={$ENV_VARS}" \
        --timeout "$TIMEOUT_SECS" \
        --memory-size "$MEMORY_MB" \
        --output text --query 'FunctionArn' > /dev/null
else
    echo "🆕 Creating new Lambda: $FUNCTION_NAME"

    aws lambda create-function \
        --function-name "$FUNCTION_NAME" \
        --region "$REGION" \
        --runtime provided.al2023 \
        --role "$ROLE" \
        --handler bootstrap \
        --architectures arm64 \
        --zip-file fileb://target/lambda/bootstrap/function.zip \
        --environment "Variables={$ENV_VARS}" \
        --timeout "$TIMEOUT_SECS" \
        --memory-size "$MEMORY_MB" \
        --output text --query 'FunctionArn'
fi

echo "✅ Deployed $FUNCTION_NAME successfully"

# ── Optional: run migrations ──────────────────────────────────────────────────

if [ "${RUN_MIGRATIONS:-false}" = "true" ]; then
    echo "🗄️  Running database migrations..."
    DATABASE_URL="$DATABASE_URL" sqlx migrate run
    echo "✅ Migrations complete"
fi
