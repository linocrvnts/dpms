# ─────────────────────────────────────────────────────────────────────────────
# iam-api-execution — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "role_name" {
  description = "IAM role name for the API Lambda."
  value       = aws_iam_role.api.name
}

output "role_arn" {
  description = "IAM role ARN for the API Lambda. Pass as IAM_ROLE to deploy.sh."
  value       = aws_iam_role.api.arn
}

output "policy_name" {
  description = "Name of the inline IAM policy attached to the role."
  value       = aws_iam_role_policy.api.name
}
