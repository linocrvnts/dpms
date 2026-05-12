variable "app_name" {
  description = "Application short name used in bucket naming."
  type        = string
  default     = "cervantiq"
}

variable "kms_key_arn" {
  description = "KMS key ARN for SSE-KMS encryption. Empty string falls back to SSE-S3 (AES256)."
  type        = string
  default     = ""
}

variable "access_logging_bucket" {
  description = "S3 bucket name for server access logging. Empty = disabled."
  type        = string
  default     = ""
}

variable "access_logging_prefix" {
  description = "Prefix for access log objects in the logging bucket."
  type        = string
  default     = "s3-access-logs/tfstate/"
}

variable "noncurrent_expiration_days" {
  description = "Days to retain noncurrent state file versions before deletion."
  type        = number
  default     = 90
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
