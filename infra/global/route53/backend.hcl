# Bucket name includes the AWS account ID for global uniqueness.
# Get the actual name from: ./tf.sh output global/tfstate-backend
bucket       = "cervantiq-terraform-state-ACCOUNT_ID"
key          = "global/route53/terraform.tfstate"
region       = "us-west-2"
use_lockfile = true
encrypt      = true
