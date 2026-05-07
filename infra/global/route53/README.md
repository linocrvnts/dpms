# Route53 — Global DNS

Manages public Route53 hosted zones. Lives under `/infra/global/` because DNS zones are not environment-scoped — they span environments and are long-lived.

## Current zones

| Zone | Domain | Shared by | Status |
|---|---|---|---|
| Primary | `gcdentalcare.ph` | dev, uat, internal | Managed |
| External | *(not purchased)* | prod | Not yet created |

## Ownership model

The `gcdentalcare.ph` hosted zone is managed here in `global/route53`. Individual environments create their own DNS records (A, AAAA, CNAME for ACM validation) within this zone via the `hosted_zone_id` variable passed to each environment's CloudFront module.

```
global/route53          → owns the hosted zone
envs/dev                → owns assets.dev.gcdentalcare.ph records (A, AAAA, CNAME)
envs/internal           → owns its own records within the same zone
envs/prod               → will use a separate zone when domain is purchased
```

## Importing the hosted zone

The hosted zone was created manually in the AWS console. It was imported into Terraform state with:

```bash
terraform -chdir=infra/global/route53 import aws_route53_zone.primary Z09463632FUK5A7XA75L9
```

## Referencing the zone from environments

Each environment that needs DNS passes the zone ID as a variable:

```hcl
# In envs/<env>/terraform.tfvars
hosted_zone_id = "Z09463632FUK5A7XA75L9"  # from: terraform -chdir=infra/global/route53 output primary_hosted_zone_id
```

## Safety

- `prevent_destroy = true` — Terraform will refuse to delete the hosted zone
- No DNS records are managed here — only the zone resource itself
- Name servers are not changed — they're set by AWS when the zone was created
- Each environment owns its own records within the zone

## Using the wrapper script

```bash
./infra/tf.sh global/route53 init
./infra/tf.sh global/route53 plan
./infra/tf.sh global/route53 apply
```
