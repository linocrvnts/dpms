# ─────────────────────────────────────────────────────────────────────────────
# lambda-auth — Auth Lambda function for the Cervantiq backend.
#
# Handles authentication routes:
#   - POST /auth/logout              (cookie mode session clear)
#   - POST /auth/patient-assets-cookies (CloudFront signed cookies)
#   - POST /graphql                  (auth-related resolvers only via LAMBDA_MODE)
#
# The same bootstrap binary is used for both the API and Auth Lambdas.
# LAMBDA_MODE=auth tells the handler to serve auth routes and reject
# GraphQL/playground requests.
#
# Code deployment:
#   Terraform manages the function configuration. Code updates are handled
#   by `deploy.sh auth` (cargo lambda build + aws lambda update-function-code).
#   The dummy zip below is only used on initial creation — the deploy script
#   overwrites it immediately after.
#
# Memory:
#   Default 512 MB. Argon2id password hashing (m=4096 KiB, t=3, p=1) is the
#   primary memory consumer. 512 MB provides comfortable headroom for the
#   runtime + hashing + DB pool.
#
# HIPAA:
#   - Handles authentication credentials — logs must not contain passwords
#   - Rate limiting on login/invite/reset (enforced in application code)
#   - Audit logging for all auth events (enforced in application code)
# ─────────────────────────────────────────────────────────────────────────────

locals {
  function_name = "${var.app_name}-auth-${var.environment}"
}

# ── Dummy zip for initial creation ────────────────────────────────────────────
# Replaced immediately by deploy.sh auth.

data "archive_file" "dummy" {
  type        = "zip"
  output_path = "${path.module}/.dummy-lambda.zip"

  source {
    content  = "placeholder — replaced by deploy.sh auth"
    filename = "bootstrap"
  }
}

# ── Lambda function ───────────────────────────────────────────────────────────

resource "aws_lambda_function" "auth" {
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

  environment {
    variables = {
      LAMBDA_MODE = "auth"
      LOG_LEVEL   = var.log_level
    }
  }

  tags = merge(var.tags, {
    Name        = local.function_name
    Environment = var.environment
    Purpose     = "auth-lambda"
  })

  # Code is deployed by deploy.sh — Terraform should not revert it.
  # Config changes (env vars, memory, timeout, tags) are still applied.
  lifecycle {
    ignore_changes = [
      filename,
      source_code_hash,
      # deploy.sh manages the full environment block (DATABASE_URL, JWT_SECRET, etc.)
      # Terraform only sets LAMBDA_MODE and LOG_LEVEL on initial creation.
      environment,
    ]
  }
}
