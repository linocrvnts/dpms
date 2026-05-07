# Terraform State Backend — Dev Account

Bootstrap stack that creates the S3 bucket for Terraform remote state in the
**dev** AWS account (`us-west-2`).

## Usage

```bash
cd infra

# Ensure your AWS credentials target the dev account
./tf.sh init global/tfstate-backend-dev
./tf.sh plan global/tfstate-backend-dev
./tf.sh apply global/tfstate-backend-dev

# Get the bucket name for backend.hcl files
./tf.sh output global/tfstate-backend-dev
```

## Important

- This stack uses **local state**. Keep `terraform.tfstate` safe after apply.
- State locking uses S3-native lock files (`use_lockfile = true`).
- See `modules/s3-tfstate-backend/` for the shared bucket configuration.
