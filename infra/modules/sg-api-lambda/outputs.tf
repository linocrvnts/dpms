# ─────────────────────────────────────────────────────────────────────────────
# sg-lambda-api — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "security_group_id" {
  description = "Security group ID for the API Lambda. Pass to the Lambda's vpc_config.security_group_ids."
  value       = aws_security_group.lambda_api.id
}

output "security_group_name" {
  description = "Security group name."
  value       = aws_security_group.lambda_api.name
}
