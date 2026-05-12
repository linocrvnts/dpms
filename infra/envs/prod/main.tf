# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Prod Environment (External SaaS)
# ─────────────────────────────────────────────────────────────────────────────
# Placeholder — configure when prod infrastructure is provisioned.
# External domain not yet purchased.

terraform {
  required_version = ">= 1.5"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }

  # Remote state — configure via backend.hcl (run ./tf.sh init prod).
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
  environment = "prod"
}

# ── Data sources ──────────────────────────────────────────────────────────────

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# TODO: Add module declarations when prod infrastructure is provisioned.
# Use infra/envs/internal/main.tf as a reference.
