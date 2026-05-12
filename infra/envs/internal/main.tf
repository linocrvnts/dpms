# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Internal Environment (gcdentalcare.ph)
# ─────────────────────────────────────────────────────────────────────────────

terraform {
  required_version = ">= 1.5"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }

  # Remote state — configure via backend.hcl (run ./tf.sh init internal).
  backend "s3" {}
}

provider "aws" {
  region = var.aws_region

  default_tags {
    tags = {
      Project     = local.app_name
      Environment = local.environment
      ManagedBy   = "terraform"
    }
  }
}

# CloudFront requires ACM certificates in us-east-1
provider "aws" {
  alias  = "us_east_1"
  region = "us-east-1"

  default_tags {
    tags = {
      Project     = local.app_name
      Environment = local.environment
      ManagedBy   = "terraform"
    }
  }
}

# ── Locals ─────────────────────────────────────────────────────────────────────

locals {
  app_name    = "cervantiq"
  environment = "internal"
}

# ── Data sources ──────────────────────────────────────────────────────────────

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# ── VPC ───────────────────────────────────────────────────────────────────────
# Terraform-managed VPC with private/public subnets, S3 endpoint, and flow logs.

module "vpc" {
  source = "../../modules/vpc-network"

  environment = local.environment

  # ┌─────────────────────┬────────────────┬───────┬──────────────────────────┐
  # │ Subnet              │ CIDR           │ Usable│ Purpose                  │
  # ├─────────────────────┼────────────────┼───────┼──────────────────────────┤
  # │ public-a            │ 10.1.0.0/27   │   27  │ Reserved (AZ-a)          │
  # │ public-b            │ 10.1.0.32/27  │   27  │ Reserved (AZ-b)          │
  # │ public-c            │ 10.1.0.64/27  │   27  │ Reserved (AZ-c)          │
  # │ private-a           │ 10.1.0.128/25 │  123  │ Lambda + RDS (AZ-a)      │
  # │ private-b           │ 10.1.1.0/25   │  123  │ Lambda + RDS (AZ-b)      │
  # │ private-c           │ 10.1.1.128/25 │  123  │ Lambda + RDS (AZ-c)      │
  # └─────────────────────┴────────────────┴───────┴──────────────────────────┘
  # Allocated: 3×/27 (96) + 3×/25 (384) = 480 of 512. 32 IPs unallocated.

  vpc_cidr           = "10.1.0.0/23"
  availability_zones = ["ap-southeast-1a", "ap-southeast-1b", "ap-southeast-1c"]

  private_subnet_cidrs = ["10.1.0.128/25", "10.1.1.0/25", "10.1.1.128/25"]
  public_subnet_cidrs  = ["10.1.0.0/27", "10.1.0.32/27", "10.1.0.64/27"]

  enable_flow_logs        = true
  flow_log_retention_days = 90
}

# ── API Lambda Security Group ─────────────────────────────────────────────────

module "api_sg" {
  source = "../../modules/sg-api-lambda"

  environment = local.environment
  vpc_id      = module.vpc.vpc_id
}
