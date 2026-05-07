#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# GC Dental System — Retention Lambda Deploy Script
#
# Usage:
#   ./deploy-retention.sh <env>                # Code only (config managed by Terraform)
#   ./deploy-retention.sh <env> --with-config  # Code + config (pre-Terraform or override)
# ─────────────────────────────────────────────────────────────────────────────
set -e

APP=gcds
ENV="${1:-${ENV:-}}"

if [ -z "$ENV" ]; then
    echo "❌ Environment required. Usage: ./deploy-retention.sh <dev|uat|internal|prod>"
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

ENV_FILE=".env.${ENV}"
if [ ! -f "$ENV_FILE" ]; then
    echo "❌ Environment file '$ENV_FILE' not found."
    exit 1
fi

set -a
source "$ENV_FILE"
set +a

FUNCTION_NAME="${APP}-retention-${ENV}"
REGION="${REGION:-us-west-2}"
MEMORY_MB="${MEMORY_MB:-256}"
TIMEOUT_SECS="${TIMEOUT_SECS:-300}"

# Resolve IAM role
if [ -z "${IAM_ROLE:-}" ]; then
    ACCOUNT_ID=$(aws sts get-caller-identity --query Account --output text 2>/dev/null || true)
    if [ -z "$ACCOUNT_ID" ]; then
        echo "❌ Cannot determine AWS account ID. Set IAM_ROLE explicitly or configure AWS credentials."
        exit 1
    fi
    IAM_ROLE="arn:aws:iam::${ACCOUNT_ID}:role/${APP}-retention-execution-role-${ENV}"
fi

: "${DATABASE_URL:?DATABASE_URL is required in $ENV_FILE}"

echo "🚀 Deploying $FUNCTION_NAME (env: $ENV)"

echo ""
echo "🔨 Building Retention Lambda (arm64 release)..."
cargo lambda build --release --arm64 --bin retention

echo "📦 Creating deployment package..."
cd target/lambda/retention
zip -q function.zip bootstrap
cd ../../..

ENV_VARS="DATABASE_URL=$DATABASE_URL"
ENV_VARS="$ENV_VARS,DRY_RUN=${DRY_RUN:-true}"
ENV_VARS="$ENV_VARS,LOG_LEVEL=${LOG_LEVEL:-info}"
ENV_VARS="$ENV_VARS,LOGIN_ATTEMPTS_RETENTION_DAYS=${LOGIN_ATTEMPTS_RETENTION_DAYS:-90}"
ENV_VARS="$ENV_VARS,SECURITY_RECORDS_RETENTION_DAYS=${SECURITY_RECORDS_RETENTION_DAYS:-365}"

if aws lambda get-function --function-name "$FUNCTION_NAME" --region "$REGION" &>/dev/null; then
    echo "🚀 Updating existing Lambda: $FUNCTION_NAME"
    aws lambda update-function-code \
        --function-name "$FUNCTION_NAME" \
        --region "$REGION" \
        --zip-file fileb://target/lambda/retention/function.zip \
        --output text --query 'FunctionArn' > /dev/null

    echo "⏳ Waiting for update..."
    aws lambda wait function-updated --function-name "$FUNCTION_NAME" --region "$REGION"

    if [ "${1:-}" = "--with-config" ] || [ "${2:-}" = "--with-config" ]; then
        echo "⚙️  Applying configuration (--with-config)..."
        aws lambda update-function-configuration \
            --function-name "$FUNCTION_NAME" \
            --region "$REGION" \
            --environment "Variables={$ENV_VARS}" \
            --timeout "$TIMEOUT_SECS" \
            --memory-size "$MEMORY_MB" \
            --output text --query 'FunctionArn' > /dev/null
    else
        echo "⚙️  Skipping config update (managed by Terraform). Use --with-config to override."
    fi
else
    echo "🆕 Creating new Lambda: $FUNCTION_NAME"
    aws lambda create-function \
        --function-name "$FUNCTION_NAME" \
        --region "$REGION" \
        --runtime provided.al2023 \
        --role "$IAM_ROLE" \
        --handler bootstrap \
        --architectures arm64 \
        --zip-file fileb://target/lambda/retention/function.zip \
        --environment "Variables={$ENV_VARS}" \
        --timeout "$TIMEOUT_SECS" \
        --memory-size "$MEMORY_MB" \
        --output text --query 'FunctionArn'
fi

echo ""
echo "✅ Deployed $FUNCTION_NAME"
echo ""
echo "ℹ️  EventBridge schedule is managed by Terraform (module.retention_lambda)."
echo "   If not yet applied, run: terraform -chdir=infra/envs/$ENV apply"
echo ""
echo "   Default: DRY_RUN=true (preview only). Set DRY_RUN=false in Terraform"
echo "   or Lambda config to enable live enforcement."
