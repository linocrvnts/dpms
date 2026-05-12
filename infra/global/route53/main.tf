# ─────────────────────────────────────────────────────────────────────────────
# Route53 — Global DNS hosted zones.
#
# This stack manages public hosted zones that span environments.
# Hosted zones live under /infra/global/ (not /infra/envs/) because:
#   - A domain is not environment-scoped infrastructure
#   - Multiple environments share the same parent domain
#   - Hosted zones are long-lived and rarely change
#
# The gcdentalcare.ph zone is shared by dev, uat, and internal.
# prod will use a separate domain (not yet purchased).
#
# IMPORTANT: This zone was created manually in the AWS console.
# It must be imported into Terraform state before running apply.
# See README.md for import instructions.
# ─────────────────────────────────────────────────────────────────────────────

provider "aws" {
  region = var.aws_region

  default_tags {
    tags = {
      Project   = var.app_name
      ManagedBy = "terraform"
    }
  }
}

# ── Primary public hosted zone (gcdentalcare.ph) ─────────────────────────────
# Shared by dev, uat, and internal environments.
# Each environment creates its own DNS records (A, AAAA, CNAME) within this zone.

resource "aws_route53_zone" "primary" {
  name = var.primary_domain_name

  lifecycle {
    prevent_destroy = true
  }

  tags = merge(var.tags, {
    Name = var.primary_domain_name
  })
}
