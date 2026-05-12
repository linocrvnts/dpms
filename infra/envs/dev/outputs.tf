output "events_bucket_name" {
  description = "The events bucket name. Set as EVENTS_BUCKET in .env.dev."
  value       = module.events_bucket.bucket_id
}

output "events_bucket_arn" {
  description = "The events bucket ARN. Used in IAM policies."
  value       = module.events_bucket.bucket_arn
}

output "mailer_role_arn" {
  description = "IAM role ARN for the mailer Lambda. Pass as IAM_ROLE to deploy-mailer.sh."
  value       = module.mailer_role.role_arn
}

output "api_role_arn" {
  description = "IAM role ARN for the API Lambda. Pass as IAM_ROLE to deploy.sh."
  value       = module.api_role.role_arn
}

output "api_security_group_id" {
  description = "Security group ID for the API Lambda. Pass to the Lambda's vpc_config.security_group_ids."
  value       = module.api_sg.security_group_id
}

output "api_function_name" {
  description = "API Lambda function name."
  value       = module.api_lambda.function_name
}

output "api_function_arn" {
  description = "API Lambda function ARN."
  value       = module.api_lambda.function_arn
}

output "api_invoke_arn" {
  description = "API Lambda invoke ARN. Wire to API Gateway routes."
  value       = module.api_lambda.invoke_arn
}

output "public_assets_bucket_name" {
  description = "Public assets bucket name. Set as S3_BUCKET in .env.dev."
  value       = module.public_assets_bucket.bucket_id
}

output "frontend_app_bucket_name" {
  description = "Frontend app bucket name. Deploy target for `npm run build` output."
  value       = module.frontend_app_bucket.bucket_id
}

output "frontend_app_bucket_arn" {
  description = "Frontend app bucket ARN. Used in CloudFront and deploy IAM policies."
  value       = module.frontend_app_bucket.bucket_arn
}

output "patient_files_bucket_name" {
  description = "Patient files bucket name (PHI)."
  value       = module.patient_files_bucket.bucket_id
}

output "patient_files_bucket_arn" {
  description = "Patient files bucket ARN. Used in API Lambda IAM policy."
  value       = module.patient_files_bucket.bucket_arn
}

output "cdn_domain_name" {
  description = "Public assets CDN custom domain. Set as CDN_DOMAIN in .env.dev."
  value       = "https://${module.public_assets_cdn.assets_domain_name}"
}

output "patient_assets_cdn_domain_name" {
  description = "Patient assets CDN custom domain. Set as PATIENT_ASSETS_CDN_DOMAIN in .env.dev."
  value       = "https://${module.patient_assets_cdn.patient_assets_domain_name}"
}

output "patient_assets_cloudfront_distribution_id" {
  description = "Patient assets CloudFront distribution ID."
  value       = module.patient_assets_cdn.distribution_id
}

output "patient_assets_cloudfront_public_key_id" {
  description = "CloudFront public key ID. Backend needs this to generate signed cookies."
  value       = module.patient_assets_cdn.public_key_id
}

output "cloudfront_distribution_id" {
  description = "CloudFront distribution ID for cache invalidation."
  value       = module.public_assets_cdn.distribution_id
}

output "mailer_function_name" {
  description = "Mailer Lambda function name."
  value       = module.mailer_lambda.function_name
}

output "mailer_function_arn" {
  description = "Mailer Lambda function ARN."
  value       = module.mailer_lambda.function_arn
}

# ── API Gateway ───────────────────────────────────────────────────────────────

output "api_gateway_id" {
  description = "API Gateway HTTP API ID."
  value       = module.api_gateway.api_id
}

output "api_gateway_endpoint" {
  description = "API Gateway default endpoint URL. Use for testing before custom domain is configured."
  value       = module.api_gateway.api_endpoint
}

output "api_gateway_execution_arn" {
  description = "API Gateway execution ARN."
  value       = module.api_gateway.execution_arn
}

output "api_gateway_custom_domain" {
  description = "API Gateway custom domain name. Set as API_DOMAIN in .env.dev."
  value       = module.api_gateway.custom_domain_name
}

output "api_gateway_acm_certificate_arn" {
  description = "ACM certificate ARN for the API Gateway custom domain."
  value       = module.api_gateway.acm_certificate_arn
}

# ── Frontend App CloudFront ───────────────────────────────────────────────────

output "frontend_app_cdn_distribution_id" {
  description = "Frontend app CloudFront distribution ID. Used for cache invalidation after deploys."
  value       = module.frontend_app_cdn.distribution_id
}

output "frontend_app_cdn_domain_name" {
  description = "Frontend app custom domain."
  value       = "https://${module.frontend_app_cdn.app_domain_name}"
}

output "frontend_app_cdn_acm_certificate_arn" {
  description = "ACM certificate ARN for the frontend app CloudFront distribution."
  value       = module.frontend_app_cdn.acm_certificate_arn
}
