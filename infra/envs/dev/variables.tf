variable "aws_region" {
  description = "AWS region for all resources."
  type        = string
  default     = "us-west-2"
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
  description = "Custom domain for the patient assets CDN (e.g., patient-assets.dev.gcdentalcare.ph)."
  type        = string
}

variable "app_domain_name" {
  description = "Custom domain for the frontend app (e.g., dev.gcdentalcare.ph)."
  type        = string
}

variable "vpc_id" {
  description = "VPC ID where the API Lambda runs. Used for the Lambda security group."
  type        = string
}

variable "subnet_ids" {
  description = "Private subnet IDs for Lambdas that need VPC access (RDS)."
  type        = list(string)
}

variable "cloudfront_public_key_pem" {
  description = "PEM-encoded public key for CloudFront signed cookies (patient assets)."
  type        = string
  sensitive   = true
}

variable "api_domain_name" {
  description = "Custom domain for the API Gateway (e.g., api.dev.gcdentalcare.ph)."
  type        = string
}
