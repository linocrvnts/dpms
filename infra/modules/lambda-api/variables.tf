# ─────────────────────────────────────────────────────────────────────────────
# lambda-api — Input variables.
# ─────────────────────────────────────────────────────────────────────────────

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
  description = "Lambda memory in MB. Default 512 — provides adequate CPU for Argon2id password hashing (Lambda scales CPU with memory)."
  type        = number
  default     = 512
}

variable "timeout" {
  description = "Lambda timeout in seconds."
  type        = number
  default     = 30
}

variable "log_level" {
  description = "Application log level."
  type        = string
  default     = "warn"
}

# ── VPC ───────────────────────────────────────────────────────────────────────

variable "subnet_ids" {
  description = "Private subnet IDs for the Lambda (RDS access)."
  type        = list(string)
}

variable "security_group_ids" {
  description = "Security group IDs for the Lambda."
  type        = list(string)
}

variable "replacement_security_group_ids" {
  description = "Security group IDs to assign to Lambda ENIs during destroy, allowing the custom SG to be deleted without waiting for ENI cleanup."
  type        = list(string)
  default     = []
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
