output "distribution_id" {
  description = "CloudFront distribution ID."
  value       = aws_cloudfront_distribution.assets.id
}

output "distribution_arn" {
  description = "CloudFront distribution ARN."
  value       = aws_cloudfront_distribution.assets.arn
}

output "distribution_domain_name" {
  description = "CloudFront distribution domain name (e.g., d1234.cloudfront.net)."
  value       = aws_cloudfront_distribution.assets.domain_name
}

output "assets_domain_name" {
  description = "Custom domain name for the assets CDN."
  value       = var.assets_domain_name
}

output "acm_certificate_arn" {
  description = "ACM certificate ARN (us-east-1)."
  value       = aws_acm_certificate.assets.arn
}
