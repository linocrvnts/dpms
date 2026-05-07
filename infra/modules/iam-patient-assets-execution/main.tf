# ─────────────────────────────────────────────────────────────────────────────
# iam-patient-assets-execution — Least-privilege IAM role for the patient
# assets Lambda.
#
# This Lambda only issues CloudFront signed cookies. It needs:
#   - CloudWatch Logs (logging)
#   - SSM GetParameter (read CloudFront private key)
#   - KMS Decrypt (optional, only for customer-managed SSM keys)
#
# No VPC, no S3, no SES, no RDS.
# ─────────────────────────────────────────────────────────────────────────────

locals {
  role_name   = "${var.app_name}-patient-assets-execution-role-${var.environment}"
  policy_name = "${var.app_name}-patient-assets-execution-policy-${var.environment}"
  lambda_name = "${var.app_name}-patient-assets-${var.environment}"
  log_group   = "/aws/lambda/${local.lambda_name}"
  account_id  = data.aws_caller_identity.current.account_id

  ssm_param_arns = compact([
    var.patient_assets_ssm_param_arn,
    var.jwt_secret_ssm_param_arn,
  ])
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

resource "aws_iam_role" "patient_assets" {
  name               = local.role_name
  assume_role_policy = data.aws_iam_policy_document.assume_role.json

  tags = merge(var.tags, {
    Name        = local.role_name
    Environment = var.environment
    Purpose     = "patient-assets-lambda-execution"
  })
}

# ── Permission policy ─────────────────────────────────────────────────────────

data "aws_iam_policy_document" "patient_assets" {

  # ── CloudWatch Logs ─────────────────────────────────────────────────────────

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

  # ── SSM: Read CloudFront private key and JWT secret ──────────────────────────

  dynamic "statement" {
    for_each = length(local.ssm_param_arns) > 0 ? [1] : []
    content {
      sid    = "SSMGetParameters"
      effect = "Allow"
      actions = [
        "ssm:GetParameter",
      ]
      resources = local.ssm_param_arns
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
}

resource "aws_iam_role_policy" "patient_assets" {
  name   = local.policy_name
  role   = aws_iam_role.patient_assets.id
  policy = data.aws_iam_policy_document.patient_assets.json
}
