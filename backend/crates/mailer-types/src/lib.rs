//! Shared types for the Cervantiq mailer — email job payloads and HTML templates.
//!
//! This crate is intentionally lightweight (serde + chrono + uuid only).
//! It's shared between the main backend and the standalone mailer Lambda
//! so the mailer doesn't need to compile the full backend.
//!
//! HIPAA: Email job payloads must NEVER contain PHI.

mod job;
mod templates;

pub use job::{EmailJob, TemplateData, TemplateType};
pub use templates::build_email_body;
