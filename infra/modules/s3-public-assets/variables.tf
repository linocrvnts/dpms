variable "bucket_name" {
  description = "S3 bucket name. Must follow gcds-public-assets-storage-<env> pattern."
  type        = string

  validation {
    condition     = can(regex("^gcds-public-assets-storage-(dev|uat|internal|prod)$", var.bucket_name))
    error_message = "bucket_name must match gcds-public-assets-storage-<dev|uat|internal|prod>."
  }
}

variable "environment" {
  description = "Deployment environment."
  type        = string

  validation {
    condition     = contains(["dev", "uat", "internal", "prod"], var.environment)
    error_message = "environment must be dev, uat, internal, or prod."
  }
}

variable "enable_versioning" {
  description = "Enable S3 versioning. Recommended for production."
  type        = bool
  default     = false
}

variable "kms_key_arn" {
  description = "KMS key ARN for SSE-KMS encryption. Empty string uses SSE-S3 (AES256)."
  type        = string
  default     = ""
}

variable "access_logging_bucket" {
  description = "S3 bucket name for server access logging. Empty = disabled (Security Hub S3.9)."
  type        = string
  default     = ""
}

variable "access_logging_prefix" {
  description = "Prefix for access log objects in the logging bucket."
  type        = string
  default     = "s3-access-logs/public-assets/"
}

variable "noncurrent_expiration_days" {
  description = "Days to retain noncurrent object versions before deletion. Only applies when versioning is enabled."
  type        = number
  default     = 30
}

variable "skip_bucket_policy" {
  description = "Skip creating the bucket policy. Set to true when CloudFront module manages the policy."
  type        = bool
  default     = false
}

variable "cors_allowed_origins" {
  description = "Allowed origins for CORS on the public assets bucket. Empty list disables CORS. Must not contain wildcards."
  type        = list(string)
  default     = []

  validation {
    condition     = alltrue([for o in var.cors_allowed_origins : !can(regex("\\*", o))])
    error_message = "cors_allowed_origins must not contain wildcard (*) entries. Use explicit origins."
  }
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}

variable "force_destroy" {
  description = "Allow Terraform to destroy the bucket even if it contains objects. Use only in dev."
  type        = bool
  default     = false
}
