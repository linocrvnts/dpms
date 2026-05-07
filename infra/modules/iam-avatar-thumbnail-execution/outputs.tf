output "role_arn" {
  description = "IAM role ARN for the avatar thumbnail Lambda."
  value       = aws_iam_role.thumbnail.arn
}

output "role_name" {
  description = "IAM role name."
  value       = aws_iam_role.thumbnail.name
}
