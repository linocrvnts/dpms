# ─────────────────────────────────────────────────────────────────────────────
# vpc-network — VPC, subnets, VPC endpoints, and flow logs for Cervantiq.
#
# Creates the foundational network for the dental system:
#   - VPC with DNS support and hostnames enabled
#   - Private subnets for Lambda and RDS (no direct internet access)
#   - Public subnets for future use (ALB, bastion, etc.)
#   - Internet Gateway for public subnet routing
#   - S3 Gateway Endpoint for private access to S3 without NAT
#   - VPC Flow Logs to CloudWatch (HIPAA audit trail)
#
# Subnet layout:
#   Private subnets — Lambda functions (API) and RDS. No inbound internet.
#   AWS service access via VPC endpoints (S3 Gateway Endpoint).
#
#   Public subnets — Internet-routable. No application workloads currently.
#
# Security Hub alignment:
#   - EC2.2:  Default SG locked down — no ingress or egress rules
#   - EC2.15: Public subnets do not auto-assign public IPs
#   - VPC.7:  Flow logs enabled by default
#
# HIPAA:
#   - VPC Flow Logs provide network audit trail
#   - Private subnets ensure Lambda/RDS have no direct internet exposure
#   - S3 access via Gateway Endpoint stays within the AWS network
# ─────────────────────────────────────────────────────────────────────────────

locals {
  name_prefix = "${var.app_name}-network"
}

# ── VPC ───────────────────────────────────────────────────────────────────────

resource "aws_vpc" "main" {
  cidr_block           = var.vpc_cidr
  enable_dns_support   = true
  enable_dns_hostnames = true

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-vpc-${var.environment}"
    Environment = var.environment
    Purpose     = "network"
  })
}

# ── Default Security Group — locked down (EC2.2) ─────────────────────────────
# AWS creates a default SG with allow-all ingress/egress from itself.
# Security Hub EC2.2 requires it to restrict all traffic.
# We adopt it into Terraform and strip all rules. Workloads use dedicated SGs
# (e.g., sg-api-lambda).

resource "aws_default_security_group" "default" {
  vpc_id = aws_vpc.main.id

  # No ingress or egress blocks = all rules removed.

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-default-sg-restricted-${var.environment}"
    Environment = var.environment
    Purpose     = "locked-down-default"
  })
}

# ── Internet Gateway ──────────────────────────────────────────────────────────
# Required for public subnet internet routing.

resource "aws_internet_gateway" "main" {
  vpc_id = aws_vpc.main.id

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-igw-${var.environment}"
    Environment = var.environment
  })
}

# ── Public Subnets ────────────────────────────────────────────────────────────
# Internet-routable subnets. No application workloads currently.

resource "aws_subnet" "public" {
  count = length(var.public_subnet_cidrs)

  vpc_id                  = aws_vpc.main.id
  cidr_block              = var.public_subnet_cidrs[count.index]
  availability_zone       = var.availability_zones[count.index]
  map_public_ip_on_launch = false

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-public-${var.availability_zones[count.index]}-${var.environment}"
    Environment = var.environment
    Tier        = "public"
  })
}

# ── Public Route Table ────────────────────────────────────────────────────────

resource "aws_route_table" "public" {
  vpc_id = aws_vpc.main.id

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-public-rt-${var.environment}"
    Environment = var.environment
    Tier        = "public"
  })
}

resource "aws_route" "public_internet" {
  route_table_id         = aws_route_table.public.id
  destination_cidr_block = "0.0.0.0/0"
  gateway_id             = aws_internet_gateway.main.id
}

resource "aws_route_table_association" "public" {
  count = length(var.public_subnet_cidrs)

  subnet_id      = aws_subnet.public[count.index].id
  route_table_id = aws_route_table.public.id
}

# ── Private Subnets ───────────────────────────────────────────────────────────
# Lambda functions and RDS live here. AWS service access via VPC endpoints.

resource "aws_subnet" "private" {
  count = length(var.private_subnet_cidrs)

  vpc_id            = aws_vpc.main.id
  cidr_block        = var.private_subnet_cidrs[count.index]
  availability_zone = var.availability_zones[count.index]

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-private-${var.availability_zones[count.index]}-${var.environment}"
    Environment = var.environment
    Tier        = "private"
  })
}

# ── Private Route Table ────────────────────────────────────────────────────────
# Single route table shared by all private subnets. No default route — private
# subnets have no internet access. AWS service access via VPC endpoints.

resource "aws_route_table" "private" {
  vpc_id = aws_vpc.main.id

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-private-rt-${var.environment}"
    Environment = var.environment
    Tier        = "private"
  })
}

resource "aws_route_table_association" "private" {
  count = length(var.private_subnet_cidrs)

  subnet_id      = aws_subnet.private[count.index].id
  route_table_id = aws_route_table.private.id
}

# ── S3 Gateway Endpoint ──────────────────────────────────────────────────────
# Gateway endpoint for S3 — free, no NAT required. Routes added to both
# public and private route tables so all subnets can reach S3 natively.

resource "aws_vpc_endpoint" "s3" {
  vpc_id       = aws_vpc.main.id
  service_name = "com.amazonaws.${data.aws_region.current.name}.s3"

  vpc_endpoint_type = "Gateway"

  route_table_ids = [
    aws_route_table.public.id,
    aws_route_table.private.id,
  ]

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-s3-endpoint-${var.environment}"
    Environment = var.environment
  })
}

data "aws_region" "current" {}

# ── VPC Flow Logs ─────────────────────────────────────────────────────────────
# Network audit trail. Required for HIPAA compliance.

resource "aws_cloudwatch_log_group" "flow_logs" {
  count = var.enable_flow_logs ? 1 : 0

  name              = "/aws/vpc/${local.name_prefix}-flow-logs-${var.environment}"
  retention_in_days = var.flow_log_retention_days

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-flow-logs-${var.environment}"
    Environment = var.environment
  })
}

resource "aws_iam_role" "flow_logs" {
  count = var.enable_flow_logs ? 1 : 0

  name = "${var.app_name}-network-flow-logs-role-${var.environment}"

  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Effect = "Allow"
        Principal = {
          Service = "vpc-flow-logs.amazonaws.com"
        }
        Action = "sts:AssumeRole"
      }
    ]
  })

  tags = merge(var.tags, {
    Name        = "${var.app_name}-network-flow-logs-role-${var.environment}"
    Environment = var.environment
  })
}

resource "aws_iam_role_policy" "flow_logs" {
  count = var.enable_flow_logs ? 1 : 0

  name = "flow-logs-cloudwatch"
  role = aws_iam_role.flow_logs[0].id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Effect = "Allow"
        Action = [
          "logs:CreateLogGroup",
          "logs:CreateLogStream",
          "logs:PutLogEvents",
          "logs:DescribeLogGroups",
          "logs:DescribeLogStreams",
        ]
        Resource = "${aws_cloudwatch_log_group.flow_logs[0].arn}:*"
      }
    ]
  })
}

resource "aws_flow_log" "main" {
  count = var.enable_flow_logs ? 1 : 0

  vpc_id               = aws_vpc.main.id
  traffic_type         = "ALL"
  log_destination_type = "cloud-watch-logs"
  log_destination      = aws_cloudwatch_log_group.flow_logs[0].arn
  iam_role_arn         = aws_iam_role.flow_logs[0].arn

  tags = merge(var.tags, {
    Name        = "${local.name_prefix}-flow-log-${var.environment}"
    Environment = var.environment
  })
}
