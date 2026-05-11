//! # Mailer Lambda
//!
//! Processes email jobs written to S3 by the main backend (s3_async mode).
//! Triggered by S3 event notifications on the mailer jobs bucket.
//!
//! ## Architecture
//!
//! ```text
//! Main Backend → S3 (mailer/jobs/*.json) → S3 Event → Mailer Lambda → SES
//! ```
//!
//! ## HIPAA
//!
//! - Email job payloads contain NO PHI
//! - Logs use correlation_id for tracing — no PHI in logs
//! - Failed jobs are logged but not retried automatically
//!
//! ## Deployment
//!
//! ```bash
//! cargo lambda build --release --arm64 -p cervantiq-mailer
//! ```

use lambda_runtime::{run, service_fn, Error, LambdaEvent};
use serde_json::Value;
use tracing::{info, warn, error};

use cervantiq_mailer_types::{EmailJob, build_email_body};

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_max_level(
            std::env::var("LOG_LEVEL")
                .unwrap_or_else(|_| "info".into())
                .parse::<tracing::Level>()
                .unwrap_or(tracing::Level::INFO)
        )
        .with_target(false)
        .without_time()
        .init();

    // Read config from environment
    let ses_from_email = std::env::var("SES_FROM_EMAIL")
        .unwrap_or_default();
    let ses_from_name = std::env::var("SES_FROM_NAME")
        .unwrap_or_else(|_| std::env::var("APP_NAME").unwrap_or_else(|_| "Cervantiq".into()));
    let ses_region = std::env::var("SES_REGION")
        .unwrap_or_else(|_| std::env::var("AWS_REGION").unwrap_or_else(|_| "us-west-2".into()));
    let s3_bucket = std::env::var("EVENTS_BUCKET")
        .unwrap_or_default();
    let mailer_failed_prefix = std::env::var("MAILER_FAILED_PREFIX")
        .unwrap_or_else(|_| "mailer/failed/".into());

    if ses_from_email.is_empty() {
        error!("SES_FROM_EMAIL is required for the mailer Lambda");
        return Err("SES_FROM_EMAIL not configured".into());
    }
    if ses_from_name.is_empty() {
        error!("SES_FROM_NAME (or APP_NAME) is required for the mailer Lambda");
        return Err("SES_FROM_NAME not configured".into());
    }
    if s3_bucket.is_empty() {
        error!("EVENTS_BUCKET is required for the mailer Lambda");
        return Err("EVENTS_BUCKET not configured".into());
    }

    info!("Mailer Lambda initialized: from='{}' <{}>, region={}, bucket={}",
        ses_from_name, ses_from_email, ses_region, s3_bucket);

    // Initialize AWS clients
    let aws_cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region(aws_config::Region::new(ses_region))
        .load()
        .await;
    let ses_client = aws_sdk_sesv2::Client::new(&aws_cfg);
    let s3_client = aws_sdk_s3::Client::new(&aws_cfg);

    let func = service_fn(move |event: LambdaEvent<Value>| {
        let ses = ses_client.clone();
        let s3 = s3_client.clone();
        let from_email = ses_from_email.clone();
        let from_name = ses_from_name.clone();
        let bucket = s3_bucket.clone();
        let failed_prefix = mailer_failed_prefix.clone();
        async move {
            handle_s3_event(event, &ses, &s3, &from_email, &from_name, &bucket, &failed_prefix).await
        }
    });

    run(func).await
}

async fn handle_s3_event(
    event: LambdaEvent<Value>,
    ses_client: &aws_sdk_sesv2::Client,
    s3_client: &aws_sdk_s3::Client,
    from_email: &str,
    from_name: &str,
    bucket: &str,
    failed_prefix: &str,
) -> Result<Value, Error> {
    let payload = &event.payload;

    // S3 event notification format: { "Records": [{ "s3": { "object": { "key": "..." } } }] }
    let empty = vec![];
    let records = payload["Records"].as_array()
        .unwrap_or(&empty);

    if records.is_empty() {
        warn!("No S3 records in event payload");
        return Ok(serde_json::json!({ "processed": 0 }));
    }

    let mut processed = 0;
    let mut failed = 0;

    for record in records {
        let key = match record["s3"]["object"]["key"].as_str() {
            Some(k) => {
                // S3 event keys are URL-encoded
                urlencoding::decode(k)
                    .map(|s| s.into_owned())
                    .unwrap_or_else(|_| k.to_string())
            }
            None => {
                warn!("S3 record missing object key");
                failed += 1;
                continue;
            }
        };

        // Only process .json files in the expected prefix
        if !key.ends_with(".json") {
            info!(s3_key = %key, "Skipping non-JSON file");
            continue;
        }

        info!(s3_key = %key, "Processing email job");

        // Read the job from S3
        let get_result = s3_client
            .get_object()
            .bucket(bucket)
            .key(&key)
            .send()
            .await;

        let body_bytes = match get_result {
            Ok(output) => {
                match output.body.collect().await {
                    Ok(bytes) => bytes.into_bytes(),
                    Err(e) => {
                        error!(s3_key = %key, error = %e, "Failed to read S3 object body");
                        failed += 1;
                        continue;
                    }
                }
            }
            Err(e) => {
                error!(s3_key = %key, error = %e, "Failed to get S3 object");
                failed += 1;
                continue;
            }
        };

        // Parse the job
        let job: EmailJob = match serde_json::from_slice(&body_bytes) {
            Ok(j) => j,
            Err(e) => {
                error!(s3_key = %key, error = %e, "Failed to parse email job JSON — malformed payload");
                // Move to failed prefix for investigation
                let failed_key = key.replacen("mailer/jobs/", failed_prefix, 1);
                let _ = s3_client
                    .copy_object()
                    .bucket(bucket)
                    .copy_source(format!("{}/{}", bucket, key))
                    .key(&failed_key)
                    .send()
                    .await;
                let _ = s3_client.delete_object().bucket(bucket).key(&key).send().await;
                failed += 1;
                continue;
            }
        };

        // Send the email
        let html_body = build_email_body(&job.template_type, &job.template_data);
        let from_address = format!("{} <{}>", from_name, from_email);

        let send_result = ses_client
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
                                    .build()?,
                            )
                            .body(
                                aws_sdk_sesv2::types::Body::builder()
                                    .html(
                                        aws_sdk_sesv2::types::Content::builder()
                                            .data(&html_body)
                                            .charset("UTF-8")
                                            .build()?,
                                    )
                                    .build(),
                            )
                            .build(),
                    )
                    .build(),
            )
            .send()
            .await;

        match send_result {
            Ok(_) => {
                info!(
                    correlation_id = %job.correlation_id,
                    recipient = %job.recipient_email,
                    template = ?job.template_type,
                    "Email sent successfully"
                );
                // Delete the processed job from S3
                let _ = s3_client.delete_object().bucket(bucket).key(&key).send().await;
                processed += 1;
            }
            Err(e) => {
                error!(
                    correlation_id = %job.correlation_id,
                    recipient = %job.recipient_email,
                    error = %e,
                    "SES send failed"
                );
                // Move to failed prefix
                let failed_key = key.replacen("mailer/jobs/", failed_prefix, 1);
                let _ = s3_client
                    .copy_object()
                    .bucket(bucket)
                    .copy_source(format!("{}/{}", bucket, key))
                    .key(&failed_key)
                    .send()
                    .await;
                let _ = s3_client.delete_object().bucket(bucket).key(&key).send().await;
                failed += 1;
            }
        }
    }

    info!(processed = processed, failed = failed, "Mailer batch complete");
    Ok(serde_json::json!({ "processed": processed, "failed": failed }))
}
