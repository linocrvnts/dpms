# cloudfront-patient-assets

CloudFront distribution for PHI patient files with signed cookie access control.

## Architecture

```
Browser  → https://patient-assets.gcdentalcare.ph  (signed cookie)
         → CloudFront  (validates cookie via key group)
         → private S3  (PatientFiles bucket via OAC)
```

## How Signed Cookies Work

1. **User authenticates** with the backend (JWT).
2. **Backend authorizes** access to patient data (role check + audit log).
3. **Backend issues CloudFront signed cookies** scoped to `/patient-avatars/*` with a short expiry (e.g., 15–60 minutes).
4. **Browser sends cookies** with every request to `patient-assets.gcdentalcare.ph`.
5. **CloudFront validates** the cookie signature using the registered public key.
6. **If valid**, CloudFront fetches the object from S3 via OAC and serves it.
7. **If invalid or expired**, CloudFront returns 403 Forbidden.

## How S3 Is Protected

- **Block Public Access** is enabled on the bucket (all four settings).
- **Bucket policy** allows only `s3:GetObject` from `cloudfront.amazonaws.com`, scoped to this specific distribution's ARN via `aws:SourceArn`.
- **Deny non-TLS** statement blocks any unencrypted access.
- **No public URLs** — the bucket is not publicly accessible.
- **OAC (not OAI)** — uses SigV4 signing, supports KMS-encrypted buckets.

## How Caching Works Safely

- **Cache key** is path-only. Cookies are NOT included in the cache key.
- **Signed cookie validation** happens at the CloudFront edge BEFORE the cache lookup. An invalid cookie never reaches the cache.
- **Same object, different users** share the same cache entry — this is safe because the cookie grants access to a path prefix, not a specific user's cache.
- **Cache TTL** defaults to 24 hours. Patient photos rarely change, so high cache hit rates are expected.
- **Compression** (gzip + brotli) is enabled for bandwidth savings.

## Prerequisites

### 1. Generate RSA Key Pair

```bash
openssl genrsa -out private_key.pem 2048
openssl rsa -pubout -in private_key.pem -out public_key.pem
```

### 2. Store Private Key in Secrets Manager

```bash
aws secretsmanager create-secret \
  --name "cervantiq/patient-assets/cloudfront-private-key-${ENVIRONMENT}" \
  --secret-string file://private_key.pem
```

The backend reads this secret at runtime to sign cookies.

### 3. Pass Public Key to Terraform

```hcl
# In terraform.tfvars or via -var
cloudfront_public_key_pem = file("public_key.pem")
```

Or use a data source to read from Secrets Manager / SSM Parameter Store.

## Usage

```hcl
module "patient_assets_cdn" {
  source = "../../modules/cloudfront-patient-assets"

  providers = {
    aws           = aws
    aws.us_east_1 = aws.us_east_1
  }

  environment                               = "dev"
  patient_assets_domain_name                = "patient-assets.dev.gcdentalcare.ph"
  hosted_zone_id                            = var.hosted_zone_id
  patient_files_bucket_id                   = module.patient_files_bucket.bucket_id
  patient_files_bucket_arn                  = module.patient_files_bucket.bucket_arn
  patient_files_bucket_regional_domain_name = module.patient_files_bucket.bucket_regional_domain_name
  cloudfront_public_key_pem                 = var.cloudfront_public_key_pem
}
```

## Inputs

| Name | Description | Required |
|------|-------------|----------|
| `environment` | Deployment environment | yes |
| `patient_assets_domain_name` | Custom domain for the distribution | yes |
| `hosted_zone_id` | Route53 hosted zone ID | yes |
| `patient_files_bucket_id` | S3 bucket name | yes |
| `patient_files_bucket_arn` | S3 bucket ARN | yes |
| `patient_files_bucket_regional_domain_name` | S3 regional domain | yes |
| `cloudfront_public_key_pem` | PEM-encoded public key | yes |
| `price_class` | CloudFront price class | no (default: PriceClass_200) |
| `access_logging_bucket` | S3 bucket for access logs | no |

## Outputs

| Name | Description |
|------|-------------|
| `distribution_id` | CloudFront distribution ID |
| `distribution_arn` | CloudFront distribution ARN |
| `patient_assets_domain_name` | Custom domain |
| `public_key_id` | CloudFront public key ID (backend needs this) |
| `key_group_id` | CloudFront key group ID |

## Security Checklist

- [x] S3 Block Public Access enabled
- [x] S3 access only via CloudFront OAC (SourceArn scoped)
- [x] TLS-only enforced (bucket policy + viewer redirect)
- [x] Signed cookies required (trusted_key_groups)
- [x] Minimum TLS 1.2
- [x] Security response headers (HSTS, X-Content-Type-Options, X-Frame-Options, Referrer-Policy)
- [x] Access logging enabled (when logging bucket provided)
- [x] Cookies excluded from cache key (validated at edge, not cached per-user)
- [x] PHI and HIPAA tags on all resources
