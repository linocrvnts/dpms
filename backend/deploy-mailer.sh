#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# GC Dental System — Mailer Lambda Deploy Script
#
# Usage:
#   ./deploy-mailer.sh <env>                # Code only (config managed by Terraform)
#   ./deploy-mailer.sh <env> --with-config  # Code + config (pre-Terraform or override)
#   ENV=internal ./deploy-mailer.sh    # alternative
# ─────────────────────────────────────────────────────────────────────────────
set -e

APP=gcds
ENV="${1:-${ENV:-}}"

if [ -z "$ENV" ]; then
    echo "❌ Environment required. Usage: ./deploy-mailer.sh <dev|uat|internal|prod>"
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

MAILER_NAME="${APP}-email-dispatch-${ENV}"
EVENTS_BUCKET_NAME="${APP}-event-jobs-storage-${ENV}"

FUNCTION_NAME="${FUNCTION_NAME:-$MAILER_NAME}"
REGION="${REGION:-us-west-2}"
MEMORY_MB="${MEMORY_MB:-128}"
TIMEOUT_SECS="${TIMEOUT_SECS:-30}"

# Resolve IAM role — prefer explicit IAM_ROLE, then Terraform output, then auto-derive
if [ -z "${IAM_ROLE:-}" ]; then
    # Try reading from Terraform state
    if terraform -chdir=infra/envs/"${ENV}" output -raw mailer_role_arn 2>/dev/null; then
        IAM_ROLE=$(terraform -chdir=infra/envs/"${ENV}" output -raw mailer_role_arn)
    else
        # Fall back to convention-based ARN using current AWS account
        ACCOUNT_ID=$(aws sts get-caller-identity --query Account --output text 2>/dev/null || true)
        if [ -z "$ACCOUNT_ID" ]; then
            echo "❌ Cannot determine AWS account ID. Set IAM_ROLE explicitly or configure AWS credentials."
            exit 1
        fi
        IAM_ROLE="arn:aws:iam::${ACCOUNT_ID}:role/${APP}-email-dispatch-execution-role-${ENV}"
    fi
fi

: "${SES_FROM_EMAIL:?SES_FROM_EMAIL is required in $ENV_FILE}"
: "${EVENTS_BUCKET:?EVENTS_BUCKET is required in $ENV_FILE}"

echo "🚀 Deploying $FUNCTION_NAME (env: $ENV)"

echo ""
echo "🔨 Building Mailer Lambda (arm64 release)..."
cargo lambda build --release --arm64 -p gcds-mailer

echo "📦 Creating deployment package..."
cd target/lambda/mailer
zip -q function.zip bootstrap
cd ../../..

ENV_VARS="SES_FROM_EMAIL=$SES_FROM_EMAIL"
ENV_VARS="$ENV_VARS,SES_FROM_NAME=${SES_FROM_NAME:-GC Dental System}"
ENV_VARS="$ENV_VARS,SES_REGION=${SES_REGION:-$REGION}"
ENV_VARS="$ENV_VARS,EVENTS_BUCKET=$EVENTS_BUCKET"
ENV_VARS="$ENV_VARS,MAILER_JOBS_PREFIX=${MAILER_JOBS_PREFIX:-mailer/jobs/}"
ENV_VARS="$ENV_VARS,MAILER_FAILED_PREFIX=${MAILER_FAILED_PREFIX:-mailer/failed/}"
ENV_VARS="$ENV_VARS,LOG_LEVEL=${LOG_LEVEL:-info}"

if aws lambda get-function --function-name "$FUNCTION_NAME" --region "$REGION" &>/dev/null; then
    echo "🚀 Updating existing Lambda: $FUNCTION_NAME"
    aws lambda update-function-code \
        --function-name "$FUNCTION_NAME" \
        --region "$REGION" \
        --zip-file fileb://target/lambda/mailer/function.zip \
        --output text --query 'FunctionArn' > /dev/null

    echo "⏳ Waiting for update..."
    aws lambda wait function-updated --function-name "$FUNCTION_NAME" --region "$REGION"

    # Skip config update when Terraform manages it (default).
    # Pass --with-config to also update env vars, memory, and timeout.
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
        --zip-file fileb://target/lambda/mailer/function.zip \
        --environment "Variables={$ENV_VARS}" \
        --timeout "$TIMEOUT_SECS" \
        --memory-size "$MEMORY_MB" \
        --output text --query 'FunctionArn'
fi

echo ""
echo "✅ Deployed $FUNCTION_NAME"
echo ""
echo "ℹ️  S3 event trigger is managed by Terraform (module.mailer_lambda)."
echo "   If not yet applied, run: terraform -chdir=infra/envs/$ENV apply"
