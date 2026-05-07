# ─────────────────────────────────────────────────────────────────────────────
# s3-frontend-app — Static hosting bucket for the Vue 3 SPA.
#
# Contents:
#   index.html, JS/CSS bundles, favicon, manifest — output of `npm run build`
#
# Access pattern:
#   - NOT publicly accessible via S3
#   - Served through CloudFront with Origin Access Control (OAC)
#   - Deployed via `aws s3 sync` from CI/CD or manually
#   - When CloudFront is enabled, set skip_bucket_policy = true
#     (CloudFront module manages the bucket policy)
#
# Security Hub alignment:
#   - S3.1/S3.2/S3.3: Block Public Access enabled          (all four settings)
#   - S3.4:           Default encryption — SSE-S3 (or SSE-KMS if key provided)
#   - S3.5:           TLS-only enforced via bucket policy
#   - S3.9:           Access logging when logging bucket provided
#   - S3.10/S3.14:    Versioning configurable (recommended for rollback)
#   - S3.13:          Lifecycle rule for noncurrent versions
#   - ACLs:           Disabled (BucketOwnerEnforced)
#
# HIPAA:
#   - This bucket contains NO PHI — only compiled frontend assets
#   - No patient data, no clinical content, no PII
# ─────────────────────────────────────────────────────────────────────────────

resource "aws_s3_bucket" "frontend" {
  bucket        = var.bucket_name
  force_destroy = var.force_destroy

  tags = merge(var.tags, {
    Name        = var.bucket_name
    Environment = var.environment
    Purpose     = "frontend-app"
    PHI         = "false"
  })
}

# ── Ownership controls — disable ACLs ────────────────────────────────────────

resource "aws_s3_bucket_ownership_controls" "frontend" {
  bucket = aws_s3_bucket.frontend.id

  rule {
    object_ownership = "BucketOwnerEnforced"
  }
}

# ── Versioning (supports rollback to previous deployments) ────────────────────

resource "aws_s3_bucket_versioning" "frontend" {
  bucket = aws_s3_bucket.frontend.id

  versioning_configuration {
    status = var.enable_versioning ? "Enabled" : "Suspended"
  }
}

# ── Encryption at rest ───────────────────────────────────────────────────────

resource "aws_s3_bucket_server_side_encryption_configuration" "frontend" {
  bucket = aws_s3_bucket.frontend.id

  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm     = var.kms_key_arn != "" ? "aws:kms" : "AES256"
      kms_master_key_id = var.kms_key_arn != "" ? var.kms_key_arn : null
    }
    bucket_key_enabled = var.kms_key_arn != "" ? true : false
  }
}

# ── Server access logging (Security Hub S3.9) ────────────────────────────────

resource "aws_s3_bucket_logging" "frontend" {
  count = var.access_logging_bucket != "" ? 1 : 0

  bucket        = aws_s3_bucket.frontend.id
  target_bucket = var.access_logging_bucket
  target_prefix = var.access_logging_prefix
}

# ── Block ALL public access (S3.1 / S3.2 / S3.3) ────────────────────────────
# Frontend is served via CloudFront OAC, not direct S3 access.

resource "aws_s3_bucket_public_access_block" "frontend" {
  bucket = aws_s3_bucket.frontend.id

  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

# ── Bucket policy — TLS-only (S3.5) ──────────────────────────────────────────
# Skipped when CloudFront module manages the bucket policy (skip_bucket_policy = true).

resource "aws_s3_bucket_policy" "frontend" {
  count      = var.skip_bucket_policy ? 0 : 1
  bucket     = aws_s3_bucket.frontend.id
  depends_on = [aws_s3_bucket_public_access_block.frontend]

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          aws_s3_bucket.frontend.arn,
          "${aws_s3_bucket.frontend.arn}/*",
        ]
        Condition = {
          Bool = {
            "aws:SecureTransport" = "false"
          }
        }
      }
    ]
  })
}

# ── Lifecycle — expire noncurrent versions (S3.13) ───────────────────────────

resource "aws_s3_bucket_lifecycle_configuration" "frontend" {
  count  = var.enable_versioning ? 1 : 0
  bucket = aws_s3_bucket.frontend.id

  rule {
    id     = "expire-noncurrent-versions"
    status = "Enabled"

    filter {}

    noncurrent_version_expiration {
      noncurrent_days = var.noncurrent_expiration_days
    }
  }
}
