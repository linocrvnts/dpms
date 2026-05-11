# ─────────────────────────────────────────────────────────────────────────────
# S3 Terraform State Backend — Reusable Module
#
# Creates a hardened S3 bucket for Terraform remote state storage.
# One instance per AWS account. Called from per-account bootstrap stacks
# under global/tfstate-backend-<env>/.
#
# Security Hub S3 controls addressed:
#   S3.1 / S3.2 / S3.3  — Block Public Access (all four settings)
#   S3.4                 — Default encryption (SSE-KMS when key provided, else SSE-S3)
#   S3.5                 — TLS-only via bucket policy
#   S3.9                 — Access logging (optional, via variable)
#   S3.10 / S3.14        — Versioning enabled (state file recovery)
#   S3.13                — Lifecycle rule for noncurrent versions
# ─────────────────────────────────────────────────────────────────────────────

data "aws_caller_identity" "current" {}

locals {
  bucket_name = "${var.app_name}-terraform-state-${data.aws_caller_identity.current.account_id}"
}

# ─────────────────────────────────────────────────────────────────────────────
# S3 Bucket — Terraform state files
# ─────────────────────────────────────────────────────────────────────────────

resource "aws_s3_bucket" "tfstate" {
  bucket = local.bucket_name

  tags = merge(var.tags, {
    Name = local.bucket_name
  })
}

# ── Ownership controls — disable ACLs ────────────────────────────────────────

resource "aws_s3_bucket_ownership_controls" "tfstate" {
  bucket = aws_s3_bucket.tfstate.id

  rule {
    object_ownership = "BucketOwnerEnforced"
  }
}

# ── Versioning (required for state file recovery) ────────────────────────────

resource "aws_s3_bucket_versioning" "tfstate" {
  bucket = aws_s3_bucket.tfstate.id

  versioning_configuration {
    status = "Enabled"
  }
}

# ── Encryption at rest ───────────────────────────────────────────────────────

resource "aws_s3_bucket_server_side_encryption_configuration" "tfstate" {
  bucket = aws_s3_bucket.tfstate.id

  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm     = var.kms_key_arn != "" ? "aws:kms" : "AES256"
      kms_master_key_id = var.kms_key_arn != "" ? var.kms_key_arn : null
    }
    bucket_key_enabled = var.kms_key_arn != "" ? true : false
  }
}

# ── Block ALL public access (S3.1 / S3.2 / S3.3) ────────────────────────────

resource "aws_s3_bucket_public_access_block" "tfstate" {
  bucket = aws_s3_bucket.tfstate.id

  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

# ── Bucket policy — TLS-only + deny unencrypted uploads (S3.5) ───────────────

resource "aws_s3_bucket_policy" "tfstate" {
  bucket     = aws_s3_bucket.tfstate.id
  depends_on = [aws_s3_bucket_public_access_block.tfstate]

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          aws_s3_bucket.tfstate.arn,
          "${aws_s3_bucket.tfstate.arn}/*",
        ]
        Condition = {
          Bool = {
            "aws:SecureTransport" = "false"
          }
        }
      },
      {
        Sid       = "DenyUnencryptedPut"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:PutObject"
        Resource  = "${aws_s3_bucket.tfstate.arn}/*"
        Condition = {
          StringNotEquals = {
            "s3:x-amz-server-side-encryption" = var.kms_key_arn != "" ? "aws:kms" : "AES256"
          }
        }
      },
    ]
  })
}

# ── Server access logging (S3.9) ─────────────────────────────────────────────

resource "aws_s3_bucket_logging" "tfstate" {
  count = var.access_logging_bucket != "" ? 1 : 0

  bucket        = aws_s3_bucket.tfstate.id
  target_bucket = var.access_logging_bucket
  target_prefix = var.access_logging_prefix
}

# ── Lifecycle — expire noncurrent versions (S3.13) ───────────────────────────

resource "aws_s3_bucket_lifecycle_configuration" "tfstate" {
  bucket = aws_s3_bucket.tfstate.id

  rule {
    id     = "expire-noncurrent-versions"
    status = "Enabled"

    filter {}

    noncurrent_version_expiration {
      noncurrent_days = var.noncurrent_expiration_days
    }
  }
}
