# ─────────────────────────────────────────────────────────────────────────────
# vpc-network — Input variables.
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

# ── Network ───────────────────────────────────────────────────────────────────

variable "vpc_cidr" {
  description = "CIDR block for the VPC."
  type        = string
  default     = "10.0.0.0/16"
}

variable "availability_zones" {
  description = "List of availability zones for subnet placement. Must provide at least 2 for RDS multi-AZ."
  type        = list(string)

  validation {
    condition     = length(var.availability_zones) >= 2
    error_message = "At least 2 availability zones are required for RDS multi-AZ."
  }
}

variable "private_subnet_cidrs" {
  description = "CIDR blocks for private subnets (Lambda, RDS). One per availability zone."
  type        = list(string)

  validation {
    condition     = length(var.private_subnet_cidrs) >= 2
    error_message = "At least 2 private subnet CIDRs are required."
  }
}

variable "public_subnet_cidrs" {
  description = "CIDR blocks for public subnets. One per availability zone."
  type        = list(string)

  validation {
    condition     = length(var.public_subnet_cidrs) >= 1
    error_message = "At least 1 public subnet CIDR is required."
  }
}

# ── Flow Logs ─────────────────────────────────────────────────────────────────

variable "enable_flow_logs" {
  description = "Enable VPC Flow Logs to CloudWatch. Required for HIPAA compliance in production."
  type        = bool
  default     = true
}

variable "flow_log_retention_days" {
  description = "CloudWatch log group retention in days for VPC Flow Logs."
  type        = number
  default     = 90
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
