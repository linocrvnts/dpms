# Terraform State Backend — Internal Account

Bootstrap stack that creates the S3 bucket for Terraform remote state in the
**internal** AWS account (`ap-southeast-1`).

## Usage

```bash
cd infra

# Ensure your AWS credentials target the internal account
./tf.sh init global/tfstate-backend-internal
./tf.sh plan global/tfstate-backend-internal
./tf.sh apply global/tfstate-backend-internal

# Get the bucket name for backend.hcl files
./tf.sh output global/tfstate-backend-internal
```

## Important

- This stack uses **local state**. Keep `terraform.tfstate` safe after apply.
- State locking uses S3-native lock files (`use_lockfile = true`).
- See `modules/s3-tfstate-backend/` for the shared bucket configuration.
