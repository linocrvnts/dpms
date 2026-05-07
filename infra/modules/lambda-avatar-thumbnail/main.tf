# ─────────────────────────────────────────────────────────────────────────────
# lambda-avatar-thumbnail — Avatar thumbnail generator Lambda with dual S3
# triggers.
#
# Architecture:
#   S3 (avatars/*/original/*) ──┐
#                               ├──→ Thumbnail Lambda → S3 (*/thumbnails/*_128.ext)
#   S3 (patient-avatars/*/original/*) ┘
#
# One Lambda, two S3 event triggers:
#   1. PublicAssets bucket — staff avatars (avatars/ prefix)
#   2. PatientFiles bucket — patient avatars (patient-avatars/ prefix)
#
# Recursive trigger prevention:
#   - S3 filter_prefix targets only the avatar prefixes
#   - Lambda code skips any key containing /thumbnails/
#   - Lambda code only processes keys containing /original/
#   - Thumbnails are written to /thumbnails/ (never /original/)
#
# Security Hub alignment:
#   - Lambda.1: Function has a dedicated execution role (least privilege)
#   - Lambda.2: Runtime is supported (nodejs22.x)
#   - Lambda.5: No VPC needed (S3 access via public endpoint)
#   - CloudWatch log group has retention policy (not indefinite)
#   - Lambda permissions scoped to specific bucket ARNs + account
#
# HIPAA:
#   - Patient thumbnails stay in PatientFiles bucket (PHI boundary preserved)
#   - Staff thumbnails stay in PublicAssets bucket (non-PHI)
#   - Lambda logs must not contain patient-identifiable S3 keys
#   - Lambda code logs bucket name + prefix only, not full key paths
# ─────────────────────────────────────────────────────────────────────────────

locals {
  function_name = "${var.app_name}-avatar-thumbnail-${var.environment}"
}

data "aws_caller_identity" "current" {}

# ── CloudWatch Log Group (Security Hub — explicit retention) ──────────────────

resource "aws_cloudwatch_log_group" "thumbnail" {
  name              = "/aws/lambda/${local.function_name}"
  retention_in_days = var.log_retention_days

  tags = merge(var.tags, {
    Name        = "/aws/lambda/${local.function_name}"
    Environment = var.environment
    Purpose     = "avatar-thumbnail-lambda-logs"
  })
}

# ── Lambda function ───────────────────────────────────────────────────────────
#
# The function code is built by the deploy script at:
#   infra/functions/avatar-thumbnail-generator/build.sh
#
# It produces dist/function.zip which Terraform references below.
# When the zip content changes, source_code_hash changes, and
# `terraform apply` pushes the new code to Lambda.
#
# First-time setup:
#   cd infra/functions/avatar-thumbnail-generator && ./build.sh
#   terraform -chdir=infra/envs/<env> apply

resource "aws_lambda_function" "thumbnail" {
  function_name = local.function_name
  role          = var.iam_role_arn
  handler       = "index.handler"
  runtime       = "nodejs22.x"
  architectures = ["arm64"]
  memory_size   = var.memory_size
  timeout       = var.timeout

  filename         = var.function_zip_path
  source_code_hash = filebase64sha256(var.function_zip_path)

  environment {
    variables = {
      THUMBNAIL_SIZE = tostring(var.thumbnail_size)
      LOG_LEVEL      = var.log_level
    }
  }

  tags = merge(var.tags, {
    Name        = local.function_name
    Environment = var.environment
    Purpose     = "avatar-thumbnail-generator"
  })

  depends_on = [aws_cloudwatch_log_group.thumbnail]
}

# ── Lambda permissions — allow both S3 buckets to invoke ──────────────────────

resource "aws_lambda_permission" "allow_public_assets" {
  statement_id   = "AllowS3InvokePublicAssets"
  action         = "lambda:InvokeFunction"
  function_name  = aws_lambda_function.thumbnail.function_name
  principal      = "s3.amazonaws.com"
  source_arn     = var.public_assets_bucket_arn
  source_account = data.aws_caller_identity.current.account_id
}

resource "aws_lambda_permission" "allow_patient_files" {
  statement_id   = "AllowS3InvokePatientFiles"
  action         = "lambda:InvokeFunction"
  function_name  = aws_lambda_function.thumbnail.function_name
  principal      = "s3.amazonaws.com"
  source_arn     = var.patient_files_bucket_arn
  source_account = data.aws_caller_identity.current.account_id
}

# ── S3 event triggers ────────────────────────────────────────────────────────

resource "aws_s3_bucket_notification" "public_assets_trigger" {
  bucket = var.public_assets_bucket_id

  lambda_function {
    lambda_function_arn = aws_lambda_function.thumbnail.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = "avatars/"
    filter_suffix       = ".jpg"
  }

  lambda_function {
    lambda_function_arn = aws_lambda_function.thumbnail.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = "avatars/"
    filter_suffix       = ".png"
  }

  lambda_function {
    lambda_function_arn = aws_lambda_function.thumbnail.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = "avatars/"
    filter_suffix       = ".webp"
  }

  depends_on = [aws_lambda_permission.allow_public_assets]
}

resource "aws_s3_bucket_notification" "patient_files_trigger" {
  bucket = var.patient_files_bucket_id

  lambda_function {
    lambda_function_arn = aws_lambda_function.thumbnail.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = "patient-avatars/"
    filter_suffix       = ".jpg"
  }

  lambda_function {
    lambda_function_arn = aws_lambda_function.thumbnail.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = "patient-avatars/"
    filter_suffix       = ".png"
  }

  lambda_function {
    lambda_function_arn = aws_lambda_function.thumbnail.arn
    events              = ["s3:ObjectCreated:*"]
    filter_prefix       = "patient-avatars/"
    filter_suffix       = ".webp"
  }

  depends_on = [aws_lambda_permission.allow_patient_files]
}
