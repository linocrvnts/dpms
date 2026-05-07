# ─────────────────────────────────────────────────────────────────────────────
# lambda-patient-assets — CloudFront signed cookie issuer for patient assets.
#
# Standalone Node.js Lambda invoked via API Gateway:
#   POST /auth/patient-assets-cookies
#
# This Lambda runs OUTSIDE the VPC. It only needs:
#   - JWT validation (in-memory, HS256)
#   - SSM Parameter Store (AWS API — no VPC required)
#   - RSA-SHA1 signing (Node.js crypto)
#
# No database, no GraphQL, no S3 — completely independent of the Rust backend.
#
# Memory: 256 MB recommended (CPU scales with memory; RSA signing benefits).
# Timeout: 10s (SSM cold-start fetch is the slowest part).
# ─────────────────────────────────────────────────────────────────────────────

locals {
  function_name = "${var.app_name}-patient-assets-${var.environment}"
}

# ── SSM: Read JWT secret at apply time ────────────────────────────────────────

data "aws_ssm_parameter" "jwt_secret" {
  name            = var.jwt_secret_ssm_param
  with_decryption = true
}

# ── CloudWatch Log Group ──────────────────────────────────────────────────────

resource "aws_cloudwatch_log_group" "patient_assets" {
  name              = "/aws/lambda/${local.function_name}"
  retention_in_days = var.log_retention_days

  tags = merge(var.tags, {
    Name        = "/aws/lambda/${local.function_name}"
    Environment = var.environment
    Purpose     = "patient-assets-lambda-logs"
  })
}

# ── Lambda function (NO VPC) ─────────────────────────────────────────────────

resource "aws_lambda_function" "patient_assets" {
  function_name = local.function_name
  role          = var.iam_role_arn
  handler       = "index.handler"
  runtime       = "nodejs22.x"
  architectures = ["arm64"]
  memory_size   = var.memory_size
  timeout       = var.timeout

  filename         = var.function_zip_path
  source_code_hash = filebase64sha256(var.function_zip_path)

  # No vpc_config — runs outside the VPC intentionally.

  environment {
    variables = {
      JWT_SECRET                        = data.aws_ssm_parameter.jwt_secret.value
      PATIENT_ASSETS_DOMAIN             = var.patient_assets_domain
      PATIENT_ASSETS_KEY_PAIR_ID        = var.patient_assets_key_pair_id
      PATIENT_ASSETS_PRIVATE_KEY_PARAM  = var.patient_assets_private_key_param
      PATIENT_ASSETS_COOKIE_TTL_SECONDS = tostring(var.patient_assets_cookie_ttl_seconds)
      PATIENT_ASSETS_COOKIE_DOMAIN      = var.patient_assets_cookie_domain
      CORS_ORIGIN                       = var.cors_origin
      AUTH_COOKIE_MODE                  = var.auth_cookie_mode
      S3_REGION                         = var.s3_region
      LOG_LEVEL                         = var.log_level
    }
  }

  tags = merge(var.tags, {
    Name        = local.function_name
    Environment = var.environment
    Purpose     = "patient-assets-cookie-signer"
  })

  depends_on = [aws_cloudwatch_log_group.patient_assets]
}
