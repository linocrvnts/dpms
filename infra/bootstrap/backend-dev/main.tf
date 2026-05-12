# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Terraform State Backend (Dev Account)
#
# Bootstrap stack for the dev AWS account. Creates the S3 bucket used as the
# remote backend for envs/dev/ and other stacks in this account.
#
# This stack uses local state — it cannot store its own state in the bucket
# it creates. Keep the resulting terraform.tfstate safe.
#
# Usage:
#   ./tf.sh init global/tfstate-backend-dev
#   ./tf.sh plan global/tfstate-backend-dev
#   ./tf.sh apply global/tfstate-backend-dev
# ─────────────────────────────────────────────────────────────────────────────

terraform {
  required_version = ">= 1.10"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }

  # Local state only — this stack bootstraps the remote backend.
}

provider "aws" {
  region = "us-west-2"

  default_tags {
    tags = {
      Project   = local.app_name
      ManagedBy = "terraform"
      Purpose   = "tfstate-backend"
    }
  }
}

locals {
  app_name = "cervantiq"
}

module "tfstate" {
  source = "../../modules/s3-tfstate-backend"
}

output "bucket_name" {
  description = "S3 bucket name. Use as `bucket` in backend.hcl files."
  value       = module.tfstate.bucket_name
}

output "bucket_arn" {
  description = "S3 bucket ARN."
  value       = module.tfstate.bucket_arn
}

output "backend_config" {
  description = "Copy this into your backend.hcl files."
  value       = <<-EOT
    bucket       = "${module.tfstate.bucket_name}"
    region       = "us-west-2"
    use_lockfile = true
    encrypt      = true
  EOT
}
