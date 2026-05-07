# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-frontend-app — CDN for the Vue 3 SPA.
#
# Flow:
#   ACM cert (us-east-1) → DNS validation → CloudFront + OAC → S3 origin
#   Route53 A/AAAA alias → CloudFront
#
# SPA routing:
#   CloudFront returns /index.html for 403 and 404 errors from S3.
#   This lets Vue Router handle all client-side routes (e.g., /patients/123).
#   Without this, refreshing a deep link returns S3's XML 404 response.
#
# Why OAC (not public S3 website hosting)?
#   - S3 bucket stays fully private (Block Public Access enabled)
#   - Only this CloudFront distribution can read objects via OAC
#   - No anonymous S3 access, no OAI (deprecated)
#   - S3 website hosting requires public access — violates Security Hub S3.1/S3.2
#
# Why ACM in us-east-1?
#   CloudFront requires certificates in us-east-1 regardless of the
#   S3 bucket region. This is an AWS hard requirement.
#
# Cache strategy:
#   - index.html: short TTL (custom cache policy, 60s default)
#     so deployments propagate quickly
#   - Hashed assets (JS/CSS): long TTL (1 year) — Vite adds content hashes
#     to filenames, so new deploys get new URLs automatically
#
# Security Hub alignment:
#   - CloudFront.1:  Default root object set to index.html
#   - CloudFront.3:  Viewer protocol — redirect-to-https
#   - CloudFront.4:  OAC configured
#   - CloudFront.5:  Access logging (when logging bucket provided)
#   - CloudFront.9:  Custom SSL cert (ACM)
#   - CloudFront.10: TLSv1.2_2021 minimum (no deprecated SSL protocols)
#   - CloudFront.12: Not using S3 origin domain — uses regional domain
#   - CloudFront.13: Response headers policy (security headers)
#
# HIPAA:
#   - This distribution serves NO PHI — only compiled frontend assets
#   - No patient data, no clinical content, no PII
#   - index.html, JS/CSS bundles, favicon, manifest only
# ─────────────────────────────────────────────────────────────────────────────

locals {
  oac_name  = "${var.app_name}-frontend-app-oac-${var.environment}"
  origin_id = "s3-frontend-app"
}

# ═════════════════════════════════════════════════════════════════════════════
# 1. ACM Certificate (must be in us-east-1 for CloudFront)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_acm_certificate" "frontend" {
  provider = aws.us_east_1

  domain_name       = var.app_domain_name
  validation_method = "DNS"

  lifecycle {
    create_before_destroy = true
  }

  tags = merge(var.tags, {
    Name        = var.app_domain_name
    Environment = var.environment
  })
}

resource "aws_route53_record" "cert_validation" {
  for_each = {
    for dvo in aws_acm_certificate.frontend.domain_validation_options : dvo.domain_name => {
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

resource "aws_acm_certificate_validation" "frontend" {
  provider = aws.us_east_1

  certificate_arn         = aws_acm_certificate.frontend.arn
  validation_record_fqdns = [for r in aws_route53_record.cert_validation : r.fqdn]
}

# ═════════════════════════════════════════════════════════════════════════════
# 2. Origin Access Control (OAC)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_origin_access_control" "frontend" {
  name                              = local.oac_name
  origin_access_control_origin_type = "s3"
  signing_behavior                  = "always"
  signing_protocol                  = "sigv4"
}

# ═════════════════════════════════════════════════════════════════════════════
# 3. Cache Policy — short TTL for index.html, long for hashed assets
# ═════════════════════════════════════════════════════════════════════════════
# Vite produces content-hashed filenames for JS/CSS (e.g., index-abc123.js).
# index.html references these hashed filenames, so it must have a short TTL
# to pick up new deployments quickly. Hashed assets can cache for a year.
#
# The default behavior uses a short default_ttl (60s). Hashed assets in
# /assets/* get a long TTL via an ordered cache behavior.

resource "aws_cloudfront_cache_policy" "spa_default" {
  name        = "${var.app_name}-frontend-app-default-cache-${var.environment}"
  comment     = "Short TTL for index.html and non-hashed paths (${var.environment})"
  min_ttl     = 0
  default_ttl = 60      # 1 minute — new deploys propagate quickly
  max_ttl     = 300      # 5 minutes — upper bound for non-hashed content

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

resource "aws_cloudfront_cache_policy" "spa_hashed_assets" {
  name        = "${var.app_name}-frontend-app-hashed-assets-cache-${var.environment}"
  comment     = "Long TTL for Vite content-hashed assets (${var.environment})"
  min_ttl     = 0
  default_ttl = 31536000 # 1 year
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
# 4. Response Headers Policy — security headers (CloudFront.13)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_response_headers_policy" "frontend" {
  name    = "${var.app_name}-frontend-app-response-headers-${var.environment}"
  comment = "Security headers for frontend app (${var.environment})"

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
# 5. CloudFront Distribution
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudfront_distribution" "frontend" {
  enabled             = true
  is_ipv6_enabled     = var.enable_ipv6
  price_class         = var.price_class
  default_root_object = "index.html"
  comment             = "${var.app_name} frontend app (${var.environment})"
  aliases             = [var.app_domain_name]

  # ── S3 origin with OAC ──────────────────────────────────────────────────

  origin {
    domain_name              = var.frontend_bucket_regional_domain_name
    origin_id                = local.origin_id
    origin_access_control_id = aws_cloudfront_origin_access_control.frontend.id
  }

  # ── Hashed assets behavior (/assets/*) — long cache TTL ────────────────
  # Vite outputs JS/CSS to /assets/ with content hashes in filenames.
  # These are immutable — cache aggressively.

  ordered_cache_behavior {
    path_pattern     = "/assets/*"
    target_origin_id = local.origin_id

    viewer_protocol_policy = "redirect-to-https"
    allowed_methods        = ["GET", "HEAD"]
    cached_methods         = ["GET", "HEAD"]
    compress               = true

    cache_policy_id            = aws_cloudfront_cache_policy.spa_hashed_assets.id
    response_headers_policy_id = aws_cloudfront_response_headers_policy.frontend.id
  }

  # ── Default behavior — short cache TTL (index.html, favicon, etc.) ─────

  default_cache_behavior {
    target_origin_id = local.origin_id

    viewer_protocol_policy = "redirect-to-https"
    allowed_methods        = ["GET", "HEAD"]
    cached_methods         = ["GET", "HEAD"]
    compress               = true

    cache_policy_id            = aws_cloudfront_cache_policy.spa_default.id
    response_headers_policy_id = aws_cloudfront_response_headers_policy.frontend.id
  }

  # ── SPA routing — return index.html for S3 403/404 ─────────────────────
  # When a user refreshes /patients/123, S3 returns 403 (no such key).
  # CloudFront intercepts and returns index.html so Vue Router takes over.

  dynamic "custom_error_response" {
    for_each = var.custom_error_responses
    content {
      error_code            = custom_error_response.value.error_code
      response_code         = custom_error_response.value.response_code
      response_page_path    = custom_error_response.value.response_page_path
      error_caching_min_ttl = custom_error_response.value.error_caching_min_ttl
    }
  }

  # ── TLS ─────────────────────────────────────────────────────────────────

  viewer_certificate {
    acm_certificate_arn      = aws_acm_certificate_validation.frontend.certificate_arn
    ssl_support_method       = "sni-only"
    minimum_protocol_version = "TLSv1.2_2021"
  }

  # ── Geo restriction ─────────────────────────────────────────────────────

  restrictions {
    geo_restriction {
      restriction_type = "none"
    }
  }

  # ── Access logging (Security Hub CloudFront.5) ──────────────────────────

  dynamic "logging_config" {
    for_each = var.access_logging_bucket != "" ? [1] : []
    content {
      bucket          = var.access_logging_bucket
      prefix          = var.access_logging_prefix
      include_cookies = false
    }
  }

  tags = merge(var.tags, {
    Name        = "${var.app_name}-frontend-app-${var.environment}"
    Environment = var.environment
    PHI         = "false"
  })

  depends_on = [aws_acm_certificate_validation.frontend]
}

# ═════════════════════════════════════════════════════════════════════════════
# 6. S3 Bucket Policy — CloudFront OAC + deny non-TLS
# ═════════════════════════════════════════════════════════════════════════════
# Replaces the frontend bucket module's TLS-only policy with a combined
# policy that also grants CloudFront read access via OAC.
# The bucket module must set skip_bucket_policy = true.

resource "aws_s3_bucket_policy" "allow_cloudfront" {
  bucket = var.frontend_bucket_id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "AllowCloudFrontOAC"
        Effect    = "Allow"
        Principal = { Service = "cloudfront.amazonaws.com" }
        Action    = "s3:GetObject"
        Resource  = "${var.frontend_bucket_arn}/*"
        Condition = {
          StringEquals = {
            "AWS:SourceArn" = aws_cloudfront_distribution.frontend.arn
          }
        }
      },
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          var.frontend_bucket_arn,
          "${var.frontend_bucket_arn}/*",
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
# 7. Route53 DNS — alias records to CloudFront
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_route53_record" "frontend_a" {
  zone_id = var.hosted_zone_id
  name    = var.app_domain_name
  type    = "A"

  alias {
    name                   = aws_cloudfront_distribution.frontend.domain_name
    zone_id                = aws_cloudfront_distribution.frontend.hosted_zone_id
    evaluate_target_health = false
  }
}

resource "aws_route53_record" "frontend_aaaa" {
  count = var.enable_ipv6 ? 1 : 0

  zone_id = var.hosted_zone_id
  name    = var.app_domain_name
  type    = "AAAA"

  alias {
    name                   = aws_cloudfront_distribution.frontend.domain_name
    zone_id                = aws_cloudfront_distribution.frontend.hosted_zone_id
    evaluate_target_health = false
  }
}
