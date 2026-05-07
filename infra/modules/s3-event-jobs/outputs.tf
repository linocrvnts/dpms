output "bucket_id" {
  description = "The S3 bucket name."
  value       = aws_s3_bucket.events.id
}

output "bucket_arn" {
  description = "The S3 bucket ARN."
  value       = aws_s3_bucket.events.arn
}

output "bucket_regional_domain_name" {
  description = "The regional domain name of the bucket."
  value       = aws_s3_bucket.events.bucket_regional_domain_name
}
