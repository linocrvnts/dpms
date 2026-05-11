# ─────────────────────────────────────────────────────────────────────────────
# iam-email-dispatch-execution — Least-privilege IAM role for the Cervantiq
# email dispatch Lambda.
#
# Permissions:
#   - CloudWatch Logs: create log group/stream, put log events (scoped to function)
#   - S3 GetObject:    read pending jobs from mailer/jobs/*
#   - S3 PutObject:    write failed jobs to mailer/failed/*
#   - S3 DeleteObject: clean up processed/failed jobs from mailer/jobs/*
#   - S3 CopyObject:   move failed jobs (requires GetObject on source + PutObject on dest)
#   - SES SendEmail:   send invite emails (scoped to identity ARN when provided)
#
# HIPAA:
#   - No wildcard S3 permissions
#   - No cross-environment access (bucket name is environment-specific)
#   - S3 payloads contain no PHI (operational metadata only)
#   - Logs must not contain PHI (enforced in application code)
# ─────────────────────────────────────────────────────────────────────────────

locals {
  role_name   = "${var.app_name}-email-dispatch-execution-role-${var.environment}"
  policy_name = "${var.app_name}-email-dispatch-execution-policy-${var.environment}"
  bucket_name = var.events_bucket_name != "" ? var.events_bucket_name : "${var.app_name}-event-jobs-storage-${var.environment}"
  bucket_arn  = "arn:aws:s3:::${local.bucket_name}"
  lambda_name = "${var.app_name}-email-dispatch-${var.environment}"
  log_group   = "/aws/lambda/${local.lambda_name}"
  account_id  = data.aws_caller_identity.current.account_id
}

# ── Data sources ──────────────────────────────────────────────────────────────

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# ── Trust policy — only Lambda can assume this role ───────────────────────────

data "aws_iam_policy_document" "assume_role" {
  statement {
    effect  = "Allow"
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["lambda.amazonaws.com"]
    }
  }
}

# ── IAM Role ──────────────────────────────────────────────────────────────────

resource "aws_iam_role" "mailer" {
  name               = local.role_name
  assume_role_policy = data.aws_iam_policy_document.assume_role.json

  tags = merge(var.tags, {
    Name        = local.role_name
    Environment = var.environment
    Purpose     = "email-dispatch-lambda-execution"
  })
}

# ── Permission policy ─────────────────────────────────────────────────────────

data "aws_iam_policy_document" "mailer" {
  # CloudWatch Logs — scoped to this Lambda's log group
  statement {
    sid    = "CloudWatchLogs"
    effect = "Allow"
    actions = [
      "logs:CreateLogGroup",
      "logs:CreateLogStream",
      "logs:PutLogEvents",
    ]
    resources = [
      "arn:aws:logs:${data.aws_region.current.name}:${local.account_id}:log-group:${local.log_group}",
      "arn:aws:logs:${data.aws_region.current.name}:${local.account_id}:log-group:${local.log_group}:*",
    ]
  }

  # S3 — read pending jobs from mailer/jobs/*
  statement {
    sid    = "S3ReadJobs"
    effect = "Allow"
    actions = [
      "s3:GetObject",
    ]
    resources = [
      "${local.bucket_arn}/${var.jobs_prefix}*",
    ]
  }

  # S3 — delete processed jobs from mailer/jobs/*
  statement {
    sid    = "S3DeleteProcessedJobs"
    effect = "Allow"
    actions = [
      "s3:DeleteObject",
    ]
    resources = [
      "${local.bucket_arn}/${var.jobs_prefix}*",
    ]
  }

  # S3 — write failed jobs to mailer/failed/*
  statement {
    sid    = "S3WriteFailedJobs"
    effect = "Allow"
    actions = [
      "s3:PutObject",
    ]
    resources = [
      "${local.bucket_arn}/${var.failed_prefix}*",
    ]
  }

  # SES — send email
  # When ses_identity_arn is provided, permissions are scoped to that specific
  # verified identity (domain or email). When empty, Resource is "*" which
  # Security Hub flags as IAM.1 — provide the ARN in production to resolve.
  statement {
    sid    = "SESSendEmail"
    effect = "Allow"
    actions = [
      "ses:SendEmail",
      "ses:SendRawEmail",
    ]
    resources = var.ses_identity_arn != "" ? [var.ses_identity_arn] : ["*"]
  }

  # SQS — send failed invocations to the dead-letter queue
  # The DLQ ARN is constructed from the function name convention.
  # Lambda requires sqs:SendMessage to deliver failed async invocation records.
  statement {
    sid    = "SQSSendToDLQ"
    effect = "Allow"
    actions = [
      "sqs:SendMessage",
    ]
    resources = [
      "arn:aws:sqs:${data.aws_region.current.name}:${local.account_id}:${local.lambda_name}-dlq",
    ]
  }
}

resource "aws_iam_role_policy" "mailer" {
  name   = local.policy_name
  role   = aws_iam_role.mailer.id
  policy = data.aws_iam_policy_document.mailer.json
}
