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

variable "events_bucket_name" {
  description = "Name of the events S3 bucket. Defaults to <app_name>-event-jobs-storage-<env>."
  type        = string
  default     = ""
}

variable "jobs_prefix" {
  description = "S3 prefix for pending mailer jobs."
  type        = string
  default     = "mailer/jobs/"

  validation {
    condition     = length(var.jobs_prefix) > 0
    error_message = "jobs_prefix must not be empty."
  }
}

variable "failed_prefix" {
  description = "S3 prefix for failed mailer jobs."
  type        = string
  default     = "mailer/failed/"

  validation {
    condition     = length(var.failed_prefix) > 0
    error_message = "failed_prefix must not be empty."
  }
}

variable "ses_identity_arn" {
  description = "SES identity ARN to scope SendEmail permissions. Empty = allow ses:Send* on all identities (not recommended for production)."
  type        = string
  default     = ""
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
