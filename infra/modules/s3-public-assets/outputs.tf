output "bucket_id" {
  description = "The S3 bucket name."
  value       = aws_s3_bucket.public_assets.id
}

output "bucket_arn" {
  description = "The S3 bucket ARN."
  value       = aws_s3_bucket.public_assets.arn
}

output "bucket_regional_domain_name" {
  description = "Regional domain name — used as CloudFront origin."
  value       = aws_s3_bucket.public_assets.bucket_regional_domain_name
}
