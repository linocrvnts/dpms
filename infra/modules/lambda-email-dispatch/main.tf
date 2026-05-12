# ─────────────────────────────────────────────────────────────────────────────
# lambda-email-dispatch — Email dispatch Lambda function, S3 trigger,
# invoke permission, and dead-letter queue.
#
# Architecture:
#   Main Backend → S3 (mailer/jobs/*.json) → S3 Event → Email Dispatch Lambda → SES
#                                                    ↘ (on failure) → SQS DLQ
#
# This module manages:
#   - The Lambda function resource (config, env vars, runtime)
#   - SQS dead-letter queue for failed async invocations (Security Hub Lambda.6)
#   - S3 bucket notification (trigger on new objects in jobs prefix)
#   - Lambda permission allowing S3 to invoke the function
#
# Code deployment:
#   Terraform manages the function configuration. Code updates are handled
#   separately by `deploy-mailer.sh` (cargo lambda build + aws lambda
#   update-function-code). The dummy zip below is only used on initial
#   creation — the deploy script overwrites it immediately after.
#
# HIPAA:
#   - Email job payloads contain NO PHI
#   - Logs must not contain PHI (enforced in application code)
#   - S3 trigger is scoped to mailer/jobs/*.json only
#   - DLQ messages contain invocation metadata, not PHI
# ─────────────────────────────────────────────────────────────────────────────

locals {
  function_name = "${var.app_name}-email-dispatch-${var.environment}"
  ses_region    = var.ses_region != "" ? var.ses_region : data.aws_region.current.name
}

data "aws_region" "current" {}

# ── Lambda function ───────────────────────────────────────────────────────────
#
# The `filename` and `source_code_hash` use a minimal dummy zip so Terraform
# can create the function on a fresh environment. The deploy script overwrites
# the code immediately after. On subsequent applies, Terraform ignores code
# changes (see lifecycle block) — only config/env var changes are applied.

# ── Dead-letter queue (Security Hub Lambda.6) ─────────────────────────────────
# Captures failed async invocations (S3 trigger) so they can be investigated
# or replayed. Messages are retained for 14 days by default.

resource "aws_sqs_queue" "dlq" {
  name                      = "${local.function_name}-dlq"
  message_retention_seconds = var.dlq_retention_seconds
  sqs_managed_sse_enabled   = true

  tags = merge(var.tags, {
    Name        = "${local.function_name}-dlq"
    Environment = var.environment
    Purpose     = "email-dispatch-dlq"
  })
}

data "archive_file" "dummy" {
  type        = "zip"
  output_path = "${path.module}/.dummy-lambda.zip"

  source {
    content  = "placeholder — replaced by deploy-mailer.sh"
    filename = "bootstrap"
  }
}

resource "aws_lambda_function" "mailer" {
  function_name = local.function_name
  role          = var.iam_role_arn
  handler       = "bootstrap"
  runtime       = "provided.al2023"
  architectures = ["arm64"]
  memory_size   = var.memory_size
  timeout       = var.timeout

  filename         = data.archive_file.dummy.output_path
  source_code_hash = data.archive_file.dummy.output_base64sha256

  dead_letter_config {
    target_arn = aws_sqs_queue.dlq.arn
  }

  environment {
    variables = {
      SES_FROM_EMAIL       = var.ses_from_email
      SES_FROM_NAME        = var.ses_from_name
      SES_REGION           = local.ses_region
      EVENTS_BUCKET        = var.events_bucket_id
      MAILER_JOBS_PREFIX   = var.jobs_prefix
      MAILER_FAILED_PREFIX = var.failed_prefix
      LOG_LEVEL            = var.log_level
    }
  }

  tags = merge(var.tags, {
    Name        = local.function_name
    Environment = var.environment
    Purpose     = "email-dispatch"
  })

  # Code is deployed by deploy-mailer.sh — Terraform should not revert it.
  # Config changes (env vars, memory, timeout, tags) are still applied.
  lifecycle {
    ignore_changes = [
      filename,
      source_code_hash,
    ]
  }
}

# ── S3 trigger ────────────────────────────────────────────────────────────────
#
# Invokes the Lambda when a new .json object is created under mailer/jobs/.

resource "aws_lambda_permission" "allow_s3" {
  statement_id   = "AllowS3Invoke"
  action         = "lambda:InvokeFunction"
  function_name  = aws_lambda_function.mailer.function_name
  principal      = "s3.amazonaws.com"
  source_arn     = var.events_bucket_arn
  source_account = data.aws_caller_identity.current.account_id
}

data "aws_caller_identity" "current" {}

resource "aws_s3_bucket_notification" "mailer_trigger" {
  bucket = var.events_bucket_id

  lambda_function {
    lambda_function_arn = aws_lambda_function.mailer.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = var.jobs_prefix
    filter_suffix       = ".json"
  }

  # The permission must exist before S3 can validate the notification target.
  depends_on = [aws_lambda_permission.allow_s3]
}
