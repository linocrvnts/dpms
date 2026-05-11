# ─────────────────────────────────────────────────────────────────────────────
# iam-retention-execution — Least-privilege IAM role for the Cervantiq
# data retention enforcement Lambda.
#
# Permissions:
#   - CloudWatch Logs: create log group/stream, put log events
#   - VPC: ENI management (required for RDS access inside VPC)
#   - SQS: send to DLQ
#
# NOTE: Database access is via DATABASE_URL (username/password in the
# connection string). No IAM-based RDS auth is used. The Lambda needs
# VPC access (ENI permissions) to reach the RDS instance.
#
# DPA (RA 10173):
#   - This Lambda enforces data retention periods
#   - No S3 access needed (operates on database only)
#   - Audit trail written to the same database
# ─────────────────────────────────────────────────────────────────────────────

locals {
  role_name   = "${var.app_name}-retention-execution-role-${var.environment}"
  policy_name = "${var.app_name}-retention-execution-policy-${var.environment}"
  lambda_name = "${var.app_name}-retention-${var.environment}"
  log_group   = "/aws/lambda/${local.lambda_name}"
  account_id  = data.aws_caller_identity.current.account_id
}

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# ── Trust policy ──────────────────────────────────────────────────────────────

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

resource "aws_iam_role" "retention" {
  name               = local.role_name
  assume_role_policy = data.aws_iam_policy_document.assume_role.json

  tags = merge(var.tags, {
    Name        = local.role_name
    Environment = var.environment
    Purpose     = "retention-lambda-execution"
  })
}

# ── Permission policy ─────────────────────────────────────────────────────────

data "aws_iam_policy_document" "retention" {
  # CloudWatch Logs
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

  # VPC — ENI management for Lambda inside VPC
  statement {
    sid    = "VPCNetworkInterface"
    effect = "Allow"
    actions = [
      "ec2:CreateNetworkInterface",
      "ec2:DescribeNetworkInterfaces",
      "ec2:DeleteNetworkInterface",
      "ec2:AssignPrivateIpAddresses",
      "ec2:UnassignPrivateIpAddresses",
    ]
    resources = ["*"]
  }

  # SQS — send to DLQ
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

resource "aws_iam_role_policy" "retention" {
  name   = local.policy_name
  role   = aws_iam_role.retention.id
  policy = data.aws_iam_policy_document.retention.json
}
