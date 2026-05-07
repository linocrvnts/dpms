terraform {
  required_version = ">= 1.6"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }

  # Remote state — configure via backend.hcl (run ./tf.sh init global/route53).
  # Uncomment the block below after bootstrapping global/tfstate-backend.
  # backend "s3" {}
}
