# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-public-assets — CDN for non-PHI public assets.
#
# Flow:
#   ACM cert (us-east-1) → DNS validation → CloudFront + OAC → S3 origin
#   Route53 A/AAAA alias → CloudFront
#
# Why OAC (not public S3)?
#   S3 bucket stays fully private (Block Public Access enabled).
#   Only this CloudFront distribution can read objects via OAC.
#   No anonymous S3 access, no OAI (deprecated).
#
# Why ACM in us-east-1?
#   CloudFront requires certificates in us-east-1 regardless of the
#   S3 bucket region. This is an AWS hard requirement.
#
# Security Hub:
#   - CloudFront.1:  Default root object — not required for asset CDN
#   - CloudFront.3:  Viewer protocol HTTPS — redirect-to-https
#   - CloudFront.4:  OAC configured — yes
#   - CloudFront.9:  Custom SSL cert — yes (ACM)
#   - CloudFront.10: No deprecated SSL — TLSv1.2_2021
#   - CloudFront.13: Response headers policy — security headers
#
# HIPAA:
#   - This distribution serves NON-PHI assets only (avatars, logos)
#   - Patient files use presigned URLs, not CloudFront
# ─────────────────────────────────────────────────────────────────────────────

locals {
  oac_name = "${var.app_name}-public-assets-oac-${var.environment}"
}

# ── ACM Certificate (must be in us-east-1 for CloudFront) ─────────────────────

resource "aws_acm_certificate" "assets" {
  provider = aws.us_east_1

  domain_name       = var.assets_domain_name
  validation_method = "DNS"

  lifecycle {
    create_before_destroy = true
  }

  tags = merge(var.tags, {
    Name        = var.assets_domain_name
    Environment = var.environment
  })
}

# ── DNS validation records in Route53 ─────────────────────────────────────────

resource "aws_route53_record" "cert_validation" {
  for_each = {
    for dvo in aws_acm_certificate.assets.domain_validation_options : dvo.domain_name => {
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

# ── Wait for certificate validation ──────────────────────────────────────────

resource "aws_acm_certificate_validation" "assets" {
  provider = aws.us_east_1

  certificate_arn         = aws_acm_certificate.assets.arn
  validation_record_fqdns = [for r in aws_route53_record.cert_validation : r.fqdn]
}

# ── Origin Access Control ─────────────────────────────────────────────────────

resource "aws_cloudfront_origin_access_control" "assets" {
  name                              = local.oac_name
  origin_access_control_origin_type = "s3"
  signing_behavior                  = "always"
  signing_protocol                  = "sigv4"
}

# ── Response Headers Policy (Security Hub CloudFront.13) ──────────────────────

resource "aws_cloudfront_response_headers_policy" "assets" {
  name    = "${var.app_name}-public-assets-response-headers-${var.environment}"
  comment = "Security headers for public assets (${var.environment})"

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

# ── CloudFront Distribution ───────────────────────────────────────────────────

resource "aws_cloudfront_distribution" "assets" {
  enabled         = true
  is_ipv6_enabled = var.enable_ipv6
  price_class     = var.price_class
  comment         = "${var.app_name} public assets (${var.environment})"
  aliases         = [var.assets_domain_name]

  origin {
    domain_name              = var.public_assets_bucket_regional_domain_name
    origin_id                = "s3-public-assets"
    origin_access_control_id = aws_cloudfront_origin_access_control.assets.id
  }

  default_cache_behavior {
    target_origin_id       = "s3-public-assets"
    viewer_protocol_policy = "redirect-to-https"
    allowed_methods        = ["GET", "HEAD", "OPTIONS"]
    cached_methods         = ["GET", "HEAD"]
    compress               = true

    forwarded_values {
      query_string = false
      cookies {
        forward = "none"
      }
    }

    min_ttl     = 0
    default_ttl = 86400
    max_ttl     = 31536000

    response_headers_policy_id = aws_cloudfront_response_headers_policy.assets.id
  }

  viewer_certificate {
    acm_certificate_arn      = aws_acm_certificate_validation.assets.certificate_arn
    ssl_support_method       = "sni-only"
    minimum_protocol_version = "TLSv1.2_2021"
  }

  restrictions {
    geo_restriction {
      restriction_type = "none"
    }
  }

  # Security Hub CloudFront.5 — access logging
  dynamic "logging_config" {
    for_each = var.access_logging_bucket != "" ? [1] : []
    content {
      bucket          = var.access_logging_bucket
      prefix          = var.access_logging_prefix
      include_cookies = false
    }
  }

  tags = merge(var.tags, {
    Name        = "${var.app_name}-public-assets-${var.environment}"
    Environment = var.environment
    PHI         = "false"
  })

  depends_on = [aws_acm_certificate_validation.assets]
}

# ── S3 bucket policy — allow CloudFront OAC + deny non-TLS ───────────────────
# This replaces the bucket module's TLS-only policy with a combined policy
# that also grants CloudFront read access via OAC.

resource "aws_s3_bucket_policy" "allow_cloudfront" {
  bucket = var.public_assets_bucket_id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid       = "AllowCloudFrontOAC"
        Effect    = "Allow"
        Principal = { Service = "cloudfront.amazonaws.com" }
        Action    = "s3:GetObject"
        Resource  = "${var.public_assets_bucket_arn}/*"
        Condition = {
          StringEquals = {
            "AWS:SourceArn" = aws_cloudfront_distribution.assets.arn
          }
        }
      },
      {
        Sid       = "DenyNonTLS"
        Effect    = "Deny"
        Principal = "*"
        Action    = "s3:*"
        Resource = [
          var.public_assets_bucket_arn,
          "${var.public_assets_bucket_arn}/*",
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

# ── Route53 A alias → CloudFront ─────────────────────────────────────────────

resource "aws_route53_record" "assets_a" {
  zone_id = var.hosted_zone_id
  name    = var.assets_domain_name
  type    = "A"

  alias {
    name                   = aws_cloudfront_distribution.assets.domain_name
    zone_id                = aws_cloudfront_distribution.assets.hosted_zone_id
    evaluate_target_health = false
  }
}

# ── Route53 AAAA alias → CloudFront (IPv6) ───────────────────────────────────

resource "aws_route53_record" "assets_aaaa" {
  count = var.enable_ipv6 ? 1 : 0

  zone_id = var.hosted_zone_id
  name    = var.assets_domain_name
  type    = "AAAA"

  alias {
    name                   = aws_cloudfront_distribution.assets.domain_name
    zone_id                = aws_cloudfront_distribution.assets.hosted_zone_id
    evaluate_target_health = false
  }
}
