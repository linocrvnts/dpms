# Terraform State Backend — Prod Account

Bootstrap stack that creates the S3 bucket for Terraform remote state in the
**prod** AWS account (`ap-southeast-1`).

## Usage

```bash
cd infra/bootstrap/backend-prod

# Ensure your AWS credentials target the prod account
terraform init
terraform plan -out=tfplan
terraform apply tfplan

# Get the bucket name for backend.hcl files
terraform output bucket_name
```

## Important

- This stack uses **local state**. Keep `terraform.tfstate` safe after apply.
- State locking uses S3-native lock files (`use_lockfile = true`).
- See `modules/s3-tfstate-backend/` for the shared bucket configuration.
