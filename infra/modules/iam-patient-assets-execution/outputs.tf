# ─────────────────────────────────────────────────────────────────────────────
# iam-patient-assets-execution — Outputs.
# ─────────────────────────────────────────────────────────────────────────────

output "role_name" {
  description = "IAM role name for the patient-assets Lambda."
  value       = aws_iam_role.patient_assets.name
}

output "role_arn" {
  description = "IAM role ARN for the patient-assets Lambda."
  value       = aws_iam_role.patient_assets.arn
}
