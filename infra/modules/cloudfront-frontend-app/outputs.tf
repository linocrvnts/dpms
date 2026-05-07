# ─────────────────────────────────────────────────────────────────────────────
# cloudfront-frontend-app — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "distribution_id" {
  description = "CloudFront distribution ID. Used for cache invalidation after deploys."
  value       = aws_cloudfront_distribution.frontend.id
}

output "distribution_arn" {
  description = "CloudFront distribution ARN."
  value       = aws_cloudfront_distribution.frontend.arn
}

output "distribution_domain_name" {
  description = "CloudFront distribution domain name (e.g., d1234.cloudfront.net)."
  value       = aws_cloudfront_distribution.frontend.domain_name
}

output "app_domain_name" {
  description = "Custom domain name for the frontend app."
  value       = var.app_domain_name
}

output "acm_certificate_arn" {
  description = "ACM certificate ARN (us-east-1)."
  value       = aws_acm_certificate.frontend.arn
}
