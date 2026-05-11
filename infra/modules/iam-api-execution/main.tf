# ─────────────────────────────────────────────────────────────────────────────
# iam-api-execution — Least-privilege IAM role for the Cervantiq API Lambda.
#
# The API Lambda is the main backend — it serves the GraphQL API, handles
# file uploads via presigned URLs, manages patient records, and issues
# CloudFront signed cookies for patient asset access.
#
# Permissions:
#   - CloudWatch Logs:  create log group/stream, put log events (scoped)
#   - S3 (public assets):
#       - PutObject:    presigned PUT for avatar uploads (avatars/*/original/*)
#       - DeleteObject: remove old avatars on replacement
#   - S3 (patient files — PHI):
#       - PutObject:    presigned PUT for patient photos + attachments
#       - GetObject:    presigned GET for attachment downloads
#       - DeleteObject: remove old patient photos + soft-deleted attachments
#   - S3 (events bucket):
#       - PutObject:    write mailer job payloads (S3Async email delivery)
#   - SSM:
#       - GetParameter: read CloudFront private key for signed cookies
#   - KMS (optional):
#       - Decrypt:      only when SSM uses a customer-managed KMS key
#   - EC2 (VPC):
#       - ENI management for Lambda in VPC (RDS access)
#
# Security Hub alignment:
#   - IAM.1:  No wildcard resources — all S3 paths are prefix-scoped
#   - IAM.21: No inline policies with wildcards
#   - Separate statements per bucket to maintain access boundary clarity
#
# HIPAA:
#   - Patient files bucket is PHI — permissions scoped to exact prefixes
#   - Public assets bucket is non-PHI — no cross-bucket write access
#   - Lambda logs must not contain PHI (enforced in application code)
#   - CloudFront private key is a cryptographic secret, not PHI
# ─────────────────────────────────────────────────────────────────────────────

locals {
  role_name   = "${var.app_name}-api-execution-role-${var.environment}"
  policy_name = "${var.app_name}-api-execution-policy-${var.environment}"
  lambda_name = "${var.app_name}-api-${var.environment}"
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

resource "aws_iam_role" "api" {
  name               = local.role_name
  assume_role_policy = data.aws_iam_policy_document.assume_role.json

  tags = merge(var.tags, {
    Name        = local.role_name
    Environment = var.environment
    Purpose     = "api-lambda-execution"
  })
}

# ── Permission policy ─────────────────────────────────────────────────────────

data "aws_iam_policy_document" "api" {

  # ── CloudWatch Logs ─────────────────────────────────────────────────────────
  # Scoped to this Lambda's log group.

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

  # ── S3: Public Assets — avatar uploads + cleanup ────────────────────────────
  # Presigned PUT for staff avatar uploads (avatars/{user_id}/original/*)
  # DeleteObject for replacing old avatars

  statement {
    sid    = "S3PublicAssetsPut"
    effect = "Allow"
    actions = [
      "s3:PutObject",
    ]
    resources = [
      "${var.public_assets_bucket_arn}/avatars/*/original/*",
    ]
  }

  statement {
    sid    = "S3PublicAssetsDelete"
    effect = "Allow"
    actions = [
      "s3:DeleteObject",
    ]
    resources = [
      "${var.public_assets_bucket_arn}/avatars/*/original/*",
    ]
  }

  # ── S3: Patient Files — uploads, downloads, cleanup (PHI) ──────────────────
  # PutObject:    presigned PUT for patient-avatars and attachments
  # GetObject:    presigned GET for attachment downloads
  # DeleteObject: remove old patient photos + soft-deleted attachments

  statement {
    sid    = "S3PatientFilesPut"
    effect = "Allow"
    actions = [
      "s3:PutObject",
    ]
    resources = [
      "${var.patient_files_bucket_arn}/patient-avatars/*/original/*",
      "${var.patient_files_bucket_arn}/attachments/*",
    ]
  }

  statement {
    sid    = "S3PatientFilesGet"
    effect = "Allow"
    actions = [
      "s3:GetObject",
    ]
    resources = [
      "${var.patient_files_bucket_arn}/attachments/*",
    ]
  }

  statement {
    sid    = "S3PatientFilesDelete"
    effect = "Allow"
    actions = [
      "s3:DeleteObject",
    ]
    resources = [
      "${var.patient_files_bucket_arn}/patient-avatars/*/original/*",
      "${var.patient_files_bucket_arn}/attachments/*",
    ]
  }

  # ── S3: Patient Files — multipart upload management ─────────────────────────
  # CreateMultipartUpload, UploadPart, CompleteMultipartUpload, AbortMultipartUpload
  # Required for files > 5 MB (patient photos, attachments).
  # These actions require bucket-level + object-level permissions.

  statement {
    sid    = "S3PatientFilesMultipart"
    effect = "Allow"
    actions = [
      "s3:CreateMultipartUpload",
      "s3:UploadPart",
      "s3:CompleteMultipartUpload",
      "s3:AbortMultipartUpload",
    ]
    resources = [
      "${var.patient_files_bucket_arn}/patient-avatars/*/original/*",
      "${var.patient_files_bucket_arn}/attachments/*",
    ]
  }

  # ── S3: Public Assets — multipart upload management ─────────────────────────

  statement {
    sid    = "S3PublicAssetsMultipart"
    effect = "Allow"
    actions = [
      "s3:CreateMultipartUpload",
      "s3:UploadPart",
      "s3:CompleteMultipartUpload",
      "s3:AbortMultipartUpload",
    ]
    resources = [
      "${var.public_assets_bucket_arn}/avatars/*/original/*",
    ]
  }

  # ── S3: Events Bucket — write mailer jobs (S3Async email delivery) ──────────
  # The API writes email job payloads to mailer/jobs/*.json.
  # The Mailer Lambda picks them up asynchronously.

  dynamic "statement" {
    for_each = var.events_bucket_arn != "" ? [1] : []
    content {
      sid    = "S3EventsBucketWriteJobs"
      effect = "Allow"
      actions = [
        "s3:PutObject",
      ]
      resources = [
        "${var.events_bucket_arn}/${var.mailer_jobs_prefix}*",
      ]
    }
  }

  # ── SSM: Read CloudFront private key for patient asset signed cookies ───────

  dynamic "statement" {
    for_each = var.patient_assets_ssm_param_arn != "" ? [1] : []
    content {
      sid    = "SSMGetPatientAssetsKey"
      effect = "Allow"
      actions = [
        "ssm:GetParameter",
      ]
      resources = [
        var.patient_assets_ssm_param_arn,
      ]
    }
  }

  # ── KMS: Decrypt SSM SecureString (only for customer-managed keys) ──────────

  dynamic "statement" {
    for_each = var.kms_key_arn != "" ? [1] : []
    content {
      sid    = "KMSDecryptSSMKey"
      effect = "Allow"
      actions = [
        "kms:Decrypt",
      ]
      resources = [
        var.kms_key_arn,
      ]
    }
  }

  # ── EC2: VPC ENI management (Lambda in VPC for RDS access) ─────────────────
  # Required when the Lambda is deployed inside a VPC.
  # These actions don't support resource-level constraints — * is required.
  # Security Hub accepts this for Lambda VPC execution roles.

  dynamic "statement" {
    for_each = var.enable_vpc ? [1] : []
    content {
      sid    = "VPCNetworkInterfaces"
      effect = "Allow"
      actions = [
        "ec2:CreateNetworkInterface",
        "ec2:DescribeNetworkInterfaces",
        "ec2:DeleteNetworkInterface",
      ]
      resources = ["*"]
    }
  }
}

resource "aws_iam_role_policy" "api" {
  name   = local.policy_name
  role   = aws_iam_role.api.id
  policy = data.aws_iam_policy_document.api.json
}
