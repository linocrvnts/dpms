//! Email transport abstraction.
//!
//! Two delivery modes:
//! - `Sync`    — sends directly via SES (local dev, simple deployments)
//! - `S3Async` — writes job to S3 for async processing by Mailer Lambda

use std::sync::Arc;

use cervantiq_mailer_types::{EmailJob, build_email_body};

/// Delivery mode — determines how emails are dispatched.
#[derive(Debug, Clone, PartialEq)]
pub enum DeliveryMode {
    /// Direct SES send (synchronous within the request).
    Sync,
    /// Write job to S3 for async processing by Mailer Lambda.
    S3Async,
}

impl DeliveryMode {
    pub fn from_str(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "sync" => Ok(Self::Sync),
            "s3_async" => Ok(Self::S3Async),
            other => Err(format!(
                "Invalid EMAIL_DELIVERY_MODE '{}'. Must be 'sync' or 's3_async'.",
                other
            )),
        }
    }
}

/// Trait for email delivery — resolvers depend on this abstraction,
/// not on SES or S3 directly.
#[async_trait::async_trait]
pub trait EmailTransport: Send + Sync {
    /// Dispatch an email job. Returns Ok(()) on success, Err(description) on failure.
    /// Callers treat failure as non-fatal (manual fallback).
    async fn send(&self, job: &EmailJob) -> Result<(), String>;
}

/// Direct SES v2 transport — sends email synchronously.
pub struct SesTransport {
    client: aws_sdk_sesv2::Client,
    from_email: String,
    from_name: String,
}

impl SesTransport {
    pub fn new(client: aws_sdk_sesv2::Client, from_email: String, from_name: String) -> Self {
        Self { client, from_email, from_name }
    }
}

#[async_trait::async_trait]
impl EmailTransport for SesTransport {
    async fn send(&self, job: &EmailJob) -> Result<(), String> {
        let html_body = build_email_body(&job.template_type, &job.template_data);
        let from_address = format!("{} <{}>", self.from_name, self.from_email);

        let result = self.client
            .send_email()
            .from_email_address(&from_address)
            .destination(
                aws_sdk_sesv2::types::Destination::builder()
                    .to_addresses(&job.recipient_email)
                    .build(),
            )
            .content(
                aws_sdk_sesv2::types::EmailContent::builder()
                    .simple(
                        aws_sdk_sesv2::types::Message::builder()
                            .subject(
                                aws_sdk_sesv2::types::Content::builder()
                                    .data(&job.subject)
                                    .charset("UTF-8")
                                    .build()
                                    .map_err(|e| e.to_string())?,
                            )
                            .body(
                                aws_sdk_sesv2::types::Body::builder()
                                    .html(
                                        aws_sdk_sesv2::types::Content::builder()
                                            .data(&html_body)
                                            .charset("UTF-8")
                                            .build()
                                            .map_err(|e| e.to_string())?,
                                    )
                                    .build(),
                            )
                            .build(),
                    )
                    .build(),
            )
            .send()
            .await;

        match result {
            Ok(_) => {
                tracing::info!(
                    correlation_id = %job.correlation_id,
                    recipient = %job.recipient_email,
                    template = ?job.template_type,
                    "Email sent successfully via SES"
                );
                Ok(())
            }
            Err(e) => {
                tracing::warn!(
                    correlation_id = %job.correlation_id,
                    recipient = %job.recipient_email,
                    error = %e,
                    "SES send failed"
                );
                Err(format!("SES send failed: {}", e))
            }
        }
    }
}

/// S3 async transport — writes job payload to S3 for processing by Mailer Lambda.
pub struct S3AsyncTransport {
    client: aws_sdk_s3::Client,
    bucket: String,
    prefix: String,
}

impl S3AsyncTransport {
    pub fn new(client: aws_sdk_s3::Client, bucket: String, prefix: String) -> Self {
        Self { client, bucket, prefix }
    }
}

#[async_trait::async_trait]
impl EmailTransport for S3AsyncTransport {
    async fn send(&self, job: &EmailJob) -> Result<(), String> {
        let key = format!("{}{}.json", self.prefix, job.id);
        let body = serde_json::to_vec(job)
            .map_err(|e| format!("Failed to serialize email job: {}", e))?;

        let result = self.client
            .put_object()
            .bucket(&self.bucket)
            .key(&key)
            .content_type("application/json")
            .body(body.into())
            .send()
            .await;

        match result {
            Ok(_) => {
                tracing::info!(
                    correlation_id = %job.correlation_id,
                    recipient = %job.recipient_email,
                    s3_key = %key,
                    "Email job queued to S3"
                );
                Ok(())
            }
            Err(e) => {
                tracing::warn!(
                    correlation_id = %job.correlation_id,
                    recipient = %job.recipient_email,
                    error = %e,
                    "S3 email job write failed"
                );
                Err(format!("S3 write failed: {}", e))
            }
        }
    }
}

/// Create the appropriate transport based on delivery mode and available clients.
///
/// - `Sync` mode requires `SES_FROM_EMAIL` — returns `None` if empty.
/// - `S3Async` mode only needs an S3 client and bucket — the from-address
///   is stored inside the `EmailJob` payload and used later by the Mailer Lambda.
pub fn create_transport(
    mode: &DeliveryMode,
    ses_client: Option<aws_sdk_sesv2::Client>,
    s3_client: Option<aws_sdk_s3::Client>,
    from_email: &str,
    from_name: &str,
    mailer_bucket: &str,
    mailer_prefix: &str,
) -> Option<Arc<dyn EmailTransport>> {
    match mode {
        DeliveryMode::Sync => {
            if from_email.is_empty() {
                return None;
            }
            let client = ses_client?;
            Some(Arc::new(SesTransport::new(
                client,
                from_email.to_string(),
                from_name.to_string(),
            )))
        }
        DeliveryMode::S3Async => {
            if mailer_bucket.is_empty() {
                return None;
            }
            let client = s3_client?;
            Some(Arc::new(S3AsyncTransport::new(
                client,
                mailer_bucket.to_string(),
                mailer_prefix.to_string(),
            )))
        }
    }
}
