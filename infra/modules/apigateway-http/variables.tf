# ─────────────────────────────────────────────────────────────────────────────
# apigateway-http — Input variables.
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

# ── Lambda function ───────────────────────────────────────────────────────────

variable "lambda_function_name" {
  description = "Lambda function name."
  type        = string
}

variable "lambda_invoke_arn" {
  description = "Lambda invoke ARN."
  type        = string
}

# ── Patient Assets Lambda (optional) ──────────────────────────────────────────

variable "patient_assets_lambda_function_name" {
  description = "Patient assets Lambda function name. When set, /auth/patient-assets-cookies routes to this Lambda instead of the main one."
  type        = string
  default     = ""
}

variable "patient_assets_lambda_invoke_arn" {
  description = "Patient assets Lambda invoke ARN."
  type        = string
  default     = ""
}

variable "enable_patient_assets_lambda" {
  description = "Whether to route /auth/patient-assets-cookies to a dedicated Lambda. When true, patient_assets_lambda_* variables are required."
  type        = bool
  default     = false
}

# ── CORS ──────────────────────────────────────────────────────────────────────

variable "cors_allow_origins" {
  description = "Allowed origins for CORS. Must be explicit (not '*') when allow_credentials is true."
  type        = list(string)
}

variable "cors_max_age" {
  description = "CORS preflight cache duration in seconds."
  type        = number
  default     = 7200
}

# ── Access logging ────────────────────────────────────────────────────────────

variable "log_retention_days" {
  description = "CloudWatch log retention in days for access logs."
  type        = number
  default     = 30
}

# ── Custom domain (optional) ──────────────────────────────────────────────────

variable "domain_name" {
  description = "Custom domain name for the API (e.g., api.dev.gcdentalcare.ph). Empty = no custom domain."
  type        = string
  default     = ""
}

variable "hosted_zone_id" {
  description = "Route53 hosted zone ID for DNS validation and alias records. Required when domain_name is set."
  type        = string
  default     = ""
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
