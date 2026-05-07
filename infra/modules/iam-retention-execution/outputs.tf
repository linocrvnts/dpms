output "role_arn" {
  description = "IAM role ARN for the retention Lambda."
  value       = aws_iam_role.retention.arn
}

output "role_name" {
  description = "IAM role name."
  value       = aws_iam_role.retention.name
}
