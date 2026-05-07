variable "bucket_name" {
  description = "S3 bucket name. Must follow gcds-event-jobs-storage-<env> pattern."
  type        = string

  validation {
    condition     = can(regex("^gcds-event-jobs-storage-(dev|uat|internal|prod)$", var.bucket_name))
    error_message = "bucket_name must match gcds-event-jobs-storage-<dev|uat|internal|prod>."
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
  description = "KMS key ARN for SSE-KMS encryption. Empty string uses SSE-S3 (AES256)."
  type        = string
  default     = ""
}

variable "access_logging_bucket" {
  description = "S3 bucket name for server access logging. Empty = logging disabled (will trigger Security Hub S3.9)."
  type        = string
  default     = ""
}

variable "access_logging_prefix" {
  description = "Prefix for access log objects in the logging bucket."
  type        = string
  default     = "s3-access-logs/event-jobs/"
}

variable "jobs_retention_days" {
  description = "Days to retain objects in mailer/jobs/ before auto-deletion."
  type        = number
  default     = 3
}

variable "failed_retention_days" {
  description = "Days to retain objects in mailer/failed/ before auto-deletion."
  type        = number
  default     = 30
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
