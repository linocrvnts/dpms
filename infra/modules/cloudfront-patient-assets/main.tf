# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-patient-assets — CDN for PHI patient files (signed cookies).
#
# Flow:
#   Browser → https://patient-assets.gcdentalcare.ph (signed cookie)
#          → CloudFront (validates cookie via key group)
#          → private S3 (PatientFiles bucket via OAC)
#
# Signed cookies:
#   CloudFront requires a valid signed cookie on every request.
#   The backend authenticates the user, authorizes access, then issues
#   CloudFront signed cookies scoped to /patient-avatars/*.
#   The private key is stored in Secrets Manager; only the public key
#   is registered here.
#
# Why a separate distribution (not the public-assets CDN)?
#   - PHI requires signed cookies — public assets are open
#   - Separate access logging for HIPAA audit
#   - Independent cache and security policies
#   - Blast radius isolation — PHI config changes don't affect public CDN
#
# Why OAC (not OAI)?
#   OAI is deprecated. OAC uses SigV4 and supports KMS-encrypted buckets.
#
# Security Hub alignment:
#   - CloudFront.3:  Viewer protocol — redirect-to-https
#   - CloudFront.4:  OAC configured
#   - CloudFront.5:  Access logging (when logging bucket provided)
#   - CloudFront.9:  Custom SSL cert (ACM)
#   - CloudFront.10: TLSv1.2_2021 minimum
#   - CloudFront.13: Response headers policy (security headers)
#
# HIPAA:
#   - This distribution serves PHI (patient photos, thumbnails)
#   - Every request requires a valid signed cookie
#   - Access logging enabled for audit trail
#   - S3 bucket remains fully private — no direct access
# ─────────────────────────────────────────────────────────────────────────────

locals {
  oac_name   = "${var.app_name}-patient-records-oac-${var.environment}"
  origin_id  = "s3-patient-files"
  key_name   = "${var.app_name}-patient-records-key-${var.environment}"
  group_name = "${var.app_name}-patient-records-key-group-${var.environment}"
}

# ═════════════════════════════════════════════════════════════════════════════
# 1. ACM Certificate (must be in us-east-1 for CloudFront)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_acm_certificate" "patient_assets" {
  provider = aws.us_east_1

  domain_name       = var.patient_assets_domain_name
  validation_method = "DNS"

  lifecycle {
    create_before_destroy = true
  }

  tags = merge(var.tags, {
    Name        = var.patient_assets_domain_name
    Environment = var.environment
  })
}

resource "aws_route53_record" "cert_validation" {
  for_each = {
    for dvo in aws_acm_certificate.patient_assets.domain_validation_options : dvo.domain_name => {
      name   = dvo.resource_record_name
      record = dvo.resource_record_value
      type   = dvo.resource_record_type
    }
  }

  zone_id         = var.hosted_zone_id
  name            = each.value.name
  type            = each.value.type
  ttl             = 300
  records         = [each.value.record]
  allow_overwrite = true
}

resource "aws_acm_certificate_validation" "patient_assets" {
  provider = aws.us_east_1

  certificate_arn         = aws_acm_certificate.patient_assets.arn
  validation_record_fqdns = [for r in aws_route53_record.cert_validation : r.fqdn]
}

# ═════════════════════════════════════════════════════════════════════════════
# 2. Origin Access Control (OAC)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_origin_access_control" "patient_assets" {
  name                              = local.oac_name
  origin_access_control_origin_type = "s3"
  signing_behavior                  = "always"
  signing_protocol                  = "sigv4"
}

# ═════════════════════════════════════════════════════════════════════════════
# 3. CloudFront Public Key + Key Group (signed cookies)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_public_key" "patient_assets" {
  name        = local.key_name
  encoded_key = var.cloudfront_public_key_pem
  comment     = "Public key for patient assets signed cookies (${var.environment})"

  lifecycle {
    create_before_destroy = true
  }
}

resource "aws_cloudfront_key_group" "patient_assets" {
  name    = local.group_name
  items   = [aws_cloudfront_public_key.patient_assets.id]
  comment = "Key group for patient assets signed cookies (${var.environment})"

  lifecycle {
    create_before_destroy = true
  }
}

# ═════════════════════════════════════════════════════════════════════════════
# 4. Cache Policy — cache on path only, ignore cookies in cache key
# ═════════════════════════════════════════════════════════════════════════════
# Signed cookies are validated at the edge BEFORE the cache lookup.
# They must NOT be part of the cache key — otherwise every user gets a
# unique cache entry, defeating the CDN benefit.

resource "aws_cloudfront_cache_policy" "patient_assets" {
  name        = "${var.app_name}-patient-records-cache-policy-${var.environment}"
  comment     = "Cache patient assets by path only. Cookies excluded from cache key."
  min_ttl     = 0
  default_ttl = 86400    # 24 hours
  max_ttl     = 31536000 # 1 year

  parameters_in_cache_key_and_forwarded_to_origin {
    cookies_config {
      cookie_behavior = "none"
    }
    headers_config {
      header_behavior = "none"
    }
    query_strings_config {
      query_string_behavior = "none"
    }

    enable_accept_encoding_brotli = true
    enable_accept_encoding_gzip   = true
  }
}

# ═════════════════════════════════════════════════════════════════════════════
# 5. Response Headers Policy — security headers
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_response_headers_policy" "patient_assets" {
  name    = "${var.app_name}-patient-records-response-headers-${var.environment}"
  comment = "Security headers for patient assets (${var.environment})"

  security_headers_config {
    strict_transport_security {
      access_control_max_age_sec = 63072000 # 2 years
      include_subdomains         = true
      preload                    = true
      override                   = true
    }

    content_type_options {
      override = true
    }

    frame_options {
      frame_option = "DENY"
      override     = true
    }

    referrer_policy {
      referrer_policy = "strict-origin-when-cross-origin"
      override        = true
    }
  }
}

# ═════════════════════════════════════════════════════════════════════════════
# 6. CloudFront Distribution
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_distribution" "patient_assets" {
  enabled         = true
  is_ipv6_enabled = var.enable_ipv6
  price_class     = var.price_class
  comment         = "${var.app_name} patient assets — signed cookies (${var.environment})"
  aliases         = [var.patient_assets_domain_name]

  # ── S3 origin with OAC ──────────────────────────────────────────────────

  origin {
    domain_name              = var.patient_files_bucket_regional_domain_name
    origin_id                = local.origin_id
    origin_access_control_id = aws_cloudfront_origin_access_control.patient_assets.id
  }

  # ── Default cache behavior — signed cookies required ────────────────────

  default_cache_behavior {
    target_origin_id = local.origin_id

    # Signed cookies — CloudFront validates the cookie before serving
    trusted_key_groups = [aws_cloudfront_key_group.patient_assets.id]

    viewer_protocol_policy = "redirect-to-https"
    allowed_methods        = ["GET", "HEAD"]
    cached_methods         = ["GET", "HEAD"]
    compress               = true

    cache_policy_id            = aws_cloudfront_cache_policy.patient_assets.id
    response_headers_policy_id = aws_cloudfront_response_headers_policy.patient_assets.id
  }

  # ── TLS ─────────────────────────────────────────────────────────────────

  viewer_certificate {
    acm_certificate_arn      = aws_acm_certificate_validation.patient_assets.certificate_arn
    ssl_support_method       = "sni-only"
    minimum_protocol_version = "TLSv1.2_2021"
  }

  # ── Geo restriction ─────────────────────────────────────────────────────

  restrictions {
    geo_restriction {
      restriction_type = "none"
    }
  }

  # ── Access logging (Security Hub CloudFront.5 / HIPAA audit) ────────────

  dynamic "logging_config" {
    for_each = var.access_logging_bucket != "" ? [1] : []
    content {
      bucket          = var.access_logging_bucket
      prefix          = var.access_logging_prefix
      include_cookies = true # Log cookie presence for HIPAA audit (not values)
    }
  }

  tags = merge(var.tags, {
    Name        = "${var.app_name}-patient-assets-${var.environment}"
    Environment = var.environment
    PHI         = "true"
    Compliance  = "HIPAA"
  })

  depends_on = [aws_acm_certificate_validation.patient_assets]
}

# ═════════════════════════════════════════════════════════════════════════════
# 7. S3 Bucket Policy — CloudFront OAC + deny non-TLS
# ═════════════════════════════════════════════════════════════════════════════
# Replaces the patient-files bucket module's TLS-only policy with a combined
# policy that also grants CloudFront read access via OAC.
# The bucket module must set skip_bucket_policy = true.

resource "aws_s3_bucket_policy" "allow_cloudfront" {
  bucket = var.patient_files_bucket_id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "AllowCloudFrontOAC"
        Effect    = "Allow"
        Principal = { Service = "cloudfront.amazonaws.com" }
        Action    = "s3:GetObject"
        Resource  = "${var.patient_files_bucket_arn}/*"
        Condition = {
          StringEquals = {
            "AWS:SourceArn" = aws_cloudfront_distribution.patient_assets.arn
          }
        }
      },
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          var.patient_files_bucket_arn,
          "${var.patient_files_bucket_arn}/*",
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

# ═════════════════════════════════════════════════════════════════════════════
# 8. Route53 DNS — alias records to CloudFront
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_route53_record" "patient_assets_a" {
  zone_id = var.hosted_zone_id
  name    = var.patient_assets_domain_name
  type    = "A"

  alias {
    name                   = aws_cloudfront_distribution.patient_assets.domain_name
    zone_id                = aws_cloudfront_distribution.patient_assets.hosted_zone_id
    evaluate_target_health = false
  }
}

resource "aws_route53_record" "patient_assets_aaaa" {
  count = var.enable_ipv6 ? 1 : 0

  zone_id = var.hosted_zone_id
  name    = var.patient_assets_domain_name
  type    = "AAAA"

  alias {
    name                   = aws_cloudfront_distribution.patient_assets.domain_name
    zone_id                = aws_cloudfront_distribution.patient_assets.hosted_zone_id
    evaluate_target_health = false
  }
}
