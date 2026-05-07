# ─────────────────────────────────────────────────────────────────────────────
# s3-patient-records — PHI-sensitive patient files.
#
# Prefixes:
#   patient-pictures/   — patient profile photos
#   xrays/              — dental X-ray images
#   docs/               — clinical documents, consent forms
#
# Access pattern:
#   - NO direct public access — not even via unsigned CloudFront requests
#   - Backend generates short-lived presigned URLs for authorized writes
#   - Reads served via CloudFront with signed cookies (cloudfront-patient-assets module)
#   - When CloudFront is enabled, set skip_bucket_policy = true (CloudFront module manages policy)
#   - All access goes through backend authorization (role + audit check)
#
# Security Hub alignment:
#   - S3.1/S3.2/S3.3: Block Public Access enabled          (all four settings)
#   - S3.4:           Default encryption — SSE-KMS preferred for PHI
#   - S3.5:           TLS-only enforced via bucket policy
#   - S3.9:           Access logging when logging bucket provided
#   - S3.10/S3.14:    Versioning enabled by default (PHI recovery + audit)
#   - ACLs:           Disabled (BucketOwnerEnforced)
#
# HIPAA:
#   - This bucket contains PHI (patient photos, X-rays, documents)
#   - Access MUST go through backend authorization — never direct S3 URLs
#   - Use short-lived presigned URLs (15 min max) — never permanent URLs
#   - Do NOT store PHI in S3 object keys (use opaque UUIDs)
#   - Do NOT log presigned URLs or object keys containing patient info
#   - SSE-KMS encryption strongly recommended
#   - Versioning enabled for recovery and audit trail
# ─────────────────────────────────────────────────────────────────────────────

resource "aws_s3_bucket" "patient_files" {
  bucket        = var.bucket_name
  force_destroy = var.force_destroy

  tags = merge(var.tags, {
    Name        = var.bucket_name
    Environment = var.environment
    Purpose     = "patient-records"
    PHI         = "true"
    Compliance  = "HIPAA"
  })
}

# ── Ownership controls — disable ACLs ─────────────────────────────────────────

resource "aws_s3_bucket_ownership_controls" "patient_files" {
  bucket = aws_s3_bucket.patient_files.id

  rule {
    object_ownership = "BucketOwnerEnforced"
  }
}

# ── Versioning (enabled by default for PHI — supports recovery + audit) ───────

resource "aws_s3_bucket_versioning" "patient_files" {
  bucket = aws_s3_bucket.patient_files.id

  versioning_configuration {
    status = var.enable_versioning ? "Enabled" : "Suspended"
  }
}

# ── Encryption at rest — SSE-KMS preferred for PHI ────────────────────────────

resource "aws_s3_bucket_server_side_encryption_configuration" "patient_files" {
  bucket = aws_s3_bucket.patient_files.id

  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm     = var.kms_key_arn != "" ? "aws:kms" : "AES256"
      kms_master_key_id = var.kms_key_arn != "" ? var.kms_key_arn : null
    }
    bucket_key_enabled = var.kms_key_arn != "" ? true : false
  }
}

# ── Server access logging (Security Hub S3.9) ────────────────────────────────

resource "aws_s3_bucket_logging" "patient_files" {
  count = var.access_logging_bucket != "" ? 1 : 0

  bucket        = aws_s3_bucket.patient_files.id
  target_bucket = var.access_logging_bucket
  target_prefix = var.access_logging_prefix
}

# ── Block ALL public access ───────────────────────────────────────────────────
# PHI must never be publicly accessible. No CloudFront, no public URLs.

resource "aws_s3_bucket_public_access_block" "patient_files" {
  bucket = aws_s3_bucket.patient_files.id

  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

# ── Bucket policy — TLS-only, no public access ───────────────────────────────
# Access is exclusively via IAM roles (backend Lambda). No bucket-level grants.
# Skipped when CloudFront module manages the bucket policy (skip_bucket_policy = true).

resource "aws_s3_bucket_policy" "patient_files" {
  count      = var.skip_bucket_policy ? 0 : 1
  bucket     = aws_s3_bucket.patient_files.id
  depends_on = [aws_s3_bucket_public_access_block.patient_files]

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          aws_s3_bucket.patient_files.arn,
          "${aws_s3_bucket.patient_files.arn}/*",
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

# ── CORS — allow presigned PUT uploads from the frontend ──────────────────────

resource "aws_s3_bucket_cors_configuration" "patient_files" {
  count  = length(var.cors_allowed_origins) > 0 ? 1 : 0
  bucket = aws_s3_bucket.patient_files.id

  # Read access — presigned GET for viewing attachments
  cors_rule {
    allowed_origins = var.cors_allowed_origins
    allowed_methods = ["GET", "HEAD"]
    allowed_headers = ["*"]
    expose_headers  = ["ETag", "Content-Length", "Content-Type"]
    max_age_seconds = 3600
  }

  # Write access — presigned PUT uploads (attachments)
  cors_rule {
    allowed_origins = var.cors_allowed_origins
    allowed_methods = ["PUT"]
    allowed_headers = ["*"]
    expose_headers  = ["ETag"]
    max_age_seconds = 3600
  }
}

# ── Lifecycle — clean up noncurrent versions ──────────────────────────────────

resource "aws_s3_bucket_lifecycle_configuration" "patient_files" {
  count  = var.enable_versioning ? 1 : 0
  bucket = aws_s3_bucket.patient_files.id

  rule {
    id     = "expire-noncurrent-versions"
    status = "Enabled"

    filter {}

    noncurrent_version_expiration {
      noncurrent_days = var.noncurrent_expiration_days
    }
  }
}
