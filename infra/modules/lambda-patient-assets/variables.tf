# ─────────────────────────────────────────────────────────────────────────────
# lambda-patient-assets — Input variables.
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

variable "function_zip_path" {
  description = "Path to the function.zip built by build.sh."
  type        = string
}

variable "memory_size" {
  description = "Lambda memory in MB. 256 MB recommended — RSA-SHA1 signing is CPU-bound and Lambda allocates CPU proportionally to memory."
  type        = number
  default     = 256
}

variable "timeout" {
  description = "Lambda timeout in seconds."
  type        = number
  default     = 10
}

variable "log_level" {
  description = "Application log level."
  type        = string
  default     = "warn"
}

variable "log_retention_days" {
  description = "CloudWatch log retention in days."
  type        = number
  default     = 30
}

# ── Application environment variables ─────────────────────────────────────────

variable "jwt_secret_ssm_param" {
  description = "SSM parameter path for the JWT secret (e.g. /dev/<app_name>/auth/jwt-secret). Read at apply time."
  type        = string
}

variable "patient_assets_domain" {
  description = "CloudFront domain for patient assets (e.g. patient-assets.dev.gcdentalcare.ph)."
  type        = string
}

variable "patient_assets_key_pair_id" {
  description = "CloudFront public key ID for signed cookies."
  type        = string
}

variable "patient_assets_private_key_param" {
  description = "SSM parameter path for the CloudFront private key PEM."
  type        = string
}

variable "patient_assets_cookie_ttl_seconds" {
  description = "Cookie TTL in seconds."
  type        = number
  default     = 900
}

variable "patient_assets_cookie_domain" {
  description = "Cookie Domain attribute (e.g. .gcdentalcare.ph). Empty string omits the attribute."
  type        = string
  default     = ""
}

variable "cors_origin" {
  description = "Access-Control-Allow-Origin value."
  type        = string
  default     = "*"
}

variable "auth_cookie_mode" {
  description = "Set to 'true' to read JWT from cookie instead of Authorization header."
  type        = string
  default     = "false"
}

variable "s3_region" {
  description = "AWS region for the SSM client inside the Lambda."
  type        = string
  default     = "us-west-2"
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
