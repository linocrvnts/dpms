# ─────────────────────────────────────────────────────────────────────────────
# s3-public-assets — Non-PHI public assets (avatars, logos).
#
# Prefixes:
#   avatars/    — user profile pictures
#
# Access pattern:
#   - NOT publicly accessible via S3
#   - Served through CloudFront with Origin Access Control (OAC)
#   - Backend generates upload presigned URLs; CloudFront serves reads
#
# Security Hub alignment:
#   - S3.1/S3.2/S3.3: Block Public Access enabled          (all four settings)
#   - S3.4:           Default encryption enabled            (SSE-S3 or SSE-KMS)
#   - S3.5:           TLS-only enforced via bucket policy
#   - S3.8:           Account-level block — outside module scope
#   - S3.9:           Access logging when logging bucket provided
#   - S3.10/S3.14:    Versioning configurable
#   - S3.19:          Object Lock — not applicable for assets
#
# HIPAA:
#   - This bucket stores NON-PHI content only (staff avatars, clinic logos)
#   - Patient photos/X-rays go in the patient-records bucket, not here
# ─────────────────────────────────────────────────────────────────────────────

resource "aws_s3_bucket" "public_assets" {
  bucket        = var.bucket_name
  force_destroy = var.force_destroy

  tags = merge(var.tags, {
    Name        = var.bucket_name
    Environment = var.environment
    Purpose     = "public-assets"
    PHI         = "false"
  })
}

# ── Ownership controls — disable ACLs (Security Hub) ─────────────────────────

resource "aws_s3_bucket_ownership_controls" "public_assets" {
  bucket = aws_s3_bucket.public_assets.id

  rule {
    object_ownership = "BucketOwnerEnforced"
  }
}

# ── Versioning ────────────────────────────────────────────────────────────────

resource "aws_s3_bucket_versioning" "public_assets" {
  bucket = aws_s3_bucket.public_assets.id

  versioning_configuration {
    status = var.enable_versioning ? "Enabled" : "Suspended"
  }
}

# ── Encryption at rest ────────────────────────────────────────────────────────

resource "aws_s3_bucket_server_side_encryption_configuration" "public_assets" {
  bucket = aws_s3_bucket.public_assets.id

  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm     = var.kms_key_arn != "" ? "aws:kms" : "AES256"
      kms_master_key_id = var.kms_key_arn != "" ? var.kms_key_arn : null
    }
    bucket_key_enabled = var.kms_key_arn != "" ? true : false
  }
}

# ── Server access logging (Security Hub S3.9) ────────────────────────────────

resource "aws_s3_bucket_logging" "public_assets" {
  count = var.access_logging_bucket != "" ? 1 : 0

  bucket        = aws_s3_bucket.public_assets.id
  target_bucket = var.access_logging_bucket
  target_prefix = var.access_logging_prefix
}

# ── Block all public access (Security Hub S3.1/S3.2/S3.3) ────────────────────
# Assets are served via CloudFront OAC, not direct S3 public access.

resource "aws_s3_bucket_public_access_block" "public_assets" {
  bucket = aws_s3_bucket.public_assets.id

  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

# ── Enforce TLS-only access (Security Hub S3.5) ──────────────────────────────
# Skipped when CloudFront module manages the bucket policy (skip_bucket_policy = true).

resource "aws_s3_bucket_policy" "public_assets" {
  count      = var.skip_bucket_policy ? 0 : 1
  bucket     = aws_s3_bucket.public_assets.id
  depends_on = [aws_s3_bucket_public_access_block.public_assets]

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          aws_s3_bucket.public_assets.arn,
          "${aws_s3_bucket.public_assets.arn}/*",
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

# ── Lifecycle — clean up noncurrent versions ──────────────────────────────────

resource "aws_s3_bucket_lifecycle_configuration" "public_assets" {
  count  = var.enable_versioning ? 1 : 0
  bucket = aws_s3_bucket.public_assets.id

  rule {
    id     = "expire-noncurrent-versions"
    status = "Enabled"

    filter {}

    noncurrent_version_expiration {
      noncurrent_days = var.noncurrent_expiration_days
    }
  }
}

# ── CORS (browser-based asset loading) ────────────────────────────────────────
# Required when the frontend loads assets (e.g. avatars) from a different
# origin than the app domain. Only created when cors_allowed_origins is set.
# Does NOT make the bucket public — Block Public Access remains enabled.

resource "aws_s3_bucket_cors_configuration" "public_assets" {
  count  = length(var.cors_allowed_origins) > 0 ? 1 : 0
  bucket = aws_s3_bucket.public_assets.id

  # Read access — CDN and browser fetches
  cors_rule {
    allowed_origins = var.cors_allowed_origins
    allowed_methods = ["GET", "HEAD"]
    allowed_headers = ["*"]
    expose_headers  = ["ETag", "Content-Length", "Content-Type"]
    max_age_seconds = 3600
  }

  # Write access — presigned PUT uploads (avatars)
  cors_rule {
    allowed_origins = var.cors_allowed_origins
    allowed_methods = ["PUT"]
    allowed_headers = ["*"]
    expose_headers  = ["ETag"]
    max_age_seconds = 3600
  }
}
