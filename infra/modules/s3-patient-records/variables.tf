variable "bucket_name" {
  description = "S3 bucket name. Must follow gcds-patient-records-storage-<env> pattern."
  type        = string

  validation {
    condition     = can(regex("^gcds-patient-records-storage-(dev|uat|internal|prod)$", var.bucket_name))
    error_message = "bucket_name must match gcds-patient-records-storage-<dev|uat|internal|prod>."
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

variable "kms_key_arn" {
  description = "KMS key ARN for SSE-KMS encryption. SSE-KMS is strongly recommended for PHI. Empty string falls back to SSE-S3."
  type        = string
  default     = ""
}

variable "enable_versioning" {
  description = "Enable S3 versioning. Recommended for PHI to support recovery and audit."
  type        = bool
  default     = true
}

variable "access_logging_bucket" {
  description = "S3 bucket name for server access logging. Empty = disabled (Security Hub S3.9)."
  type        = string
  default     = ""
}

variable "access_logging_prefix" {
  description = "Prefix for access log objects in the logging bucket."
  type        = string
  default     = "s3-access-logs/patient-records/"
}

variable "noncurrent_expiration_days" {
  description = "Days to retain noncurrent object versions before deletion."
  type        = number
  default     = 90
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

variable "cors_allowed_origins" {
  description = "Allowed origins for CORS on the patient records bucket (presigned uploads). Empty list disables CORS."
  type        = list(string)
  default     = []
}

variable "force_destroy" {
  description = "Allow Terraform to destroy the bucket even if it contains objects. Use only in dev."
  type        = bool
  default     = false
}
