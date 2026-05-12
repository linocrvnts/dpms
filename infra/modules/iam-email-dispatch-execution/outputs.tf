output "role_name" {
  description = "IAM role name for the email dispatch Lambda."
  value       = aws_iam_role.mailer.name
}

output "role_arn" {
  description = "IAM role ARN for the email dispatch Lambda. Pass as IAM_ROLE to deploy-mailer.sh."
  value       = aws_iam_role.mailer.arn
}

output "policy_name" {
  description = "Name of the inline IAM policy attached to the role."
  value       = aws_iam_role_policy.mailer.name
}
