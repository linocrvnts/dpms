output "bucket_name" {
  description = "S3 bucket name. Use as `bucket` in backend.hcl files."
  value       = aws_s3_bucket.tfstate.id
}

output "bucket_arn" {
  description = "S3 bucket ARN."
  value       = aws_s3_bucket.tfstate.arn
}
