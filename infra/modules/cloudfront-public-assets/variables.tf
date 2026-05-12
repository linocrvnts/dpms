variable "app_name" {
  description = "Application short name."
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

variable "assets_domain_name" {
  description = "Custom domain for the CloudFront distribution (e.g., assets.dev.gcdentalcare.ph)."
  type        = string

  validation {
    condition     = length(var.assets_domain_name) > 0 && can(regex("\\.", var.assets_domain_name))
    error_message = "assets_domain_name must be a valid domain."
  }
}

variable "hosted_zone_id" {
  description = "Route53 hosted zone ID for DNS validation and alias records."
  type        = string
}

variable "public_assets_bucket_id" {
  description = "S3 bucket name for the public assets origin."
  type        = string
}

variable "public_assets_bucket_arn" {
  description = "S3 bucket ARN for the public assets origin. Used in bucket policy."
  type        = string
}

variable "public_assets_bucket_regional_domain_name" {
  description = "S3 bucket regional domain name. Used as CloudFront origin domain."
  type        = string
}

variable "price_class" {
  description = "CloudFront price class. PriceClass_100 = US/EU only (cheapest)."
  type        = string
  default     = "PriceClass_100"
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
  default     = "cloudfront/public-assets/"
}

variable "tags" {
  description = "Additional tags."
  type        = map(string)
  default     = {}
}
