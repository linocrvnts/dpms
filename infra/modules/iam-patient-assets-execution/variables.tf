# ─────────────────────────────────────────────────────────────────────────────
# iam-patient-assets-execution — Input variables.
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

# ── SSM (CloudFront signed cookies) ──────────────────────────────────────────

variable "patient_assets_ssm_param_arn" {
  description = "ARN of the SSM parameter containing the CloudFront private key. Empty string disables the SSM statement."
  type        = string
  default     = ""
}

variable "jwt_secret_ssm_param_arn" {
  description = "ARN of the SSM parameter containing the JWT secret. Empty string skips this permission."
  type        = string
  default     = ""
}

# ── KMS ───────────────────────────────────────────────────────────────────────

variable "kms_key_arn" {
  description = "Customer-managed KMS key ARN for SSM SecureString decryption. Not needed when SSM uses the default aws/ssm key."
  type        = string
  default     = ""
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
