output "primary_hosted_zone_id" {
  description = "Route53 hosted zone ID for the primary domain. Used by dev, uat, and internal."
  value       = aws_route53_zone.primary.zone_id
}

output "primary_hosted_zone_name" {
  description = "Domain name of the primary hosted zone."
  value       = aws_route53_zone.primary.name
}

output "primary_hosted_zone_name_servers" {
  description = "Name servers for the primary hosted zone. Must match the registrar's NS records."
  value       = aws_route53_zone.primary.name_servers
}
