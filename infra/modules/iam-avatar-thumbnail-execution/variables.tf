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

variable "public_assets_bucket_arn" {
  description = "ARN of the PublicAssets S3 bucket (staff avatars)."
  type        = string
}

variable "patient_files_bucket_arn" {
  description = "ARN of the PatientFiles S3 bucket (patient avatars)."
  type        = string
}

variable "tags" {
  description = "Additional tags to apply to all resources."
  type        = map(string)
  default     = {}
}
