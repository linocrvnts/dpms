# cloudfront-public-assets

CloudFront distribution for non-PHI public assets (staff avatars, clinic logos), backed by an S3 origin with Origin Access Control.

## Architecture

```
User → assets.<domain>
         → Route53 A alias
           → CloudFront (HTTPS, TLSv1.2_2021)
             → OAC (sigv4)
               → S3 cervantiq-public-assets-<env> (private)
```

## Why OAC instead of public S3?

The S3 bucket stays fully private — Block Public Access is enabled on all four settings. Only this specific CloudFront distribution can read objects, verified by the `AWS:SourceArn` condition in the bucket policy. No anonymous S3 access, no legacy OAI.

## Why ACM in us-east-1?

CloudFront requires SSL certificates to be in `us-east-1` regardless of where the S3 bucket lives. This is an AWS hard requirement. The module uses a provider alias (`aws.us_east_1`) for the ACM resources.

## DNS validation

The ACM certificate uses DNS validation. The module creates CNAME records in the provided Route53 hosted zone automatically and waits for validation to complete before creating the CloudFront distribution.

## S3 bucket policy

This module replaces the bucket's existing TLS-only policy with a combined policy that:
1. Allows CloudFront OAC to read objects (`s3:GetObject`)
2. Denies all non-TLS requests

The public assets bucket module should not have `prevent_destroy` on its bucket policy since this module manages it.

## HIPAA

This distribution serves **non-PHI assets only**. Patient files (photos, X-rays, documents) use presigned URLs through the backend — never CloudFront.

## Security Hub alignment

| Control | Status |
|---|---|
| CloudFront.3 — Viewer HTTPS | ✅ redirect-to-https |
| CloudFront.4 — OAC | ✅ Configured |
| CloudFront.9 — Custom SSL cert | ✅ ACM certificate |
| CloudFront.10 — TLS version | ✅ TLSv1.2_2021 |
| S3 bucket not public | ✅ OAC + SourceArn condition |
