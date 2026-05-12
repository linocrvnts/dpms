output "bucket_id" {
  description = "The S3 bucket name."
  value       = aws_s3_bucket.patient_files.id
}

output "bucket_arn" {
  description = "The S3 bucket ARN. Used in IAM policies for the API Lambda."
  value       = aws_s3_bucket.patient_files.arn
}

output "bucket_regional_domain_name" {
  description = "Regional domain name — used as CloudFront origin."
  value       = aws_s3_bucket.patient_files.bucket_regional_domain_name
}
