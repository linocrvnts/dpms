# ─────────────────────────────────────────────────────────────────────────────
# s3-event-jobs — Purpose-driven module for the Cervantiq events bucket.
#
# Creates a single S3 bucket per environment for event-driven workflows:
#   mailer/jobs/      — pending email jobs (JSON)
#   mailer/failed/    — failed email jobs (moved for investigation)
#
# HIPAA compliance:
#   - SSE-KMS encryption at rest
#   - TLS-only access enforced via bucket policy
#   - All public access blocked
#   - Lifecycle rules auto-delete processed objects
#   - No PHI stored in this bucket (event payloads are operational metadata only)
# ─────────────────────────────────────────────────────────────────────────────

resource "aws_s3_bucket" "events" {
  bucket        = var.bucket_name
  force_destroy = var.force_destroy

  tags = merge(var.tags, {
    Name        = var.bucket_name
    Environment = var.environment
    Purpose     = "event-driven-jobs"
  })
}

# ── Versioning (disabled — jobs are ephemeral) ────────────────────────────────

resource "aws_s3_bucket_versioning" "events" {
  bucket = aws_s3_bucket.events.id

  versioning_configuration {
    status = "Suspended"
  }
}

# ── Encryption at rest (SSE-KMS) ──────────────────────────────────────────────

resource "aws_s3_bucket_server_side_encryption_configuration" "events" {
  bucket = aws_s3_bucket.events.id

  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm     = var.kms_key_arn != "" ? "aws:kms" : "AES256"
      kms_master_key_id = var.kms_key_arn != "" ? var.kms_key_arn : null
    }
    bucket_key_enabled = var.kms_key_arn != "" ? true : false
  }
}

# ── Server access logging (Security Hub S3.9) ─────────────────────────────────

resource "aws_s3_bucket_logging" "events" {
  count = var.access_logging_bucket != "" ? 1 : 0

  bucket        = aws_s3_bucket.events.id
  target_bucket = var.access_logging_bucket
  target_prefix = var.access_logging_prefix
}

# ── Block all public access ───────────────────────────────────────────────────

resource "aws_s3_bucket_public_access_block" "events" {
  bucket = aws_s3_bucket.events.id

  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

# ── Enforce TLS-only access ───────────────────────────────────────────────────

resource "aws_s3_bucket_policy" "enforce_tls" {
  bucket = aws_s3_bucket.events.id

  # Depends on public access block to avoid policy conflicts during creation
  depends_on = [aws_s3_bucket_public_access_block.events]

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          aws_s3_bucket.events.arn,
          "${aws_s3_bucket.events.arn}/*",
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

# ── Lifecycle rules ───────────────────────────────────────────────────────────
# Auto-delete processed/failed jobs after a short retention period.
# Jobs are ephemeral — the mailer Lambda deletes them after processing.
# This catches any that slip through (Lambda failure, etc.).

resource "aws_s3_bucket_lifecycle_configuration" "events" {
  bucket = aws_s3_bucket.events.id

  rule {
    id     = "expire-mailer-jobs"
    status = "Enabled"

    filter {
      prefix = "mailer/jobs/"
    }

    expiration {
      days = var.jobs_retention_days
    }
  }

  rule {
    id     = "expire-mailer-failed"
    status = "Enabled"

    filter {
      prefix = "mailer/failed/"
    }

    expiration {
      days = var.failed_retention_days
    }
  }
}
