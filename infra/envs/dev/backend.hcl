# Bucket name includes the AWS account ID for global uniqueness.
# Get the actual name from: ./tf.sh output global/tfstate-backend
bucket       = "cervantiq-terraform-state-958428270806"
key          = "envs/dev/terraform.tfstate"
region       = "us-west-2"
use_lockfile = true
encrypt      = true
