#!/usr/bin/env bash
# -----------------------------------------------------------------------------
# GC Dental System — Terraform Wrapper
# -----------------------------------------------------------------------------
# Thin wrapper for common Terraform commands. Does not hide Terraform output,
# default to any environment, auto-apply plans, create backend resources, or
# bypass approval requirements.
#
# Run from the infra/ directory:
#   ./tf.sh <command> <stack> [extra args...]
#
# Commands:
#   init, fmt, validate, plan, apply, destroy, output
#
# Stacks:
#   dev, uat, internal, prod → envs/<env>/
#   global/route53                         → global/route53/

#
# Examples:
#   ./tf.sh init dev
#   ./tf.sh plan dev
#   ./tf.sh apply internal
#   ./tf.sh plan prod
#   ./tf.sh plan global/route53

#   ./tf.sh plan dev -target=module.mailer_role
# -----------------------------------------------------------------------------
set -euo pipefail

ALLOWED_STACKS="dev|uat|internal|prod|global/route53"
ALLOWED_COMMANDS="init|fmt|validate|plan|apply|destroy|output"

# --- Validate arguments ------------------------------------------------------

if [[ $# -lt 2 ]]; then
  echo "Usage: ./tf.sh <command> <stack> [extra args...]" >&2
  echo "  Commands: init, fmt, validate, plan, apply, destroy, output" >&2
  echo "  Stacks:   dev, uat, internal, prod, global/route53" >&2
  exit 1
fi

COMMAND="$1"
STACK="$2"

if [[ ! "$COMMAND" =~ ^(${ALLOWED_COMMANDS})$ ]]; then
  echo "ERROR: Invalid command '$COMMAND'. Allowed: init, fmt, validate, plan, apply, destroy, output" >&2
  exit 1
fi

if [[ ! "$STACK" =~ ^(${ALLOWED_STACKS})$ ]]; then
  echo "ERROR: Invalid stack '$STACK'. Allowed: dev, uat, internal, prod, global/route53, global/tfstate-backend" >&2
  exit 1
fi

# --- Resolve stack directory --------------------------------------------------

case "$STACK" in
  global/*)
    TF_DIR="${STACK}"
    ;;
  *)
    TF_DIR="envs/${STACK}"
    ;;
esac

if [[ ! -d "$TF_DIR" ]]; then
  echo "ERROR: Terraform directory not found: ${TF_DIR}/" >&2
  exit 1
fi

# --- Execute Terraform command ------------------------------------------------

shift 2

case "$COMMAND" in
  init)
    if [[ -f "${TF_DIR}/backend.hcl" ]]; then
      terraform -chdir="$TF_DIR" init -backend-config=backend.hcl "$@"
    else
      terraform -chdir="$TF_DIR" init "$@"
    fi
    ;;

  plan)
    terraform -chdir="$TF_DIR" plan -out=tfplan "$@"
    ;;

  apply)
    if [[ ! -f "${TF_DIR}/tfplan" ]]; then
      echo "ERROR: No tfplan file found in ${TF_DIR}/. Run 'plan' first." >&2
      exit 1
    fi

    if [[ "$STACK" == "internal" || "$STACK" == "prod" ]]; then
      echo "⚠️  You are about to apply changes to $(echo "$STACK" | tr '[:lower:]' '[:upper:]')."
      read -rp "Type 'yes' to confirm: " CONFIRM
      if [[ "$CONFIRM" != "yes" ]]; then
        echo "Aborted." >&2
        exit 1
      fi
    fi

    terraform -chdir="$TF_DIR" apply tfplan
    ;;

  destroy)
    if [[ "$STACK" == "internal" || "$STACK" == "prod" ]]; then
      echo "⚠️  You are about to DESTROY resources in $(echo "$STACK" | tr '[:lower:]' '[:upper:]')."
      read -rp "Type 'yes' to confirm: " CONFIRM
      if [[ "$CONFIRM" != "yes" ]]; then
        echo "Aborted." >&2
        exit 1
      fi
    fi

    terraform -chdir="$TF_DIR" destroy "$@"
    ;;

  *)
    terraform -chdir="$TF_DIR" "$COMMAND" "$@"
    ;;
esac
