# ─────────────────────────────────────────────────────────────────────────────
# GC Dental System — Internal Environment Outputs
# ─────────────────────────────────────────────────────────────────────────────

# ── VPC ───────────────────────────────────────────────────────────────────────

output "vpc_id" {
  description = "VPC ID."
  value       = module.vpc.vpc_id
}

output "private_subnet_ids" {
  description = "Private subnet IDs for Lambda and RDS."
  value       = module.vpc.private_subnet_ids
}

output "public_subnet_ids" {
  description = "Public subnet IDs."
  value       = module.vpc.public_subnet_ids
}

# ── Security Group ────────────────────────────────────────────────────────────

output "api_security_group_id" {
  description = "Security group ID for the API Lambda."
  value       = module.api_sg.security_group_id
}
