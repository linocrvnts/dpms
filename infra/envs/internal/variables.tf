variable "aws_region" {
  description = "AWS region for all resources."
  type        = string
  default     = "ap-southeast-1"
}

variable "hosted_zone_id" {
  description = "Route53 hosted zone ID for gcdentalcare.ph. From global/route53 output (primary_hosted_zone_id)."
  type        = string
}

variable "assets_domain_name" {
  description = "Custom domain for the public assets CDN (e.g., assets.gcdentalcare.ph)."
  type        = string
}

variable "patient_assets_domain_name" {
  description = "Custom domain for the patient assets CDN (e.g., patient-assets.gcdentalcare.ph)."
  type        = string
}

variable "app_domain_name" {
  description = "Custom domain for the frontend app (e.g., app.gcdentalcare.ph)."
  type        = string
}

variable "api_domain_name" {
  description = "Custom domain for the API Gateway (e.g., api.gcdentalcare.ph)."
  type        = string
}

variable "cloudfront_public_key_pem" {
  description = "PEM-encoded public key for CloudFront signed cookies (patient assets)."
  type        = string
  sensitive   = true
}
