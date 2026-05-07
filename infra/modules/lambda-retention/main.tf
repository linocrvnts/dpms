# ─────────────────────────────────────────────────────────────────────────────
# lambda-retention — Data retention enforcement Lambda function,
# EventBridge schedule trigger, and dead-letter queue.
#
# Architecture:
#   EventBridge Schedule (daily) → Retention Lambda → PostgreSQL
#                                               ↘ (on failure) → SQS DLQ
#
# This module manages:
#   - The Lambda function resource (config, env vars, runtime, VPC)
#   - SQS dead-letter queue for failed async invocations
#   - EventBridge schedule rule (daily at 2 AM UTC)
#   - EventBridge target + Lambda permission
#
# Code deployment:
#   Terraform manages the function configuration. Code updates are handled
#   separately by `deploy-retention.sh` (cargo lambda build + aws lambda
#   update-function-code). The dummy zip below is only used on initial
#   creation — the deploy script overwrites it immediately after.
#
# DPA (RA 10173):
#   - Enforces data retention periods defined in processing_purposes
#   - Runs in dry-run mode by default (set DRY_RUN=false for live enforcement)
#   - All actions are audit-logged in the database
#   - Job reports stored in retention_job_runs table
# ─────────────────────────────────────────────────────────────────────────────

locals {
  function_name = "${var.app_name}-retention-${var.environment}"
}

data "aws_region" "current" {}
data "aws_caller_identity" "current" {}

# ── Dead-letter queue (Security Hub Lambda.6) ─────────────────────────────────

resource "aws_sqs_queue" "dlq" {
  name                      = "${local.function_name}-dlq"
  message_retention_seconds = var.dlq_retention_seconds
  sqs_managed_sse_enabled   = true

  tags = merge(var.tags, {
    Name        = "${local.function_name}-dlq"
    Environment = var.environment
    Purpose     = "retention-dlq"
  })
}

# ── Lambda function ───────────────────────────────────────────────────────────

data "archive_file" "dummy" {
  type        = "zip"
  output_path = "${path.module}/.dummy-lambda.zip"

  source {
    content  = "placeholder — replaced by deploy-retention.sh"
    filename = "bootstrap"
  }
}

resource "aws_lambda_function" "retention" {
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

  # VPC configuration — required to reach RDS
  vpc_config {
    subnet_ids         = var.subnet_ids
    security_group_ids = var.security_group_ids
  }

  environment {
    variables = {
      DATABASE_URL = var.database_url
      DRY_RUN      = var.dry_run ? "true" : "false"
      LOG_LEVEL    = var.log_level
    }
  }

  tags = merge(var.tags, {
    Name        = local.function_name
    Environment = var.environment
    Purpose     = "data-retention-enforcement"
  })

  lifecycle {
    ignore_changes = [
      filename,
      source_code_hash,
    ]
  }
}

# ── EventBridge Schedule ──────────────────────────────────────────────────────
# Runs daily at 2:00 AM UTC. Adjust schedule_expression to change frequency.

resource "aws_cloudwatch_event_rule" "schedule" {
  name                = "${local.function_name}-schedule"
  description         = "Triggers data retention enforcement daily at ${var.schedule_time_utc}"
  schedule_expression = var.schedule_expression

  tags = merge(var.tags, {
    Name        = "${local.function_name}-schedule"
    Environment = var.environment
  })
}

resource "aws_cloudwatch_event_target" "lambda" {
  rule = aws_cloudwatch_event_rule.schedule.name
  arn  = aws_lambda_function.retention.arn

  # Pass an empty JSON payload — the Lambda reads config from env vars
  input = jsonencode({
    source    = "aws.events"
    triggered = "EventBridge/Lambda"
  })
}

resource "aws_lambda_permission" "allow_eventbridge" {
  statement_id  = "AllowEventBridgeInvoke"
  action        = "lambda:InvokeFunction"
  function_name = aws_lambda_function.retention.function_name
  principal     = "events.amazonaws.com"
  source_arn    = aws_cloudwatch_event_rule.schedule.arn
}
