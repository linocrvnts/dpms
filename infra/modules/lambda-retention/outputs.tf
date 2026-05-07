output "function_name" {
  description = "Lambda function name."
  value       = aws_lambda_function.retention.function_name
}

output "function_arn" {
  description = "Lambda function ARN."
  value       = aws_lambda_function.retention.arn
}

output "invoke_arn" {
  description = "Lambda invoke ARN."
  value       = aws_lambda_function.retention.invoke_arn
}

output "dlq_arn" {
  description = "Dead-letter queue ARN."
  value       = aws_sqs_queue.dlq.arn
}

output "dlq_url" {
  description = "Dead-letter queue URL."
  value       = aws_sqs_queue.dlq.url
}

output "schedule_rule_arn" {
  description = "EventBridge schedule rule ARN."
  value       = aws_cloudwatch_event_rule.schedule.arn
}
