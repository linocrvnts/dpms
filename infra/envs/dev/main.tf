# ─────────────────────────────────────────────────────────────────────────────
# Cervantiq — Dev Environment
# ─────────────────────────────────────────────────────────────────────────────

terraform {
  required_version = ">= 1.5"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }

  # Remote state — configure via backend.hcl (run ./tf.sh init dev).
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
  environment = "dev"
}

# ── Data sources (used by IAM modules) ────────────────────────────────────────

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

# Default VPC security group — used as a replacement target during destroy
# so custom SGs can be deleted without waiting for Lambda ENI cleanup.
data "aws_security_group" "vpc_default" {
  vpc_id = var.vpc_id

  filter {
    name   = "group-name"
    values = ["default"]
  }
}

# ── Events Bucket ─────────────────────────────────────────────────────────────

module "events_bucket" {
  source = "../../modules/s3-event-jobs"

  bucket_name           = "${local.app_name}-event-jobs-storage-${local.environment}"
  environment           = local.environment
  force_destroy         = true
  jobs_retention_days   = 3
  failed_retention_days = 30

  tags = {
    CostCenter = "engineering"
  }
}

# ── Email Dispatch IAM Role ───────────────────────────────────────────────────

module "mailer_role" {
  source = "../../modules/iam-email-dispatch-execution"

  environment = local.environment
}

# ── Public Assets Bucket ──────────────────────────────────────────────────────

module "public_assets_bucket" {
  source = "../../modules/s3-public-assets"

  bucket_name        = "${local.app_name}-public-assets-storage-${local.environment}"
  environment        = local.environment
  force_destroy      = true
  skip_bucket_policy = true # CloudFront module manages the bucket policy

  cors_allowed_origins = [
    "https://dev.gcdentalcare.ph",
    "http://localhost:5173",
  ]
}

# ── Public Assets CloudFront ──────────────────────────────────────────────────

module "public_assets_cdn" {
  source = "../../modules/cloudfront-public-assets"

  providers = {
    aws           = aws
    aws.us_east_1 = aws.us_east_1
  }

  environment                               = "dev"
  assets_domain_name                        = var.assets_domain_name
  hosted_zone_id                            = var.hosted_zone_id
  public_assets_bucket_id                   = module.public_assets_bucket.bucket_id
  public_assets_bucket_arn                  = module.public_assets_bucket.bucket_arn
  public_assets_bucket_regional_domain_name = module.public_assets_bucket.bucket_regional_domain_name
}

# ── Frontend App Bucket (Vue SPA) ────────────────────────────────────────────

module "frontend_app_bucket" {
  source = "../../modules/s3-frontend-app"

  bucket_name        = "${local.app_name}-frontend-app-${local.environment}"
  environment        = local.environment
  force_destroy      = true
  skip_bucket_policy = true # CloudFront module manages the bucket policy
}

# ── Frontend App CloudFront ───────────────────────────────────────────────────

module "frontend_app_cdn" {
  source = "../../modules/cloudfront-frontend-app"

  providers = {
    aws           = aws
    aws.us_east_1 = aws.us_east_1
  }

  environment                          = "dev"
  app_domain_name                      = var.app_domain_name
  hosted_zone_id                       = var.hosted_zone_id
  frontend_bucket_id                   = module.frontend_app_bucket.bucket_id
  frontend_bucket_arn                  = module.frontend_app_bucket.bucket_arn
  frontend_bucket_regional_domain_name = module.frontend_app_bucket.bucket_regional_domain_name
}

# ── Patient Records Bucket (PHI) ─────────────────────────────────────────────

module "patient_files_bucket" {
  source = "../../modules/s3-patient-records"

  bucket_name        = "${local.app_name}-patient-records-storage-${local.environment}"
  environment        = local.environment
  force_destroy      = true
  skip_bucket_policy = true # CloudFront module manages the bucket policy

  cors_allowed_origins = [
    "https://dev.gcdentalcare.ph",
    "http://localhost:5173",
  ]
}

# ── Patient Assets CloudFront (PHI — signed cookies) ─────────────────────────

module "patient_assets_cdn" {
  source = "../../modules/cloudfront-patient-assets"

  providers = {
    aws           = aws
    aws.us_east_1 = aws.us_east_1
  }

  environment                               = "dev"
  patient_assets_domain_name                = var.patient_assets_domain_name
  hosted_zone_id                            = var.hosted_zone_id
  patient_files_bucket_id                   = module.patient_files_bucket.bucket_id
  patient_files_bucket_arn                  = module.patient_files_bucket.bucket_arn
  patient_files_bucket_regional_domain_name = module.patient_files_bucket.bucket_regional_domain_name
  cloudfront_public_key_pem                 = var.cloudfront_public_key_pem
}

# ── API Lambda Security Group ──────────────────────────────────────────────────
# Egress-only SG for the API Lambda running inside the VPC.
# Allows PostgreSQL to RDS and HTTPS to AWS service endpoints.

module "api_sg" {
  source = "../../modules/sg-api-lambda"

  environment = local.environment
  vpc_id      = var.vpc_id
}

# ── API Lambda IAM Role ────────────────────────────────────────────────────────
# Least-privilege role for the backend API Lambda.
#
# If the role already exists (created by deploy.sh), import before first apply:
#   terraform -chdir=infra/envs/dev import \
#     module.api_role.aws_iam_role.api \
#     ${local.app_name}-api-execution-role-${local.environment}

module "api_role" {
  source = "../../modules/iam-api-execution"

  environment              = "dev"
  public_assets_bucket_arn = module.public_assets_bucket.bucket_arn
  patient_files_bucket_arn = module.patient_files_bucket.bucket_arn
  events_bucket_arn        = module.events_bucket.bucket_arn

  # SSM permission removed — patient-assets cookies are now served by a
  # dedicated Lambda with its own role (patient_assets_role).
}

# ── API Lambda ─────────────────────────────────────────────────────────────────
# Single Lambda serving the full GraphQL schema, auth routes, and health check.
# 512 MB provides adequate CPU for Argon2id password hashing during login
# (Lambda scales CPU proportionally to memory).
#
# Import existing function before first apply (if created by deploy.sh):
#   terraform -chdir=infra/envs/dev import \
#     module.api_lambda.aws_lambda_function.api \
#     ${local.app_name}-api-${local.environment}

module "api_lambda" {
  source = "../../modules/lambda-api"

  environment        = "dev"
  iam_role_arn       = module.api_role.role_arn
  subnet_ids         = var.subnet_ids
  security_group_ids = [module.api_sg.security_group_id]

  replacement_security_group_ids = [data.aws_security_group.vpc_default.id]
}

# ── Patient Assets Lambda (no VPC) ────────────────────────────────────────────
# Standalone Node.js Lambda for CloudFront signed cookie issuance.
# Runs outside the VPC — only needs SSM (AWS API), not RDS.
# Build the zip first, then apply:
#   cd infra/functions/patient-assets-cookie-signer && ./build.sh
#   terraform -chdir=infra/envs/dev apply

module "patient_assets_role" {
  source = "../../modules/iam-patient-assets-execution"

  environment                  = "dev"
  patient_assets_ssm_param_arn = "arn:aws:ssm:${data.aws_region.current.name}:${data.aws_caller_identity.current.account_id}:parameter/${local.environment}/${local.app_name}/cloudfront/patient-assets/private-key"
  jwt_secret_ssm_param_arn     = "arn:aws:ssm:${data.aws_region.current.name}:${data.aws_caller_identity.current.account_id}:parameter/${local.environment}/${local.app_name}/auth/jwt-secret"
}

module "patient_assets_lambda" {
  source = "../../modules/lambda-patient-assets"

  environment       = local.environment
  iam_role_arn      = module.patient_assets_role.role_arn
  function_zip_path = "${path.module}/../../functions/patient-assets-cookie-signer/dist/function.zip"

  # Application environment variables
  jwt_secret_ssm_param              = "/${local.environment}/${local.app_name}/auth/jwt-secret"
  patient_assets_domain             = var.patient_assets_domain_name
  patient_assets_key_pair_id        = module.patient_assets_cdn.public_key_id
  patient_assets_private_key_param  = "/${local.environment}/${local.app_name}/cloudfront/patient-assets/private-key"
  patient_assets_cookie_ttl_seconds = 900
  patient_assets_cookie_domain      = ".gcdentalcare.ph"
  cors_origin                       = "https://dev.gcdentalcare.ph"
  auth_cookie_mode                  = "true"
}

# ── Email Dispatch Lambda ─────────────────────────────────────────────────────
#
# Import existing function before first apply:
#   terraform -chdir=infra/envs/dev import \
#     module.mailer_lambda.aws_lambda_function.mailer \
#     ${local.app_name}-email-dispatch-${local.environment}

module "mailer_lambda" {
  source = "../../modules/lambda-email-dispatch"

  environment       = local.environment
  iam_role_arn      = module.mailer_role.role_arn
  events_bucket_id  = module.events_bucket.bucket_id
  events_bucket_arn = module.events_bucket.bucket_arn
  ses_from_email    = "noreply@gcdentalcare.ph"
  ses_from_name     = "Cervantiq"
  ses_region        = var.aws_region
}

# ── Avatar Thumbnail IAM Role ─────────────────────────────────────────────────

module "thumbnail_role" {
  source = "../../modules/iam-avatar-thumbnail-execution"

  environment              = "dev"
  public_assets_bucket_arn = module.public_assets_bucket.bucket_arn
  patient_files_bucket_arn = module.patient_files_bucket.bucket_arn
}

# ── Avatar Thumbnail Lambda ───────────────────────────────────────────────────
#
# Generates 128×128 thumbnails for staff and patient avatars.
# Build the zip first, then apply:
#   cd infra/functions/avatar-thumbnail-generator && ./build.sh
#   terraform -chdir=infra/envs/dev apply

module "thumbnail_lambda" {
  source = "../../modules/lambda-avatar-thumbnail"

  environment              = "dev"
  function_zip_path        = "${path.module}/../../functions/avatar-thumbnail-generator/dist/function.zip"
  iam_role_arn             = module.thumbnail_role.role_arn
  public_assets_bucket_id  = module.public_assets_bucket.bucket_id
  public_assets_bucket_arn = module.public_assets_bucket.bucket_arn
  patient_files_bucket_id  = module.patient_files_bucket.bucket_id
  patient_files_bucket_arn = module.patient_files_bucket.bucket_arn
}

# ── HTTP API Gateway ──────────────────────────────────────────────────────────
# Routes all requests to the single API Lambda.
# Access logging enabled (Security Hub APIGateway.1/9).

module "api_gateway" {
  source = "../../modules/apigateway-http"

  environment = local.environment

  lambda_function_name = module.api_lambda.function_name
  lambda_invoke_arn    = module.api_lambda.invoke_arn

  # Patient assets Lambda — dedicated non-VPC Lambda for signed cookies
  enable_patient_assets_lambda        = true
  patient_assets_lambda_function_name = module.patient_assets_lambda.function_name
  patient_assets_lambda_invoke_arn    = module.patient_assets_lambda.invoke_arn

  cors_allow_origins = [
    "https://dev.gcdentalcare.ph",
    "http://localhost:5173",
  ]

  # Custom domain — ACM cert + Route53 managed by the module
  domain_name    = var.api_domain_name
  hosted_zone_id = var.hosted_zone_id
}
