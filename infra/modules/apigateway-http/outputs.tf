# ─────────────────────────────────────────────────────────────────────────────
# apigateway-http — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "api_id" {
  description = "API Gateway HTTP API ID."
  value       = aws_apigatewayv2_api.this.id
}

output "api_endpoint" {
  description = "API Gateway default endpoint URL (e.g., https://{id}.execute-api.{region}.amazonaws.com)."
  value       = aws_apigatewayv2_api.this.api_endpoint
}

output "execution_arn" {
  description = "API Gateway execution ARN. Used in Lambda permission source_arn."
  value       = aws_apigatewayv2_api.this.execution_arn
}

output "stage_id" {
  description = "Default stage ID."
  value       = aws_apigatewayv2_stage.default.id
}

output "custom_domain_name" {
  description = "Custom domain name (empty if not configured)."
  value       = var.domain_name
}

output "acm_certificate_arn" {
  description = "ACM certificate ARN (regional). Empty if no custom domain."
  value       = local.has_domain ? aws_acm_certificate.api[0].arn : ""
}

output "access_log_group_name" {
  description = "CloudWatch log group name for access logs."
  value       = aws_cloudwatch_log_group.access_logs.name
}

output "access_log_group_arn" {
  description = "CloudWatch log group ARN for access logs."
  value       = aws_cloudwatch_log_group.access_logs.arn
}
