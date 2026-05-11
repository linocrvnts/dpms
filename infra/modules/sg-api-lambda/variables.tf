# ─────────────────────────────────────────────────────────────────────────────
# sg-lambda-api — Input variables.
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

# ── VPC ───────────────────────────────────────────────────────────────────────

variable "vpc_id" {
  description = "VPC ID where the security group will be created."
  type        = string
}

# ── Database ──────────────────────────────────────────────────────────────────

variable "db_port" {
  description = "PostgreSQL port for egress to RDS."
  type        = number
  default     = 5432
}

variable "db_security_group_id" {
  description = "Security group ID of the RDS instance. When set, egress is scoped to this SG instead of the full VPC CIDR. Recommended for production."
  type        = string
  default     = ""
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
