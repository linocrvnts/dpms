# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — UAT Environment
# ─────────────────────────────────────────────────────────────────────────────
# Placeholder — configure when UAT infrastructure is provisioned.

terraform {
  required_version = ">= 1.5"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }

  # Remote state — configure via backend.hcl (run ./tf.sh init uat).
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
  environment = "uat"
}

# ── Data sources ──────────────────────────────────────────────────────────────

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# TODO: Add module declarations when UAT infrastructure is provisioned.
# Use infra/envs/dev/main.tf as a reference.
