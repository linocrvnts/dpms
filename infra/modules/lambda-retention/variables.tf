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
  description = "Lambda memory in MB. 256 MB is sufficient for DB queries."
  type        = number
  default     = 256
}

variable "timeout" {
  description = "Lambda timeout in seconds. Retention scans may take a few minutes."
  type        = number
  default     = 300
}

variable "log_level" {
  description = "Application log level."
  type        = string
  default     = "info"
}

# ── Database ──────────────────────────────────────────────────────────────────

variable "database_url" {
  description = "PostgreSQL connection string. Use SSM parameter reference in production."
  type        = string
  sensitive   = true
}

# ── VPC (required for RDS access) ─────────────────────────────────────────────

variable "subnet_ids" {
  description = "Private subnet IDs for the Lambda function (must reach RDS)."
  type        = list(string)
}

variable "security_group_ids" {
  description = "Security group IDs for the Lambda function."
  type        = list(string)
}

# ── Retention behavior ────────────────────────────────────────────────────────

variable "dry_run" {
  description = "When true, the job previews actions without making changes. Set to false for live enforcement."
  type        = bool
  default     = true
}

# ── Schedule ──────────────────────────────────────────────────────────────────

variable "schedule_expression" {
  description = "EventBridge schedule expression. Default: daily at 2 AM UTC."
  type        = string
  default     = "cron(0 2 * * ? *)"
}

variable "schedule_time_utc" {
  description = "Human-readable schedule time (for documentation/tags only)."
  type        = string
  default     = "02:00 UTC"
}

# ── Dead-letter queue ─────────────────────────────────────────────────────────

variable "dlq_retention_seconds" {
  description = "Message retention period for the DLQ in seconds. Default 14 days."
  type        = number
  default     = 1209600
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
