# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-patient-assets — Input variables.
# ─────────────────────────────────────────────────────────────────────────────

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

variable "patient_assets_domain_name" {
  description = "Custom domain for the patient assets CloudFront distribution (e.g., patient-assets.gcdentalcare.ph)."
  type        = string

  validation {
    condition     = length(var.patient_assets_domain_name) > 0 && can(regex("\\.", var.patient_assets_domain_name))
    error_message = "patient_assets_domain_name must be a valid domain."
  }
}

variable "hosted_zone_id" {
  description = "Route53 hosted zone ID for DNS validation and alias records."
  type        = string
}

variable "patient_files_bucket_id" {
  description = "S3 bucket name for the patient files origin."
  type        = string
}

variable "patient_files_bucket_arn" {
  description = "S3 bucket ARN for the patient files origin. Used in bucket policy."
  type        = string
}

variable "patient_files_bucket_regional_domain_name" {
  description = "S3 bucket regional domain name. Used as CloudFront origin domain."
  type        = string
}

# ── Signed cookies — CloudFront public key ────────────────────────────────────

variable "cloudfront_public_key_pem" {
  description = <<-EOT
    PEM-encoded public key for CloudFront signed cookies.
    Generate a 2048-bit RSA key pair:
      openssl genrsa -out private_key.pem 2048
      openssl rsa -pubout -in private_key.pem -out public_key.pem
    Pass the contents of public_key.pem here. Keep private_key.pem in Secrets Manager.
  EOT
  type        = string
  sensitive   = true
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
  default     = "cloudfront/patient-assets/"
}

variable "tags" {
  description = "Additional tags."
  type        = map(string)
  default     = {}
}
