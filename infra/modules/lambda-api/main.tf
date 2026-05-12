# ─────────────────────────────────────────────────────────────────────────────
# lambda-api — Backend Lambda function for the Cervantiq dental system.
#
# Single Lambda serving all routes:
#   - POST /graphql                     (all domain resolvers including auth)
#   - GET  /graphql                     (GraphQL Playground, when introspection is enabled)
#   - GET  /health                      (health check)
#   - POST /auth/logout                 (cookie session clear)
#
# Patient asset cookies (POST /auth/patient-assets-cookies) are served by
# a dedicated non-VPC Lambda (lambda-patient-assets module).
#
# Code deployment:
#   Terraform manages the function configuration. Code updates are handled
#   by `deploy.sh <env>` (cargo lambda build + aws lambda
#   update-function-code). The dummy zip below is only used on initial
#   creation — the deploy script overwrites it immediately after.
#
# Memory:
#   Default 512 MB. Provides adequate CPU for Argon2id password hashing
#   during login (Lambda scales CPU proportionally to memory). Also handles
#   GraphQL queries/mutations with sqlx connection pooling.
#
# HIPAA:
#   - Handles PHI (patient records, medical history, dental charts)
#   - Logs must not contain PHI (enforced in application code)
#   - All PHI reads are audit-logged (enforced in application code)
#   - Authorization enforced per-resolver (require_auth_checked)
# ─────────────────────────────────────────────────────────────────────────────

locals {
  function_name = "${var.app_name}-api-${var.environment}"
}

# ── Dummy zip for initial creation ────────────────────────────────────────────
# Replaced immediately by deploy.sh <env> api.

data "archive_file" "dummy" {
  type        = "zip"
  output_path = "${path.module}/.dummy-lambda.zip"

  source {
    content  = "placeholder — replaced by deploy.sh"
    filename = "bootstrap"
  }
}

# ── Lambda function ───────────────────────────────────────────────────────────

resource "aws_lambda_function" "api" {
  function_name = local.function_name
  role          = var.iam_role_arn
  handler       = "bootstrap"
  runtime       = "provided.al2023"
  architectures = ["arm64"]
  memory_size   = var.memory_size
  timeout       = var.timeout

  filename         = data.archive_file.dummy.output_path
  source_code_hash = data.archive_file.dummy.output_base64sha256

  vpc_config {
    subnet_ids         = var.subnet_ids
    security_group_ids = var.security_group_ids
  }

  # Reassign ENIs to the default SG before destruction so the custom SG
  # can be deleted immediately without waiting for ENI cleanup (~5-20 min).
  replace_security_groups_on_destroy = true
  replacement_security_group_ids     = var.replacement_security_group_ids

  environment {
    variables = {
      LOG_LEVEL = var.log_level
    }
  }

  tags = merge(var.tags, {
    Name        = local.function_name
    Environment = var.environment
    Purpose     = "api-lambda"
  })

  # Code is deployed by deploy.sh — Terraform should not revert it.
  # Config changes (env vars, memory, timeout, tags) are still applied.
  lifecycle {
    ignore_changes = [
      filename,
      source_code_hash,
      # deploy.sh manages the full environment block (DATABASE_URL, JWT_SECRET, etc.)
      # Terraform only sets LOG_LEVEL on initial creation.
      environment,
    ]
  }
}
