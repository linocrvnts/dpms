# ─────────────────────────────────────────────────────────────────────────────
# sg-lambda-api — Security group for the Cervantiq API Lambda.
#
# The API Lambda runs inside a VPC to reach the RDS PostgreSQL instance.
# This security group controls its network access.
#
# Ingress:
#   - None. Lambda functions are invoked by the Lambda service, not via
#     inbound network connections. No ingress rules are needed.
#
# Egress:
#   - PostgreSQL (5432) to the RDS security group (or VPC CIDR as fallback).
#     This is the primary reason the Lambda is in a VPC.
#   - HTTPS (443) to 0.0.0.0/0 for AWS service endpoints:
#       - S3          (presigned URLs, event jobs, patient files)
#       - SSM         (CloudFront private key retrieval)
#       - CloudWatch  (logs, metrics)
#       - SES         (sync email delivery)
#       - KMS         (SSM SecureString decryption when using CMK)
#     In production, replace 0.0.0.0/0 with VPC endpoints for S3, SSM,
#     CloudWatch, and KMS to eliminate internet-bound traffic.
#
# Security Hub alignment:
#   - EC2.2:  Default SG is not used — dedicated SG per workload
#   - EC2.18: No unrestricted ingress on management ports
#   - EC2.19: No unrestricted ingress on non-management ports
#   - EC2.21: Ingress is fully closed (Lambda needs none)
#
# HIPAA:
#   - No inbound access to the Lambda network interface
#   - Database egress scoped to RDS SG when provided
#   - HTTPS egress required for AWS API calls (PHI in transit is TLS-encrypted)
# ─────────────────────────────────────────────────────────────────────────────

locals {
  sg_name = "${var.app_name}-lambda-api-sg-${var.environment}"
}

# ── Security Group ────────────────────────────────────────────────────────────

resource "aws_security_group" "lambda_api" {
  name        = local.sg_name
  description = "Security group for the Cervantiq API Lambda (${var.environment}). Egress-only: PostgreSQL + HTTPS."
  vpc_id      = var.vpc_id

  tags = merge(var.tags, {
    Name        = local.sg_name
    Environment = var.environment
    Purpose     = "api-lambda"
  })
}

# ── Egress: PostgreSQL to RDS ─────────────────────────────────────────────────
# When db_security_group_id is provided, egress is scoped to that SG.
# Otherwise, falls back to all destinations on the DB port (less restrictive).

resource "aws_vpc_security_group_egress_rule" "postgres_to_rds_sg" {
  count = var.db_security_group_id != "" ? 1 : 0

  security_group_id            = aws_security_group.lambda_api.id
  description                  = "PostgreSQL to RDS security group"
  ip_protocol                  = "tcp"
  from_port                    = var.db_port
  to_port                      = var.db_port
  referenced_security_group_id = var.db_security_group_id

  tags = { Name = "postgres-to-rds-sg" }
}

resource "aws_vpc_security_group_egress_rule" "postgres_fallback" {
  count = var.db_security_group_id == "" ? 1 : 0

  security_group_id = aws_security_group.lambda_api.id
  description       = "PostgreSQL to any destination (scope to RDS SG when available)"
  ip_protocol       = "tcp"
  from_port         = var.db_port
  to_port           = var.db_port
  cidr_ipv4         = "0.0.0.0/0"

  tags = { Name = "postgres-fallback" }
}

# ── Egress: HTTPS to AWS service endpoints ────────────────────────────────────
# S3, SSM, CloudWatch, SES, KMS. Replace with VPC endpoints in production.

resource "aws_vpc_security_group_egress_rule" "https" {
  security_group_id = aws_security_group.lambda_api.id
  description       = "HTTPS to AWS services (S3, SSM, CloudWatch, SES, KMS)"
  ip_protocol       = "tcp"
  from_port         = 443
  to_port           = 443
  cidr_ipv4         = "0.0.0.0/0"

  tags = { Name = "https-aws-services" }
}
