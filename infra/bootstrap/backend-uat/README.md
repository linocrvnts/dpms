# Terraform State Backend — UAT Account

Bootstrap stack that creates the S3 bucket for Terraform remote state in the
**UAT** AWS account (`us-west-2`).

## Usage

```bash
cd infra/bootstrap/backend-uat

# Ensure your AWS credentials target the UAT account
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
