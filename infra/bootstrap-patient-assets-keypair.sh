#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — CloudFront Signed Cookie Keypair Bootstrap
# ─────────────────────────────────────────────────────────────────────────────
# Generates an RSA-2048 keypair for CloudFront signed cookies (patient assets),
# stores the private key in SSM Parameter Store as a SecureString, and writes
# the public key into the environment's terraform.tfvars.
#
# The private key is NEVER echoed to the terminal or written to disk.
#
# Prerequisites:
#   - AWS CLI v2 configured with credentials for the target account
#   - openssl
#
# Usage:
#   ./bootstrap-patient-assets-keypair.sh <env>
#
# Arguments:
#   env   dev | uat | internal | prod
#
# What it does:
#   1. Generates an RSA-2048 keypair in memory (named pipes)
#   2. Stores the private key in SSM: /<env>/cervantiq/cloudfront/patient-assets/private-key
#   3. Appends the public key to infra/envs/<env>/terraform.tfvars as
#      cloudfront_public_key_pem
#
# After running:
#   cd infra && ./tf.sh plan <env>   — to see the CloudFront key resource
#   cd infra && ./tf.sh apply <env>  — to create the key group
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail

# ── Constants ─────────────────────────────────────────────────────────────────

APP="cervantiq"
REGION="${AWS_REGION:-us-west-2}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# ── Arguments ─────────────────────────────────────────────────────────────────

if [[ $# -lt 1 ]]; then
  echo "Usage: ./bootstrap-patient-assets-keypair.sh <env>"
  echo ""
  echo "  env   dev | uat | internal | prod"
  echo ""
  echo "Examples:"
  echo "  ./bootstrap-cf-keypair.sh dev"
  echo "  ./bootstrap-cf-keypair.sh internal"
  exit 1
fi

ENV="$1"

# ── Validate environment ──────────────────────────────────────────────────────

case "$ENV" in
  dev|uat|internal|prod) ;;
  *)
    echo "❌ Invalid environment '$ENV'. Must be: dev, uat, internal, prod"
    exit 1
    ;;
esac

# ── Production safety gate ────────────────────────────────────────────────────

case "$ENV" in
  internal|prod)
    echo "⚠️  You are about to generate a CloudFront signing keypair for $(echo "$ENV" | tr '[:lower:]' '[:upper:]')."
    read -rp "Type 'yes' to continue: " CONFIRM
    if [[ "$CONFIRM" != "yes" ]]; then
      echo "Aborted."
      exit 1
    fi
    ;;
esac

# ── Check prerequisites ──────────────────────────────────────────────────────

for cmd in aws openssl; do
  if ! command -v "$cmd" &>/dev/null; then
    echo "❌ Required command not found: $cmd"
    exit 1
  fi
done

TFVARS_PATH="${SCRIPT_DIR}/envs/${ENV}/terraform.tfvars"
if [[ ! -f "$TFVARS_PATH" ]]; then
  echo "❌ terraform.tfvars not found: ${TFVARS_PATH}"
  echo "   Create the environment directory first: infra/envs/${ENV}/"
  exit 1
fi

# ── Check for existing SSM parameter ─────────────────────────────────────────

SSM_PARAM_PATH="/${ENV}/${APP}/cloudfront/patient-assets/private-key"

if aws ssm get-parameter --name "$SSM_PARAM_PATH" --region "$REGION" &>/dev/null; then
  echo "⚠️  SSM parameter already exists: ${SSM_PARAM_PATH}"
  read -rp "Overwrite? (yes/no): " OVERWRITE
  if [[ "$OVERWRITE" != "yes" ]]; then
    echo "Aborted."
    exit 1
  fi
fi

# ── Check if tfvars already has a public key ──────────────────────────────────

if grep -q 'cloudfront_public_key_pem' "$TFVARS_PATH"; then
  echo "⚠️  terraform.tfvars already contains cloudfront_public_key_pem."
  read -rp "Replace it? (yes/no): " REPLACE
  if [[ "$REPLACE" != "yes" ]]; then
    echo "Aborted."
    exit 1
  fi
fi

# ── Generate keypair in memory ────────────────────────────────────────────────
# Private key never touches disk. We use process substitution and variables.

echo ""
echo "🔑 Generating RSA-2048 keypair..."

PRIVATE_KEY_PEM=$(openssl genrsa 2048 2>/dev/null)
PUBLIC_KEY_PEM=$(echo "$PRIVATE_KEY_PEM" | openssl rsa -pubout 2>/dev/null)

if [[ -z "$PRIVATE_KEY_PEM" || -z "$PUBLIC_KEY_PEM" ]]; then
  echo "❌ Failed to generate keypair."
  exit 1
fi

echo "   ✅ Keypair generated (private key is in memory only)."

# ── Store private key in SSM Parameter Store ──────────────────────────────────

echo ""
echo "🔐 Storing private key in SSM Parameter Store..."
echo "   Path: ${SSM_PARAM_PATH}"

# put-parameter with --tags only works on create; fall back to --overwrite for updates.
if ! aws ssm put-parameter \
  --name "$SSM_PARAM_PATH" \
  --type "SecureString" \
  --value "$PRIVATE_KEY_PEM" \
  --region "$REGION" \
  --description "CloudFront signing private key for patient assets (${ENV})" \
  --tags "Key=Environment,Value=${ENV}" "Key=Project,Value=${APP}" "Key=Purpose,Value=cloudfront-signed-cookies" \
  2>/dev/null; then

  aws ssm put-parameter \
    --name "$SSM_PARAM_PATH" \
    --type "SecureString" \
    --value "$PRIVATE_KEY_PEM" \
    --region "$REGION" \
    --overwrite \
    --description "CloudFront signing private key for patient assets (${ENV})"
fi

echo "   ✅ Private key stored."

# ── Write public key to terraform.tfvars ──────────────────────────────────────

echo ""
echo "📝 Writing public key to terraform.tfvars..."
echo "   File: ${TFVARS_PATH}"

# Remove existing cloudfront_public_key_pem block (if replacing)
if grep -q 'cloudfront_public_key_pem' "$TFVARS_PATH"; then
  # Remove from the variable line through the closing EOT
  sed -i '' '/^# CloudFront signed cookies/,/^EOT$/d' "$TFVARS_PATH"
  # Also remove the variable assignment if it's a single-line form
  sed -i '' '/^cloudfront_public_key_pem/d' "$TFVARS_PATH"
  # Clean up trailing blank lines
  sed -i '' -e :a -e '/^\n*$/{$d;N;ba' -e '}' "$TFVARS_PATH"
fi

# Append the public key as a heredoc
cat >> "$TFVARS_PATH" <<TFVARS

# CloudFront signed cookies — generated by bootstrap-cf-keypair.sh
# Private key stored in SSM: ${SSM_PARAM_PATH}
cloudfront_public_key_pem = <<EOT
${PUBLIC_KEY_PEM}
EOT
TFVARS

echo "   ✅ Public key written."

# ── Clear sensitive variables ─────────────────────────────────────────────────

PRIVATE_KEY_PEM=""
unset PRIVATE_KEY_PEM

# ── Summary ───────────────────────────────────────────────────────────────────

echo ""
echo "═══════════════════════════════════════════════════════════════════════"
echo "  ✅ CloudFront signing keypair bootstrapped"
echo "═══════════════════════════════════════════════════════════════════════"
echo ""
echo "  Environment : ${ENV}"
echo "  SSM param   : ${SSM_PARAM_PATH}"
echo "  tfvars      : ${TFVARS_PATH}"
echo "  Region      : ${REGION}"
echo ""
echo "  Verify the SSM parameter exists:"
echo "    aws ssm get-parameter --name ${SSM_PARAM_PATH} --region ${REGION} --query Parameter.Name"
echo ""
echo "  Next steps:"
echo "    cd infra"
echo "    ./tf.sh plan ${ENV}    # Review the CloudFront key + key group changes"
echo "    ./tf.sh apply ${ENV}   # Apply"
echo ""
