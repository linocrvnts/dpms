variable "bucket_name" {
  description = "S3 bucket name. Must follow gcds-frontend-app-<env> pattern."
  type        = string

  validation {
    condition     = can(regex("^gcds-frontend-app-(dev|uat|internal|prod)$", var.bucket_name))
    error_message = "bucket_name must match gcds-frontend-app-<dev|uat|internal|prod>."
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
  description = "Enable S3 versioning. Recommended for rollback support."
  type        = bool
  default     = true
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
  default     = "s3-access-logs/frontend-app/"
}

variable "noncurrent_expiration_days" {
  description = "Days to retain noncurrent object versions before deletion. Only applies when versioning is enabled."
  type        = number
  default     = 14
}

variable "skip_bucket_policy" {
  description = "Skip creating the bucket policy. Set to true when the CloudFront module manages the policy."
  type        = bool
  default     = false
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
