use anyhow::{Context, Result};
use std::env;

use crate::domains::mailer::DeliveryMode;

// ── Sub-configs ──────────────────────────────────────────────────────────────

/// Application identity.
#[derive(Clone, Debug)]
pub struct AppConfig {
    pub name: String,
    pub short_name: String,
}

/// Server / runtime settings.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    #[allow(dead_code)]
    pub cors_origin: String,
    pub disable_introspection: bool,
    #[allow(dead_code)]
    pub enabled_domains: Vec<String>,
    pub frontend_url: String,
}

/// Database connection.
#[derive(Clone, Debug)]
pub struct DatabaseConfig {
    pub url: String,
}

/// Authentication and security.
#[derive(Clone, Debug)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub jwt_expiry_secs: u64,
    #[allow(dead_code)]
    pub cookie_mode: bool,
    /// Cookie Domain attribute (e.g. ".gcdentalcare.ph").
    /// When set, the auth cookie is shared across subdomains.
    pub cookie_domain: String,
    pub invite_expiry_secs: i64,
    pub login_max_attempts: i64,
    pub login_window_secs: i64,
    /// Password reset token validity in seconds. Default: 3600 (1 hour)
    pub reset_expiry_secs: i64,
}

/// Email / SES settings.
#[derive(Clone, Debug)]
pub struct EmailConfig {
    pub from_email: String,
    pub from_name: String,
    pub region: String,
    pub delivery_mode: DeliveryMode,
}

/// S3 settings for file uploads and event-driven services.
#[derive(Clone, Debug)]
pub struct S3Config {
    /// Region for all S3 operations.
    pub region: String,

    // ── Upload buckets (split by data classification) ─────────────────────────

    /// Public assets bucket (avatars, branding). Served via CDN, no presigning.
    pub public_assets_bucket: String,
    /// CloudFront domain for public file access (e.g. avatars).
    pub cdn_domain: String,

    /// Patient files bucket (x-rays, documents, photos). PHI — presigned URLs only.
    pub patient_files_bucket: String,

    // ── Event-driven services ─────────────────────────────────────────────────

    /// S3 bucket for async event processing (mailer jobs, etc.).
    pub events_bucket: String,
    pub mailer_jobs_prefix: String,
    pub mailer_failed_prefix: String,
}

/// Data residency / compliance settings.
#[derive(Clone, Debug)]
pub struct ComplianceConfig {
    /// Approved AWS region where all persistent personal data must reside.
    /// Default: ap-southeast-1 (Singapore — nearest to Philippine users).
    pub data_residency_region: String,
}

/// CloudFront signed-cookie configuration for patient assets.
#[derive(Clone, Debug)]
pub struct PatientAssetsConfig {
    /// CloudFront domain for patient assets (e.g. https://patient-assets.gcdentalcare.ph).
    pub domain: String,
    /// CloudFront key pair ID (public key ID registered with CloudFront).
    pub key_pair_id: String,
    /// SSM Parameter Store path for the CloudFront private key PEM.
    pub private_key_param: String,
    /// Cookie TTL in seconds (default: 900 = 15 minutes).
    pub cookie_ttl_secs: u64,
    /// Cookie domain (e.g. .gcdentalcare.ph). Allows sharing across subdomains.
    pub cookie_domain: String,
}

impl PatientAssetsConfig {
    /// Returns true when patient assets CloudFront is configured.
    pub fn enabled(&self) -> bool {
        !self.domain.is_empty() && !self.key_pair_id.is_empty() && !self.private_key_param.is_empty()
    }
}

impl S3Config {
    /// Returns true if any upload bucket is configured.
    pub fn uploads_enabled(&self) -> bool {
        !self.public_assets_bucket.is_empty() || !self.patient_files_bucket.is_empty()
    }

    /// Resolve the bucket name for a given bucket class.
    pub fn bucket_for(&self, class: crate::domains::uploads::model::BucketClass) -> &str {
        match class {
            crate::domains::uploads::model::BucketClass::PublicAssets  => &self.public_assets_bucket,
            crate::domains::uploads::model::BucketClass::PatientFiles => &self.patient_files_bucket,
        }
    }
}

// ── Top-level Config ─────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Config {
    pub app: AppConfig,
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub auth: AuthConfig,
    pub email: EmailConfig,
    pub s3: S3Config,
    pub patient_assets: PatientAssetsConfig,
    pub compliance: ComplianceConfig,
}

impl Config {
    /// Returns true when email sending is configured.
    ///
    /// - `Sync` mode: requires `SES_FROM_EMAIL` to be set.
    /// - `S3Async` mode: requires `EVENTS_BUCKET` to be set (the from-address
    ///   is embedded in the job payload and used by the Mailer Lambda).
    pub fn email_enabled(&self) -> bool {
        match self.email.delivery_mode {
            DeliveryMode::Sync    => !self.email.from_email.is_empty(),
            DeliveryMode::S3Async => !self.s3.events_bucket.is_empty(),
        }
    }

    /// Display name for email "From" header.
    pub fn email_from_name(&self) -> &str {
        &self.email.from_name
    }

    /// Returns true if the given domain is enabled.
    /// When no domains are explicitly configured, all are enabled.
    #[allow(dead_code)]
    pub fn domain_enabled(&self, domain: &str) -> bool {
        self.server.enabled_domains.is_empty()
            || self.server.enabled_domains.contains(&domain.to_lowercase())
    }

    /// Validate configuration at startup. Fails fast on critical errors.
    pub fn validate(&self) -> Result<()> {
        // Auth
        if self.auth.jwt_secret.len() < 32 {
            anyhow::bail!("JWT_SECRET must be at least 32 characters");
        }

        // Email + delivery mode
        if self.email.delivery_mode == DeliveryMode::Sync && self.email_enabled() {
            // Sync mode: SES_FROM_EMAIL must look valid
            if !self.email.from_email.contains('@') {
                tracing::warn!("SES_FROM_EMAIL='{}' doesn't look like a valid email", self.email.from_email);
            }
        }

        if self.email.delivery_mode == DeliveryMode::S3Async && self.email_enabled() {
            // S3Async: the backend queues jobs to S3, but the Mailer Lambda
            // needs SES_FROM_EMAIL and SES_FROM_NAME to actually send.
            // Validate here so misconfiguration is caught at deploy time,
            // not when the first email silently fails in the Lambda.
            if self.email.from_email.is_empty() {
                anyhow::bail!(
                    "EMAIL_DELIVERY_MODE=s3_async requires SES_FROM_EMAIL to be set. \
                     The Mailer Lambda uses it as the sender address."
                );
            }
            if self.email.from_name.is_empty() {
                anyhow::bail!(
                    "EMAIL_DELIVERY_MODE=s3_async requires SES_FROM_NAME (or APP_NAME) to be set. \
                     The Mailer Lambda uses it as the sender display name."
                );
            }
        }

        // Log status
        if self.email_enabled() {
            match self.email.delivery_mode {
                DeliveryMode::Sync => tracing::info!(
                    "Email enabled (sync): from='{}' <{}>, region={}",
                    self.email.from_name, self.email.from_email, self.email.region
                ),
                DeliveryMode::S3Async => tracing::info!(
                    "Email enabled (s3_async): from='{}' <{}>, bucket={}, prefix={}",
                    self.email.from_name, self.email.from_email,
                    self.s3.events_bucket, self.s3.mailer_jobs_prefix
                ),
            }
        } else {
            tracing::info!("Email disabled — invite links use manual fallback");
        }

        if self.server.frontend_url.is_empty() || self.server.frontend_url == "http://localhost:5173" {
            tracing::warn!("FRONTEND_URL is localhost — invite links won't work in production");
        }

        // Data residency
        tracing::info!(
            "Data residency region: {} (all persistent data must reside here)",
            self.compliance.data_residency_region
        );

        Ok(())
    }

    pub fn from_env() -> Result<Self> {
        let app_name = env::var("APP_NAME")
            .unwrap_or_else(|_| "GC Dental System".into());

        let app_short_name = env::var("APP_SHORT_NAME")
            .unwrap_or_else(|_| app_name.clone());

        let ses_from_name = env::var("SES_FROM_NAME")
            .unwrap_or_else(|_| app_name.clone());

        let database_url = env::var("DATABASE_URL")
            .context("DATABASE_URL not set")?;

        let jwt_secret = env::var("JWT_SECRET")
            .context("JWT_SECRET not set")?;

        let jwt_expiry_secs = env::var("JWT_EXPIRY_SECS")
            .unwrap_or_else(|_| "86400".into()) // default 24 h
            .parse::<u64>()
            .context("JWT_EXPIRY_SECS must be a number")?;

        let enabled_domains = env::var("ENABLED_DOMAINS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let auth_cookie_mode = env::var("AUTH_COOKIE_MODE")
            .unwrap_or_default()
            .to_lowercase() == "true";

        let auth_cookie_domain = env::var("AUTH_COOKIE_DOMAIN")
            .unwrap_or_default();

        let cors_origin = env::var("CORS_ORIGIN")
            .unwrap_or_else(|_| "*".to_string());

        let disable_introspection = env::var("DISABLE_INTROSPECTION")
            .unwrap_or_default()
            .to_lowercase() == "true";

        let login_max_attempts = env::var("LOGIN_MAX_ATTEMPTS")
            .unwrap_or_else(|_| "5".into())
            .parse::<i64>()
            .context("LOGIN_MAX_ATTEMPTS must be a number")?;

        let login_window_secs = env::var("LOGIN_WINDOW_SECS")
            .unwrap_or_else(|_| "900".into())
            .parse::<i64>()
            .context("LOGIN_WINDOW_SECS must be a number")?;

        let invite_expiry_secs = env::var("INVITE_EXPIRY_SECS")
            .unwrap_or_else(|_| "172800".into())
            .parse::<i64>()
            .context("INVITE_EXPIRY_SECS must be a number")?;

        let reset_expiry_secs = env::var("RESET_EXPIRY_SECS")
            .unwrap_or_else(|_| "3600".into())
            .parse::<i64>()
            .context("RESET_EXPIRY_SECS must be a number")?;

        let s3_region = env::var("S3_REGION")
            .unwrap_or_else(|_| "ap-southeast-1".into());

        let public_assets_bucket = env::var("PUBLIC_ASSETS_BUCKET")
            .unwrap_or_default();

        let cdn_domain = env::var("CDN_DOMAIN")
            .unwrap_or_default();

        let patient_files_bucket = env::var("PATIENT_FILES_BUCKET")
            .unwrap_or_default();

        let frontend_url = env::var("FRONTEND_URL")
            .unwrap_or_else(|_| "http://localhost:5173".into());

        let ses_from_email = env::var("SES_FROM_EMAIL")
            .unwrap_or_default();

        let ses_region = env::var("SES_REGION")
            .unwrap_or_else(|_| s3_region.clone());

        let email_delivery_mode_str = env::var("EMAIL_DELIVERY_MODE")
            .unwrap_or_else(|_| "sync".into());
        let email_delivery_mode = DeliveryMode::from_str(&email_delivery_mode_str)
            .map_err(|e| anyhow::anyhow!(e))?;

        let events_bucket = env::var("EVENTS_BUCKET")
            .unwrap_or_default();

        let mailer_jobs_prefix = env::var("MAILER_JOBS_PREFIX")
            .unwrap_or_else(|_| "mailer/jobs/".into());

        let mailer_failed_prefix = env::var("MAILER_FAILED_PREFIX")
            .unwrap_or_else(|_| "mailer/failed/".into());

        // ── Patient assets (CloudFront signed cookies) ────────────────────────
        let patient_assets_domain = env::var("PATIENT_ASSETS_DOMAIN")
            .unwrap_or_default();
        let patient_assets_key_pair_id = env::var("PATIENT_ASSETS_KEY_PAIR_ID")
            .unwrap_or_default();
        let patient_assets_private_key_param = env::var("PATIENT_ASSETS_PRIVATE_KEY_PARAM")
            .unwrap_or_default();
        let patient_assets_cookie_ttl_secs = env::var("PATIENT_ASSETS_COOKIE_TTL_SECONDS")
            .unwrap_or_else(|_| "900".into())
            .parse::<u64>()
            .context("PATIENT_ASSETS_COOKIE_TTL_SECONDS must be a number")?;
        let patient_assets_cookie_domain = env::var("PATIENT_ASSETS_COOKIE_DOMAIN")
            .unwrap_or_default();

        // ── Data residency / compliance ───────────────────────────────────────
        let data_residency_region = env::var("DATA_RESIDENCY_REGION")
            .unwrap_or_else(|_| "ap-southeast-1".into());

        Ok(Config {
            app: AppConfig {
                name: app_name,
                short_name: app_short_name,
            },
            server: ServerConfig {
                cors_origin,
                disable_introspection,
                enabled_domains,
                frontend_url,
            },
            database: DatabaseConfig {
                url: database_url,
            },
            auth: AuthConfig {
                jwt_secret,
                jwt_expiry_secs,
                cookie_mode: auth_cookie_mode,
                cookie_domain: auth_cookie_domain,
                invite_expiry_secs,
                login_max_attempts,
                login_window_secs,
                reset_expiry_secs,
            },
            email: EmailConfig {
                from_email: ses_from_email,
                from_name: ses_from_name,
                region: ses_region,
                delivery_mode: email_delivery_mode,
            },
            s3: S3Config {
                region: s3_region,
                public_assets_bucket,
                cdn_domain,
                patient_files_bucket,
                events_bucket,
                mailer_jobs_prefix,
                mailer_failed_prefix,
            },
            patient_assets: PatientAssetsConfig {
                domain: patient_assets_domain,
                key_pair_id: patient_assets_key_pair_id,
                private_key_param: patient_assets_private_key_param,
                cookie_ttl_secs: patient_assets_cookie_ttl_secs,
                cookie_domain: patient_assets_cookie_domain,
            },
            compliance: ComplianceConfig {
                data_residency_region,
            },
        })
    }
}
