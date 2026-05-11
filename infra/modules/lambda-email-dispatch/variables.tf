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

# ── Lambda configuration ──────────────────────────────────────────────────────

variable "iam_role_arn" {
  description = "IAM role ARN for the Lambda execution role."
  type        = string
}

variable "memory_size" {
  description = "Lambda memory in MB."
  type        = number
  default     = 128
}

variable "timeout" {
  description = "Lambda timeout in seconds."
  type        = number
  default     = 30
}

variable "log_level" {
  description = "Application log level."
  type        = string
  default     = "info"
}

# ── Email / SES ───────────────────────────────────────────────────────────────

variable "ses_from_email" {
  description = "Verified SES sender email address."
  type        = string
}

variable "ses_from_name" {
  description = "Display name for the email sender."
  type        = string
}

variable "ses_region" {
  description = "AWS region for SES. Defaults to the provider region."
  type        = string
  default     = ""
}

# ── S3 events bucket ─────────────────────────────────────────────────────────

variable "events_bucket_id" {
  description = "Name (ID) of the events S3 bucket."
  type        = string
}

variable "events_bucket_arn" {
  description = "ARN of the events S3 bucket."
  type        = string
}

variable "jobs_prefix" {
  description = "S3 prefix for pending mailer jobs."
  type        = string
  default     = "mailer/jobs/"
}

variable "failed_prefix" {
  description = "S3 prefix for failed mailer jobs."
  type        = string
  default     = "mailer/failed/"
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}

# ── Dead-letter queue ─────────────────────────────────────────────────────────

variable "dlq_retention_seconds" {
  description = "Message retention period for the DLQ in seconds. Default 14 days."
  type        = number
  default     = 1209600
}
