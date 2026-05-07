# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-patient-assets — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "distribution_id" {
  description = "CloudFront distribution ID."
  value       = aws_cloudfront_distribution.patient_assets.id
}

output "distribution_arn" {
  description = "CloudFront distribution ARN."
  value       = aws_cloudfront_distribution.patient_assets.arn
}

output "distribution_domain_name" {
  description = "CloudFront distribution domain name (e.g., d1234.cloudfront.net)."
  value       = aws_cloudfront_distribution.patient_assets.domain_name
}

output "patient_assets_domain_name" {
  description = "Custom domain name for the patient assets CDN."
  value       = var.patient_assets_domain_name
}

output "acm_certificate_arn" {
  description = "ACM certificate ARN (us-east-1)."
  value       = aws_acm_certificate.patient_assets.arn
}

output "key_group_id" {
  description = "CloudFront key group ID. Reference this when rotating keys."
  value       = aws_cloudfront_key_group.patient_assets.id
}

output "public_key_id" {
  description = "CloudFront public key ID. The backend needs this to generate signed cookies."
  value       = aws_cloudfront_public_key.patient_assets.id
}
