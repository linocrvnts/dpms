# ─────────────────────────────────────────────────────────────────────────────
# lambda-patient-assets — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "function_name" {
  description = "Lambda function name."
  value       = aws_lambda_function.patient_assets.function_name
}

output "function_arn" {
  description = "Lambda function ARN."
  value       = aws_lambda_function.patient_assets.arn
}

output "invoke_arn" {
  description = "Lambda invoke ARN (for API Gateway integration)."
  value       = aws_lambda_function.patient_assets.invoke_arn
}
