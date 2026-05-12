# ─────────────────────────────────────────────────────────────────────────────
# vpc-network — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "vpc_id" {
  description = "VPC ID. Pass to security group modules and any resource requiring vpc_id."
  value       = aws_vpc.main.id
}

output "vpc_cidr_block" {
  description = "VPC CIDR block."
  value       = aws_vpc.main.cidr_block
}

output "private_subnet_ids" {
  description = "Private subnet IDs. Pass to Lambda vpc_config.subnet_ids and RDS subnet group."
  value       = aws_subnet.private[*].id
}

output "public_subnet_ids" {
  description = "Public subnet IDs."
  value       = aws_subnet.public[*].id
}

output "private_route_table_id" {
  description = "Private route table ID. Useful for adding VPC endpoint routes."
  value       = aws_route_table.private.id
}

output "public_route_table_id" {
  description = "Public route table ID."
  value       = aws_route_table.public.id
}
