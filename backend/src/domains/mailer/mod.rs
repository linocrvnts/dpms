//! Mailer domain — email delivery abstraction.
//!
//! Shared types (EmailJob, TemplateType, TemplateData, build_email_body) live in
//! the `cervantiq-mailer-types` crate so the standalone mailer Lambda can use them
//! without compiling the full backend.
//!
//! HIPAA: Email content must NEVER contain PHI. Emails are notification-only.

mod transport;

// Re-export shared types from the lightweight crate
pub use cervantiq_mailer_types::{EmailJob, TemplateData, TemplateType, build_email_body};

// Transport layer (SES, S3 async) — only needed in the main backend
pub use transport::{create_transport, DeliveryMode, EmailTransport};
