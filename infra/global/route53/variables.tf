variable "app_name" {
  description = "Application short name."
  type        = string
  default     = "cervantiq"
}

variable "primary_domain_name" {
  description = "Primary domain name shared by dev, uat, and internal (e.g., gcdentalcare.ph)."
  type        = string

  validation {
    condition     = length(var.primary_domain_name) > 0 && can(regex("\\.", var.primary_domain_name))
    error_message = "primary_domain_name must be a valid domain (e.g., gcdentalcare.ph)."
  }
}

variable "aws_region" {
  description = "AWS region. Route53 is global but provider still needs a region."
  type        = string
  default     = "us-west-2"
}

variable "tags" {
  description = "Additional tags."
  type        = map(string)
  default     = {}
}
