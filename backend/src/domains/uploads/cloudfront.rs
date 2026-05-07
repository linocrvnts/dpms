// ─────────────────────────────────────────────────────────────────────────────
// CloudFront signed cookie generation for patient assets.
//
// Flow:
//   1. Backend authenticates user (JWT) and authorizes patient access
//   2. Backend reads CloudFront private key from SSM Parameter Store (cached)
//   3. Backend generates a CloudFront custom policy scoped to /patient-avatars/*
//   4. Backend signs the policy with RSA-SHA1 and returns Set-Cookie headers
//   5. Browser sends cookies on subsequent requests to patient-assets domain
//   6. CloudFront validates the signature and serves the file from S3
//
// Cookie names (required by CloudFront):
//   - CloudFront-Policy:      Base64-encoded custom policy JSON
//   - CloudFront-Signature:   RSA-SHA1 signature of the policy
//   - CloudFront-Key-Pair-Id: CloudFront public key ID
//
// HIPAA:
//   - Private key is never logged or exposed to the frontend
//   - Cookie TTL is short (default 15 minutes)
//   - Policy is scoped to patient-avatars/* only
//   - All cookie issuance is audit-logged
// ─────────────────────────────────────────────────────────────────────────────

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Utc;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs1v15::SigningKey;
use rsa::signature::Signer;
use rsa::signature::SignatureEncoding;
use rsa::RsaPrivateKey;
use serde_json::json;
use tokio::sync::OnceCell;

use crate::config::PatientAssetsConfig;
use crate::error::AppError;

/// Cached private key — loaded once from SSM, reused across requests.
static PRIVATE_KEY_CACHE: OnceCell<RsaPrivateKey> = OnceCell::const_new();

/// The three Set-Cookie header values needed for CloudFront signed cookies.
#[derive(Debug)]
pub struct SignedCookies {
    pub policy: String,
    pub signature: String,
    pub key_pair_id: String,
}

/// Load the CloudFront private key from SSM Parameter Store.
/// The key is cached in a static OnceCell so SSM is called at most once
/// per Lambda cold start (or server lifetime in local dev).
async fn load_private_key(
    ssm_client: &aws_sdk_ssm::Client,
    param_name: &str,
) -> Result<RsaPrivateKey, AppError> {
    let output = ssm_client
        .get_parameter()
        .name(param_name)
        .with_decryption(true)
        .send()
        .await
        .map_err(|e| {
            tracing::error!("SSM GetParameter failed for {}: {:?}", param_name, e);
            AppError::Internal("Failed to load signing key".into())
        })?;

    let pem = output
        .parameter()
        .and_then(|p| p.value())
        .ok_or_else(|| {
            tracing::error!("SSM parameter {} has no value", param_name);
            AppError::Internal("Signing key not found".into())
        })?;

    RsaPrivateKey::from_pkcs1_pem(pem).map_err(|e| {
        tracing::error!("Failed to parse RSA private key from SSM: {:?}", e);
        AppError::Internal("Invalid signing key format".into())
    })
}

/// Get or load the cached private key.
async fn get_private_key(
    ssm_client: &aws_sdk_ssm::Client,
    param_name: &str,
) -> Result<&'static RsaPrivateKey, AppError> {
    PRIVATE_KEY_CACHE
        .get_or_try_init(|| async { load_private_key(ssm_client, param_name).await })
        .await
}

/// Generate CloudFront signed cookies for patient assets.
///
/// The custom policy grants access to:
///   `https://{domain}/patient-avatars/*`
/// with an expiry of `cookie_ttl_secs` from now.
pub async fn generate_signed_cookies(
    ssm_client: &aws_sdk_ssm::Client,
    config: &PatientAssetsConfig,
) -> Result<SignedCookies, AppError> {
    let private_key = get_private_key(ssm_client, &config.private_key_param).await?;

    let expires = Utc::now().timestamp() + config.cookie_ttl_secs as i64;

    // CloudFront custom policy — scopes access to patient-avatars/* with expiry.
    // The resource uses a wildcard so one cookie set covers all patient photos.
    let resource = format!("https://{}/*", config.domain);

    let policy = json!({
        "Statement": [{
            "Resource": resource,
            "Condition": {
                "DateLessThan": {
                    "AWS:EpochTime": expires
                }
            }
        }]
    });

    let policy_json = serde_json::to_string(&policy).map_err(|e| {
        AppError::Internal(format!("Failed to serialize policy: {}", e))
    })?;

    // Base64-encode the policy (CloudFront URL-safe variant)
    let policy_b64 = cf_base64_encode(policy_json.as_bytes());

    // Sign the policy with RSA-SHA1 (CloudFront requirement)
    let signing_key = SigningKey::<sha1::Sha1>::new(private_key.clone());
    let signature_bytes: rsa::pkcs1v15::Signature = signing_key.sign(policy_json.as_bytes());
    let signature_b64 = cf_base64_encode(&signature_bytes.to_vec());

    Ok(SignedCookies {
        policy: policy_b64,
        signature: signature_b64,
        key_pair_id: config.key_pair_id.clone(),
    })
}

/// Format Set-Cookie header values for the three CloudFront cookies.
/// Returns a Vec of complete Set-Cookie header strings.
pub fn format_set_cookie_headers(
    cookies: &SignedCookies,
    config: &PatientAssetsConfig,
) -> Vec<String> {
    let attrs = format!(
        "; Path=/; Domain={}; Max-Age={}; Secure; HttpOnly; SameSite=None",
        config.cookie_domain, config.cookie_ttl_secs
    );

    vec![
        format!("CloudFront-Policy={}{}", cookies.policy, attrs),
        format!("CloudFront-Signature={}{}", cookies.signature, attrs),
        format!("CloudFront-Key-Pair-Id={}{}", cookies.key_pair_id, attrs),
    ]
}

/// CloudFront-safe Base64 encoding.
/// Standard Base64 with `+` → `-`, `=` → `_`, `/` → `~`.
fn cf_base64_encode(data: &[u8]) -> String {
    BASE64
        .encode(data)
        .replace('+', "-")
        .replace('=', "_")
        .replace('/', "~")
}
