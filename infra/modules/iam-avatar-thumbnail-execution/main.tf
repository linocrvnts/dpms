# ─────────────────────────────────────────────────────────────────────────────
# iam-avatar-thumbnail-execution — Least-privilege IAM role for the avatar
# thumbnail Lambda.
#
# Permissions:
#   - CloudWatch Logs: create log group/stream, put log events (scoped)
#   - S3 GetObject:    read originals from avatars/*/original/* and
#                      patient-avatars/*/original/*
#   - S3 PutObject:    write thumbnails to avatars/*/thumbnails/* and
#                      patient-avatars/*/thumbnails/*
#
# Security Hub alignment:
#   - IAM.1: No wildcard resources — all S3 paths are prefix-scoped
#   - IAM.21: No inline policies with wildcards
#   - Separate statements per bucket to maintain access boundary clarity
#
# HIPAA:
#   - Patient avatar thumbnails remain in the PatientFiles bucket (PHI)
#   - Staff avatar thumbnails remain in the PublicAssets bucket (non-PHI)
#   - No cross-bucket write access
#   - Lambda logs must not contain PHI (enforced in application code)
# ─────────────────────────────────────────────────────────────────────────────

locals {
  role_name   = "${var.app_name}-avatar-thumbnail-execution-role-${var.environment}"
  policy_name = "${var.app_name}-avatar-thumbnail-execution-policy-${var.environment}"
  lambda_name = "${var.app_name}-avatar-thumbnail-${var.environment}"
  log_group   = "/aws/lambda/${local.lambda_name}"
  account_id  = data.aws_caller_identity.current.account_id
}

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

resource "aws_iam_role" "thumbnail" {
  name               = local.role_name
  assume_role_policy = data.aws_iam_policy_document.assume_role.json

  tags = merge(var.tags, {
    Name        = local.role_name
    Environment = var.environment
    Purpose     = "avatar-thumbnail-lambda-execution"
  })
}

# ── Permission policy ─────────────────────────────────────────────────────────

data "aws_iam_policy_document" "thumbnail" {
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

  # S3 GetObject — read originals from PublicAssets (staff avatars)
  statement {
    sid    = "S3ReadStaffAvatarOriginals"
    effect = "Allow"
    actions = [
      "s3:GetObject",
    ]
    resources = [
      "${var.public_assets_bucket_arn}/avatars/*/original/*",
    ]
  }

  # S3 PutObject — write thumbnails to PublicAssets (staff avatars)
  statement {
    sid    = "S3WriteStaffAvatarThumbnails"
    effect = "Allow"
    actions = [
      "s3:PutObject",
    ]
    resources = [
      "${var.public_assets_bucket_arn}/avatars/*/thumbnails/*",
    ]
  }

  # S3 GetObject — read originals from PatientFiles (patient avatars)
  statement {
    sid    = "S3ReadPatientAvatarOriginals"
    effect = "Allow"
    actions = [
      "s3:GetObject",
    ]
    resources = [
      "${var.patient_files_bucket_arn}/patient-avatars/*/original/*",
    ]
  }

  # S3 PutObject — write thumbnails to PatientFiles (patient avatars)
  statement {
    sid    = "S3WritePatientAvatarThumbnails"
    effect = "Allow"
    actions = [
      "s3:PutObject",
    ]
    resources = [
      "${var.patient_files_bucket_arn}/patient-avatars/*/thumbnails/*",
    ]
  }
}

resource "aws_iam_role_policy" "thumbnail" {
  name   = local.policy_name
  role   = aws_iam_role.thumbnail.id
  policy = data.aws_iam_policy_document.thumbnail.json
}
