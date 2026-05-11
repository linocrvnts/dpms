#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Frontend Deploy Script
#
# Builds the Vue 3 SPA for the target environment, syncs the output to S3,
# and invalidates the CloudFront cache so the new version is served immediately.
#
# Usage:
#   ./deploy.sh <env>
#
# Environments: dev, uat, internal, prod
#
# Prerequisites:
#   - Node.js + npm (for building)
#   - AWS CLI v2 (for S3 sync + CloudFront invalidation)
#   - AWS credentials with s3:PutObject, s3:DeleteObject, s3:ListBucket
#     on the frontend bucket, and cloudfront:CreateInvalidation on the
#     distribution
#
# What it does:
#   1. Runs `npm run build:<env>` (Vite build with --mode <env>)
#   2. Syncs dist/ to the S3 frontend bucket (with --delete)
#   3. Invalidates CloudFront so index.html picks up the new deploy
#
# Cache strategy:
#   - /assets/* (Vite content-hashed JS/CSS): Cache-Control max-age=31536000
#     These filenames change on every build, so aggressive caching is safe.
#   - Everything else (index.html, favicon, etc.): Cache-Control max-age=60
#     Short TTL so new deploys propagate within a minute.
# ─────────────────────────────────────────────────────────────────────────────
set -e

# ── Environment ───────────────────────────────────────────────────────────────

ENV="${1:-${ENV:-}}"

if [ -z "$ENV" ]; then
    echo "❌ Environment required. Usage: ./deploy.sh <env>"
    exit 1
fi

case "$ENV" in
    dev|uat|internal|prod) ;;
    *)
        echo "❌ Invalid environment '$ENV'. Must be: dev, uat, internal, prod"
        exit 1
        ;;
esac

# Distribution IDs per environment
case "$ENV" in
    dev) DISTRIBUTION_ID="E1BJTMPGQ6AXMK" ;;
esac

# ── Configuration ─────────────────────────────────────────────────────────────
# Override these via environment variables or set them here per environment.

APP="cervantiq"
REGION="${AWS_REGION:-us-west-2}"
S3_BUCKET="${S3_BUCKET:-${APP}-frontend-app-${ENV}}"

# Production safety gate
case "$ENV" in
    internal|prod)
        read -r -p "⚠️  You are about to deploy frontend to ${ENV}. Type 'yes' to continue: " CONFIRM
        if [ "$CONFIRM" != "yes" ]; then
            echo "Aborted."
            exit 1
        fi
        ;;
esac

# ── Build ─────────────────────────────────────────────────────────────────────

echo ""
echo "🔨 Building frontend (env: $ENV)..."
npm run "build:${ENV}"

DIST_DIR="dist"
if [ ! -d "$DIST_DIR" ]; then
    echo "❌ Build output not found at $DIST_DIR"
    exit 1
fi

# ── Upload to S3 ──────────────────────────────────────────────────────────────
# Two-pass sync:
#   1. Hashed assets (/assets/*) — immutable, long cache
#   2. Everything else — short cache, synced with --delete to clean up old files

echo ""
echo "📦 Syncing to s3://${S3_BUCKET}..."

# Pass 1: Hashed assets — long cache, immutable
echo "   → /assets/* (cache: 1 year)"
aws s3 sync "$DIST_DIR/assets" "s3://${S3_BUCKET}/assets" \
    --region "$REGION" \
    --cache-control "public, max-age=31536000, immutable" \
    --delete

# Pass 2: Everything else — short cache
echo "   → / (cache: 60s)"
aws s3 sync "$DIST_DIR" "s3://${S3_BUCKET}" \
    --region "$REGION" \
    --cache-control "public, max-age=60" \
    --exclude "assets/*" \
    --delete

echo "✅ S3 sync complete"

# ── CloudFront invalidation ──────────────────────────────────────────────────
# Invalidate index.html and the root path so CloudFront serves the new version
# immediately. Hashed assets don't need invalidation — new filenames are
# picked up automatically once index.html updates.

if [ -n "$DISTRIBUTION_ID" ]; then
    echo ""
    echo "🌐 Invalidating CloudFront (distribution: $DISTRIBUTION_ID)..."
    INVALIDATION_ID=$(aws cloudfront create-invalidation \
        --distribution-id "$DISTRIBUTION_ID" \
        --paths "/" "/index.html" \
        --query 'Invalidation.Id' \
        --output text)
    echo "   Invalidation ID: $INVALIDATION_ID"
    echo "✅ CloudFront invalidation created"
    echo ""
    echo "🎉 Frontend deployed to $ENV"
    echo "   Bucket: s3://${S3_BUCKET}"
    echo "   CDN:    invalidation $INVALIDATION_ID in progress"
else
    echo ""
    echo "🎉 Frontend deployed to $ENV"
    echo "   Bucket: s3://${S3_BUCKET}"
    echo ""
    echo "⚠️  No DISTRIBUTION_ID configured for '$ENV' — skipped CloudFront invalidation."
fi
