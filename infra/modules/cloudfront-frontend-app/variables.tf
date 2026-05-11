# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-frontend-app — Input variables.
# ─────────────────────────────────────────────────────────────────────────────

variable "app_name" {
  description = "Application short name used in resource naming."
  type        = string
  default     = "cervantiq"
}

variable "environment" {
  description = "Deployment environment."
  type        = string

  validation {
    condition     = contains(["dev", "uat", "internal", "prod"], var.environment)
    error_message = "environment must be dev, uat, internal, or prod."
  }
}

variable "app_domain_name" {
  description = "Custom domain for the frontend app (e.g., dev.gcdentalcare.ph)."
  type        = string

  validation {
    condition     = length(var.app_domain_name) > 0 && can(regex("\\.", var.app_domain_name))
    error_message = "app_domain_name must be a valid domain."
  }
}

variable "hosted_zone_id" {
  description = "Route53 hosted zone ID for DNS validation and alias records."
  type        = string
}

# ── S3 origin (frontend app bucket) ──────────────────────────────────────────

variable "frontend_bucket_id" {
  description = "S3 bucket name for the frontend app origin."
  type        = string
}

variable "frontend_bucket_arn" {
  description = "S3 bucket ARN for the frontend app origin. Used in bucket policy."
  type        = string
}

variable "frontend_bucket_regional_domain_name" {
  description = "S3 bucket regional domain name. Used as CloudFront origin domain."
  type        = string
}

# ── Optional settings ─────────────────────────────────────────────────────────

variable "price_class" {
  description = "CloudFront price class. PriceClass_200 = US/EU/Asia (good for PH)."
  type        = string
  default     = "PriceClass_200"
}

variable "enable_ipv6" {
  description = "Enable IPv6 on the CloudFront distribution."
  type        = bool
  default     = true
}

variable "access_logging_bucket" {
  description = "S3 bucket domain name for CloudFront access logging (e.g., my-logs-bucket.s3.amazonaws.com). Empty = disabled (Security Hub CloudFront.5)."
  type        = string
  default     = ""
}

variable "access_logging_prefix" {
  description = "Prefix for CloudFront access log objects."
  type        = string
  default     = "cloudfront/frontend-app/"
}

variable "custom_error_responses" {
  description = "Custom error responses for SPA routing. Defaults to returning index.html for 403/404 so Vue Router handles client-side routes."
  type = list(object({
    error_code            = number
    response_code         = number
    response_page_path    = string
    error_caching_min_ttl = number
  }))
  default = [
    {
      error_code            = 403
      response_code         = 200
      response_page_path    = "/index.html"
      error_caching_min_ttl = 0
    },
    {
      error_code            = 404
      response_code         = 200
      response_page_path    = "/index.html"
      error_caching_min_ttl = 0
    },
  ]
}

variable "tags" {
  description = "Additional tags."
  type        = map(string)
  default     = {}
}
