# ─────────────────────────────────────────────────────────────────────────────
# apigateway-http — HTTP API (API Gateway v2) for the Cervantiq backend.
#
# Routes:
#   GET  /health                        → health check (API Lambda)
#   GET  /graphql                       → GraphQL playground (API Lambda)
#   POST /graphql                       → GraphQL endpoint (API Lambda)
#   POST /auth/logout                   → cookie session clear (API Lambda)
#   POST /auth/patient-assets-cookies   → CloudFront signed cookies (Patient Assets Lambda)
#
# The patient-assets-cookies route points to a dedicated non-VPC Lambda
# when patient_assets_lambda_invoke_arn is set. This Lambda only needs
# JWT + SSM + RSA — no database access, no VPC.
#
# Custom domain (optional):
#   When domain_name is set, the module provisions:
#     - ACM certificate (regional, DNS-validated via Route53)
#     - API Gateway custom domain with TLS 1.2
#     - API mapping ($default stage → custom domain)
#     - Route53 A alias record
#
# CORS:
#   Handled by API Gateway's built-in CORS configuration, not by the
#   Lambda functions. This avoids duplicating CORS headers and ensures
#   preflight (OPTIONS) responses are served at the edge without invoking
#   Lambda.
#
# Security Hub alignment:
#   - APIGateway.1:  Access logging enabled (CloudWatch)
#   - APIGateway.2:  Stage configured (not applicable — HTTP API uses $default)
#   - APIGateway.3:  API Gateway v2 stages should have access logging — yes
#   - APIGateway.5:  Mutual TLS — not required (JWT auth at application layer)
#   - APIGateway.8:  Authorization — application-layer JWT, not API Gateway authorizers
#   - APIGateway.9:  Access logging on v2 — yes
#
# HIPAA:
#   - Access logging captures request metadata (no PHI in URLs/headers)
#   - TLS 1.2 enforced by API Gateway (not configurable — always TLS 1.2+)
#   - Custom domain enforces TLS 1.2 via security_policy
#   - Auth is enforced in Lambda, not at the gateway layer
# ─────────────────────────────────────────────────────────────────────────────

locals {
  api_name                   = "${var.app_name}-api-${var.environment}"
  has_domain                 = var.domain_name != ""
  has_hosted_zone            = var.hosted_zone_id != ""
  has_patient_assets_lambda  = var.enable_patient_assets_lambda
}

# ═════════════════════════════════════════════════════════════════════════════
# 1. HTTP API
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_apigatewayv2_api" "this" {
  name          = local.api_name
  protocol_type = "HTTP"
  description   = "${var.app_name} HTTP API (${var.environment})"

  cors_configuration {
    allow_origins     = var.cors_allow_origins
    allow_methods     = ["GET", "POST", "OPTIONS"]
    allow_headers     = ["content-type", "authorization"]
    allow_credentials = true
    max_age           = var.cors_max_age
  }

  tags = merge(var.tags, {
    Name        = local.api_name
    Environment = var.environment
  })
}

# ═════════════════════════════════════════════════════════════════════════════
# 2. CloudWatch Log Group for access logging (Security Hub APIGateway.1/9)
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_cloudwatch_log_group" "access_logs" {
  name              = "/aws/apigateway/${local.api_name}"
  retention_in_days = var.log_retention_days

  tags = merge(var.tags, {
    Name        = "${local.api_name}-access-logs"
    Environment = var.environment
  })
}

# ═════════════════════════════════════════════════════════════════════════════
# 3. Default Stage with access logging
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_apigatewayv2_stage" "default" {
  api_id      = aws_apigatewayv2_api.this.id
  name        = "$default"
  auto_deploy = true

  access_log_settings {
    destination_arn = aws_cloudwatch_log_group.access_logs.arn
    format = jsonencode({
      requestId      = "$context.requestId"
      ip             = "$context.identity.sourceIp"
      requestTime    = "$context.requestTime"
      httpMethod     = "$context.httpMethod"
      routeKey       = "$context.routeKey"
      status         = "$context.status"
      protocol       = "$context.protocol"
      responseLength = "$context.responseLength"
      integrationError = "$context.integrationErrorMessage"
      userAgent      = "$context.identity.userAgent"
    })
  }

  tags = merge(var.tags, {
    Name        = "${local.api_name}-default-stage"
    Environment = var.environment
  })
}

# ═════════════════════════════════════════════════════════════════════════════
# 4. Lambda Integration
# ═════════════════════════════════════════════════════════════════════════════

# Migration: consolidated from separate api_lambda + auth_lambda integrations
# into a single integration. The moved block renames api_lambda → lambda in
# state without a destroy/create cycle (avoids API Gateway 409 conflicts).
# Safe to remove after the next successful apply in all environments.

moved {
  from = aws_apigatewayv2_integration.api_lambda
  to   = aws_apigatewayv2_integration.lambda
}

resource "aws_apigatewayv2_integration" "lambda" {
  api_id                 = aws_apigatewayv2_api.this.id
  integration_type       = "AWS_PROXY"
  integration_uri        = var.lambda_invoke_arn
  integration_method     = "POST"
  payload_format_version = "2.0"
}

# ── Patient Assets Lambda integration (optional) ─────────────────────────────
# When configured, /auth/patient-assets-cookies routes to a dedicated
# non-VPC Lambda for lower latency and simpler networking.

resource "aws_apigatewayv2_integration" "patient_assets" {
  count = local.has_patient_assets_lambda ? 1 : 0

  api_id                 = aws_apigatewayv2_api.this.id
  integration_type       = "AWS_PROXY"
  integration_uri        = var.patient_assets_lambda_invoke_arn
  integration_method     = "POST"
  payload_format_version = "2.0"
}

# Removed: auth_lambda integration was transitional and has been consolidated
# into the single `lambda` integration above.

# ═════════════════════════════════════════════════════════════════════════════
# 5. Routes — all point to the single Lambda
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_apigatewayv2_route" "get_health" {
  api_id    = aws_apigatewayv2_api.this.id
  route_key = "GET /health"
  target    = "integrations/${aws_apigatewayv2_integration.lambda.id}"
}

resource "aws_apigatewayv2_route" "get_graphql" {
  api_id    = aws_apigatewayv2_api.this.id
  route_key = "GET /graphql"
  target    = "integrations/${aws_apigatewayv2_integration.lambda.id}"
}

resource "aws_apigatewayv2_route" "post_graphql" {
  api_id    = aws_apigatewayv2_api.this.id
  route_key = "POST /graphql"
  target    = "integrations/${aws_apigatewayv2_integration.lambda.id}"
}

resource "aws_apigatewayv2_route" "post_auth_logout" {
  api_id    = aws_apigatewayv2_api.this.id
  route_key = "POST /auth/logout"
  target    = "integrations/${aws_apigatewayv2_integration.lambda.id}"
}

resource "aws_apigatewayv2_route" "post_auth_patient_assets_cookies" {
  api_id    = aws_apigatewayv2_api.this.id
  route_key = "POST /auth/patient-assets-cookies"
  target    = local.has_patient_assets_lambda ? "integrations/${aws_apigatewayv2_integration.patient_assets[0].id}" : "integrations/${aws_apigatewayv2_integration.lambda.id}"
}

# Removed: post_auth_graphql route was transitional (only existed to keep
# the auth_lambda integration alive). Consolidated into the single Lambda.

# ═════════════════════════════════════════════════════════════════════════════
# 6. Lambda Permission — allow API Gateway to invoke the function
# ═════════════════════════════════════════════════════════════════════════════

moved {
  from = aws_lambda_permission.apigw_api_lambda
  to   = aws_lambda_permission.apigw_lambda
}

resource "aws_lambda_permission" "apigw_lambda" {
  statement_id  = "AllowAPIGatewayInvoke"
  action        = "lambda:InvokeFunction"
  function_name = var.lambda_function_name
  principal     = "apigateway.amazonaws.com"
  source_arn    = "${aws_apigatewayv2_api.this.execution_arn}/*/*"
}

# ── Patient Assets Lambda permission ──────────────────────────────────────────

resource "aws_lambda_permission" "apigw_patient_assets" {
  count = local.has_patient_assets_lambda ? 1 : 0

  statement_id  = "AllowAPIGatewayInvoke"
  action        = "lambda:InvokeFunction"
  function_name = var.patient_assets_lambda_function_name
  principal     = "apigateway.amazonaws.com"
  source_arn    = "${aws_apigatewayv2_api.this.execution_arn}/*/*"
}

# Note: the old aws_lambda_permission.apigw_auth_lambda is intentionally
# removed — Terraform will delete it. This is safe since the auth Lambda
# function is being decommissioned.

# ═════════════════════════════════════════════════════════════════════════════
# 7. ACM Certificate (regional — same region as the API)
# ═════════════════════════════════════════════════════════════════════════════
# API Gateway v2 custom domains require a regional ACM certificate
# (unlike CloudFront which requires us-east-1). DNS validation via Route53.

resource "aws_acm_certificate" "api" {
  count = local.has_domain ? 1 : 0

  domain_name       = var.domain_name
  validation_method = "DNS"

  lifecycle {
    create_before_destroy = true
  }

  tags = merge(var.tags, {
    Name        = var.domain_name
    Environment = var.environment
  })
}

resource "aws_route53_record" "cert_validation" {
  for_each = local.has_domain && local.has_hosted_zone ? {
    for dvo in aws_acm_certificate.api[0].domain_validation_options : dvo.domain_name => {
      name   = dvo.resource_record_name
      record = dvo.resource_record_value
      type   = dvo.resource_record_type
    }
  } : {}

  zone_id         = var.hosted_zone_id
  name            = each.value.name
  type            = each.value.type
  ttl             = 300
  records         = [each.value.record]
  allow_overwrite = true
}

resource "aws_acm_certificate_validation" "api" {
  count = local.has_domain && local.has_hosted_zone ? 1 : 0

  certificate_arn         = aws_acm_certificate.api[0].arn
  validation_record_fqdns = [for r in aws_route53_record.cert_validation : r.fqdn]
}

# ═════════════════════════════════════════════════════════════════════════════
# 8. Custom Domain + API Mapping + Route53
# ═════════════════════════════════════════════════════════════════════════════

resource "aws_apigatewayv2_domain_name" "this" {
  count       = local.has_domain ? 1 : 0
  domain_name = var.domain_name

  domain_name_configuration {
    certificate_arn = aws_acm_certificate_validation.api[0].certificate_arn
    endpoint_type   = "REGIONAL"
    security_policy = "TLS_1_2"
  }

  tags = merge(var.tags, {
    Name        = var.domain_name
    Environment = var.environment
  })

  depends_on = [aws_acm_certificate_validation.api]
}

resource "aws_apigatewayv2_api_mapping" "this" {
  count       = local.has_domain ? 1 : 0
  api_id      = aws_apigatewayv2_api.this.id
  domain_name = aws_apigatewayv2_domain_name.this[0].id
  stage       = aws_apigatewayv2_stage.default.id
}

resource "aws_route53_record" "api_a" {
  count   = local.has_domain && local.has_hosted_zone ? 1 : 0
  zone_id = var.hosted_zone_id
  name    = var.domain_name
  type    = "A"

  alias {
    name                   = aws_apigatewayv2_domain_name.this[0].domain_name_configuration[0].target_domain_name
    zone_id                = aws_apigatewayv2_domain_name.this[0].domain_name_configuration[0].hosted_zone_id
    evaluate_target_health = false
  }
}
