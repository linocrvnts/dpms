# gcdentalcare.ph hosted zone — from global/route53 output (primary_hosted_zone_id)
hosted_zone_id             = "Z09463632FUK5A7XA75L9"
assets_domain_name         = "assets.dev.gcdentalcare.ph"
patient_assets_domain_name = "patient-assets.dev.gcdentalcare.ph"
app_domain_name            = "dev.gcdentalcare.ph"
api_domain_name            = "api.dev.gcdentalcare.ph"

# VPC — replace with your actual VPC ID and private subnet IDs
vpc_id     = "vpc-01ae0efd5a66b2c8c"
subnet_ids = ["subnet-05696572c1b6dd165", "subnet-0292d02a7f001d85c"]

# CloudFront signed cookies — generate key pair:
#   openssl genrsa -out private_key.pem 2048
#   openssl rsa -pubout -in private_key.pem -out public_key.pem
# Pass via: terraform apply -var 'cloudfront_public_key_pem=file("public_key.pem")'
# Or set TF_VAR_cloudfront_public_key_pem in your environment.
cloudfront_public_key_pem = <<EOT
-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAjq5Qb5b4Oa0eGXt7yeou
M/31sKm+5j9zRPVKSE9SxhGSb0U4Vz8s8jkndKVctpXYsznrZLGla/CH5MH1U9l/
IoCPGOIYIAWL7SLOsUDPhDW0blyQZ8gFJ1y/K4dWtUUsHXCbYKFcTB0Lp33NQmvw
lcGuEhjR3GG3S5SWkDkNk0JXKDa3C7rtEJpRb/vV0mwWaYCI9SB357n1x/bwrrdo
ui35ze4TBIowCKwDty9LHdOLbab4ZqspbCKkVeEFyV0CLfPfAwHGvcaAMgJxdYjB
iXTPgO8RL98x2Rht6mgZTzo1GdcBsBLT5XcJyaXG+JxBxnYyfVtygQAQ3b3cdVVn
dQIDAQAB
-----END PUBLIC KEY-----
EOT
