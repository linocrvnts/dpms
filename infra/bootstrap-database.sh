#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Database Bootstrap Script
# ─────────────────────────────────────────────────────────────────────────────
# Creates the PostgreSQL database and application user on a remote EC2 instance
# via SSM Session Manager, then stores the connection string in SSM Parameter
# Store.
#
# How it works:
#   1. Opens an SSM session to the EC2 instance
#   2. Runs `sudo -u postgres psql` on the instance (peer auth — no password)
#   3. Creates the database and application user
#   4. Stores the DATABASE_URL in SSM Parameter Store as a SecureString
#
# Prerequisites:
#   - AWS CLI v2 with Session Manager plugin installed
#   - SSM agent running on the target EC2 instance
#   - PostgreSQL client installed on the EC2 instance
#   - IAM permissions: ssm:StartSession, ssm:SendCommand, ssm:GetCommandInvocation,
#                      ssm:PutParameter
#
# Usage:
#   ./bootstrap-db.sh <env> <ec2-instance-id> <pg-endpoint>
#
# Arguments:
#   env               dev | uat | internal | prod
#   ec2-instance-id   EC2 instance ID (e.g., i-0abc123def456789a)
#   pg-endpoint       PostgreSQL host — private IP or RDS endpoint
#                     (e.g., 10.0.1.50 or cervantiq-dev.xxxx.us-west-2.rds.amazonaws.com)
#
# When PG runs on the same EC2 instance, the script automatically uses
# `sudo -u postgres psql` (peer auth via Unix socket) for the bootstrap
# commands, while storing the real private IP in the DATABASE_URL so that
# Lambda and other remote consumers can connect over TCP.
#
# Examples:
#   # PG on the same EC2 instance — bootstrap uses peer auth, URL uses private IP
#   ./bootstrap-db.sh dev i-0abc123def456789a 10.0.1.50
#
#   # RDS endpoint — bootstrap and URL both use TCP
#   ./bootstrap-db.sh internal i-0abc123def456789a cervantiq-internal.xxxx.us-west-2.rds.amazonaws.com
#
# The stored parameter path: /<env>/cervantiq/database-url
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail

# ── Constants ─────────────────────────────────────────────────────────────────

APP="cervantiq"
DB_NAME="cervantiq"
DB_USER="cervantiq_app"
PG_PORT=5432
REGION="${AWS_REGION:-us-west-2}"

# ── Arguments ─────────────────────────────────────────────────────────────────

if [[ $# -lt 3 ]]; then
    echo "Usage: ./bootstrap-db.sh <env> <ec2-instance-id> <pg-endpoint>"
    echo ""
    echo "  env               dev | uat | internal | prod"
    echo "  ec2-instance-id   e.g., i-0abc123def456789a"
    echo "  pg-endpoint       Private IP or RDS endpoint"
    echo ""
    echo "Examples:"
    echo "  ./bootstrap-db.sh dev i-0abc123def456789a 10.0.1.50"
    echo "  ./bootstrap-db.sh internal i-0abc123def456789a cervantiq-internal.xxxx.us-west-2.rds.amazonaws.com"
    exit 1
fi

ENV="$1"
INSTANCE_ID="$2"
PG_ENDPOINT="$3"

# ── Validate environment ──────────────────────────────────────────────────────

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
        echo "⚠️  You are about to bootstrap the database for $(echo "$ENV" | tr '[:lower:]' '[:upper:]')."
        read -rp "Type 'yes' to continue: " CONFIRM
        if [[ "$CONFIRM" != "yes" ]]; then
            echo "Aborted."
            exit 1
        fi
        ;;
esac

# ── Validate instance ID format ──────────────────────────────────────────────

if [[ ! "$INSTANCE_ID" =~ ^i-[0-9a-f]{8,17}$ ]]; then
    echo "❌ Invalid EC2 instance ID: $INSTANCE_ID"
    echo "   Expected format: i-0abc123def456789a"
    exit 1
fi

# ── Check local prerequisites ─────────────────────────────────────────────────

for cmd in aws jq; do
    if ! command -v "$cmd" &>/dev/null; then
        echo "❌ Required command not found: $cmd"
        exit 1
    fi
done

# ── Generate credentials ─────────────────────────────────────────────────────

DB_PASSWORD=$(openssl rand -base64 32 | tr -d '/+=' | head -c 40)
DATABASE_URL="postgres://${DB_USER}:${DB_PASSWORD}@${PG_ENDPOINT}:${PG_PORT}/${DB_NAME}"
SSM_PARAM_PATH="/${ENV}/${APP}/database-url"

echo ""
echo "🗄️  Database Bootstrap"
echo "   Environment : ${ENV}"
echo "   Instance    : ${INSTANCE_ID}"
echo "   PG endpoint : ${PG_ENDPOINT}"
echo "   Database    : ${DB_NAME}"
echo "   User        : ${DB_USER}"
echo "   SSM param   : ${SSM_PARAM_PATH}"
echo "   Region      : ${REGION}"
echo ""

# ── Build the remote SQL script ───────────────────────────────────────────────
# This script runs on the EC2 instance via SSM RunCommand.
# It uses `sudo -u postgres psql` for peer authentication (no password needed).

# Escape single quotes in the password for SQL safety
ESCAPED_PASSWORD="${DB_PASSWORD//\'/\'\'}"

read -r -d '' REMOTE_SCRIPT <<'OUTER' || true
#!/bin/bash
set -euo pipefail

PG_ENDPOINT="__PG_ENDPOINT__"
PG_PORT="__PG_PORT__"
DB_NAME="__DB_NAME__"
DB_USER="__DB_USER__"
DB_PASSWORD='__DB_PASSWORD__'

PSQL_CMD="sudo -u postgres psql"

# Determine if PG_ENDPOINT is local to this instance.
# - localhost / 127.0.0.1 → always local (peer auth via Unix socket)
# - Private IP that matches a local interface → also local
# - Anything else (RDS endpoint, remote IP) → connect via TCP with -h
IS_LOCAL=false
if [[ "$PG_ENDPOINT" == "localhost" || "$PG_ENDPOINT" == "127.0.0.1" ]]; then
    IS_LOCAL=true
elif ip -4 addr show 2>/dev/null | grep -qF "inet ${PG_ENDPOINT}/"; then
    IS_LOCAL=true
    echo "Detected PG_ENDPOINT ${PG_ENDPOINT} as a local interface — using peer auth."
fi

if [[ "$IS_LOCAL" == "false" ]]; then
    PSQL_CMD="sudo -u postgres psql -h $PG_ENDPOINT -p $PG_PORT"
fi

echo "=== Creating database user ==="
$PSQL_CMD -d postgres -v ON_ERROR_STOP=1 <<SQL
DO \$\$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = '${DB_USER}') THEN
        CREATE ROLE "${DB_USER}" WITH LOGIN PASSWORD '${DB_PASSWORD}';
        RAISE NOTICE 'Created role ${DB_USER}';
    ELSE
        ALTER ROLE "${DB_USER}" WITH PASSWORD '${DB_PASSWORD}';
        RAISE NOTICE 'Role ${DB_USER} already exists — password updated';
    END IF;
END
\$\$;
SQL

echo "=== Creating database ==="
DB_EXISTS=$($PSQL_CMD -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname = '${DB_NAME}';" 2>/dev/null || echo "")

if [[ "$DB_EXISTS" == "1" ]]; then
    echo "Database '${DB_NAME}' already exists — skipping creation."
else
    $PSQL_CMD -d postgres -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"${DB_NAME}\" OWNER \"${DB_USER}\";"
    echo "Database '${DB_NAME}' created."
fi

echo "=== Granting privileges ==="
$PSQL_CMD -d "${DB_NAME}" -v ON_ERROR_STOP=1 <<SQL
GRANT ALL PRIVILEGES ON DATABASE "${DB_NAME}" TO "${DB_USER}";
GRANT ALL ON SCHEMA public TO "${DB_USER}";
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT ALL ON TABLES TO "${DB_USER}";
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT ALL ON SEQUENCES TO "${DB_USER}";
SQL

echo "=== Verifying app user connectivity ==="
if [[ "$IS_LOCAL" == "true" ]]; then
    # PG is on this instance — peer auth already proved the user works.
    # TCP verification would require a pg_hba.conf entry for 127.0.0.1 which
    # may not exist. Real connectivity (Lambda → private IP) is validated
    # after security-group and pg_hba.conf are configured for the VPC CIDR.
    echo "Skipping TCP verification for local PG — user was created via peer auth."
else
    PGPASSWORD='${DB_PASSWORD}' psql -h "${PG_ENDPOINT}" -p "${PG_PORT}" -U "${DB_USER}" -d "${DB_NAME}" \
        -c "SELECT current_user, current_database();" || {
        echo "WARNING: App user connectivity check failed. Check pg_hba.conf and security groups."
        exit 1
    }
fi

echo "=== Database bootstrap complete ==="
OUTER

# Substitute placeholders
REMOTE_SCRIPT="${REMOTE_SCRIPT//__PG_ENDPOINT__/$PG_ENDPOINT}"
REMOTE_SCRIPT="${REMOTE_SCRIPT//__PG_PORT__/$PG_PORT}"
REMOTE_SCRIPT="${REMOTE_SCRIPT//__DB_NAME__/$DB_NAME}"
REMOTE_SCRIPT="${REMOTE_SCRIPT//__DB_USER__/$DB_USER}"
REMOTE_SCRIPT="${REMOTE_SCRIPT//__DB_PASSWORD__/$ESCAPED_PASSWORD}"

# ── Execute on EC2 via SSM RunCommand ─────────────────────────────────────────

echo "🔗 Sending bootstrap commands to ${INSTANCE_ID} via SSM..."
echo ""

COMMAND_ID=$(aws ssm send-command \
    --instance-ids "$INSTANCE_ID" \
    --region "$REGION" \
    --document-name "AWS-RunShellScript" \
    --parameters "{\"commands\":[$(echo "$REMOTE_SCRIPT" | jq -Rs .)]}" \
    --timeout-seconds 120 \
    --comment "Cervantiq database bootstrap for ${ENV}" \
    --query "Command.CommandId" \
    --output text)

echo "   Command ID: ${COMMAND_ID}"
echo "   Waiting for completion..."
echo ""

# Poll for completion
MAX_WAIT=120
ELAPSED=0
while [[ $ELAPSED -lt $MAX_WAIT ]]; do
    STATUS=$(aws ssm get-command-invocation \
        --command-id "$COMMAND_ID" \
        --instance-id "$INSTANCE_ID" \
        --region "$REGION" \
        --query "Status" \
        --output text 2>/dev/null || echo "Pending")

    case "$STATUS" in
        Success)
            echo "✅ Remote commands completed successfully."
            echo ""

            # Print remote output
            aws ssm get-command-invocation \
                --command-id "$COMMAND_ID" \
                --instance-id "$INSTANCE_ID" \
                --region "$REGION" \
                --query "StandardOutputContent" \
                --output text
            echo ""
            break
            ;;
        Failed|TimedOut|Cancelled)
            echo "❌ Remote command ${STATUS}."
            echo ""
            echo "── stdout ──"
            aws ssm get-command-invocation \
                --command-id "$COMMAND_ID" \
                --instance-id "$INSTANCE_ID" \
                --region "$REGION" \
                --query "StandardOutputContent" \
                --output text 2>/dev/null || true
            echo ""
            echo "── stderr ──"
            aws ssm get-command-invocation \
                --command-id "$COMMAND_ID" \
                --instance-id "$INSTANCE_ID" \
                --region "$REGION" \
                --query "StandardErrorContent" \
                --output text 2>/dev/null || true
            exit 1
            ;;
        *)
            sleep 5
            ELAPSED=$((ELAPSED + 5))
            ;;
    esac
done

if [[ $ELAPSED -ge $MAX_WAIT ]]; then
    echo "❌ Timed out waiting for remote command to complete."
    echo "   Check SSM command history: aws ssm list-command-invocations --command-id ${COMMAND_ID}"
    exit 1
fi

# ── Store DATABASE_URL in SSM Parameter Store ─────────────────────────────────

echo "🔐 Storing DATABASE_URL in SSM Parameter Store..."
echo "   Path: ${SSM_PARAM_PATH}"

# put-parameter with --overwrite; --tags only works on create, so we attempt
# with tags first and fall back to without (update case).
if ! aws ssm put-parameter \
    --name "$SSM_PARAM_PATH" \
    --type "SecureString" \
    --value "$DATABASE_URL" \
    --region "$REGION" \
    --description "Database connection URL for ${APP} ${ENV} environment" \
    --tags "Key=Environment,Value=${ENV}" "Key=Project,Value=${APP}" \
    2>/dev/null; then

    aws ssm put-parameter \
        --name "$SSM_PARAM_PATH" \
        --type "SecureString" \
        --value "$DATABASE_URL" \
        --region "$REGION" \
        --overwrite \
        --description "Database connection URL for ${APP} ${ENV} environment"
fi

echo "✅ Parameter stored."
echo ""

# ── Summary ───────────────────────────────────────────────────────────────────

echo "═══════════════════════════════════════════════════════════════════════"
echo "  ✅ Database bootstrap complete"
echo "═══════════════════════════════════════════════════════════════════════"
echo ""
echo "  Environment : ${ENV}"
echo "  Database    : ${DB_NAME}"
echo "  User        : ${DB_USER}"
echo "  Endpoint    : ${PG_ENDPOINT}:${PG_PORT}"
echo "  SSM param   : ${SSM_PARAM_PATH}"
echo ""
echo "  Retrieve the connection URL:"
echo "    aws ssm get-parameter --name ${SSM_PARAM_PATH} --with-decryption --query Parameter.Value --output text --region ${REGION}"
echo ""
echo "  Next steps:"
echo "    1. Set up SSM port-forwarding to run migrations locally:"
echo "       aws ssm start-session --target ${INSTANCE_ID} --region ${REGION} \\"
echo "         --document-name AWS-StartPortForwardingSessionToRemoteHost \\"
echo "         --parameters '{\"host\":[\"${PG_ENDPOINT}\"],\"portNumber\":[\"${PG_PORT}\"],\"localPortNumber\":[\"15432\"]}'"
echo ""
echo "    2. Run migrations (in another terminal):"
echo "       DATABASE_URL=postgres://${DB_USER}:<password>@localhost:15432/${DB_NAME} sqlx migrate run"
echo ""
echo "    3. Bootstrap seed data:"
echo "       DATABASE_URL=postgres://${DB_USER}:<password>@localhost:15432/${DB_NAME} ./bootstrap.sh"
echo ""
