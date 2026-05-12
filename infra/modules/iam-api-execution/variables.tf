# ─────────────────────────────────────────────────────────────────────────────
# iam-api-execution — Input variables.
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

# ── S3 buckets ────────────────────────────────────────────────────────────────

variable "public_assets_bucket_arn" {
  description = "ARN of the public assets S3 bucket (avatars, branding)."
  type        = string
}

variable "patient_files_bucket_arn" {
  description = "ARN of the patient files S3 bucket (PHI — photos, attachments, x-rays)."
  type        = string
}

variable "events_bucket_arn" {
  description = "ARN of the events S3 bucket (mailer jobs). Empty string disables the S3 async email statements."
  type        = string
  default     = ""
}

variable "mailer_jobs_prefix" {
  description = "S3 prefix for mailer job payloads in the events bucket."
  type        = string
  default     = "mailer/jobs/"
}

# ── SSM (CloudFront signed cookies) ──────────────────────────────────────────

variable "patient_assets_ssm_param_arn" {
  description = "ARN of the SSM parameter containing the CloudFront private key for patient assets. Empty string disables the SSM statement."
  type        = string
  default     = ""
}

# ── KMS ───────────────────────────────────────────────────────────────────────

variable "kms_key_arn" {
  description = "Customer-managed KMS key ARN. When set, grants kms:Decrypt for SSM SecureString decryption. Not needed when SSM uses the default aws/ssm key."
  type        = string
  default     = ""
}

# ── VPC ───────────────────────────────────────────────────────────────────────

variable "enable_vpc" {
  description = "Whether the Lambda runs inside a VPC. When true, grants ec2:CreateNetworkInterface, DescribeNetworkInterfaces, DeleteNetworkInterface."
  type        = bool
  default     = true
}

# ── Tags ──────────────────────────────────────────────────────────────────────

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
