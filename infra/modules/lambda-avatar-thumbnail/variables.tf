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

variable "function_zip_path" {
  description = "Path to the Lambda deployment zip, built by infra/functions/avatar-thumbnail-generator/deploy.sh."
  type        = string
}

variable "iam_role_arn" {
  description = "IAM role ARN for the Lambda execution role."
  type        = string
}

variable "memory_size" {
  description = "Lambda memory in MB. 512 MB is sufficient for sharp image processing."
  type        = number
  default     = 512
}

variable "timeout" {
  description = "Lambda timeout in seconds."
  type        = number
  default     = 15
}

variable "thumbnail_size" {
  description = "Thumbnail dimension in pixels (square, center-cropped)."
  type        = number
  default     = 128
}

variable "log_level" {
  description = "Application log level."
  type        = string
  default     = "info"
}

variable "log_retention_days" {
  description = "CloudWatch log retention in days."
  type        = number
  default     = 14
}

# ── S3 buckets ────────────────────────────────────────────────────────────────

variable "public_assets_bucket_id" {
  description = "Name (ID) of the PublicAssets S3 bucket."
  type        = string
}

variable "public_assets_bucket_arn" {
  description = "ARN of the PublicAssets S3 bucket."
  type        = string
}

variable "patient_files_bucket_id" {
  description = "Name (ID) of the PatientFiles S3 bucket."
  type        = string
}

variable "patient_files_bucket_arn" {
  description = "ARN of the PatientFiles S3 bucket."
  type        = string
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
