# Bucket name includes the AWS account ID for global uniqueness.
# Get the actual name from: ./tf.sh output global/tfstate-backend
bucket       = "cervantiq-terraform-state-482881544215"
key          = "envs/internal/terraform.tfstate"
region       = "ap-southeast-1"
use_lockfile = true
encrypt      = true
