use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// HIPAA-safe email job payload.
///
/// CRITICAL: This struct must NEVER contain PHI (Protected Health Information).
/// - No patient names, IDs, or health data
/// - No appointment details or treatment information
/// - Template data is limited to non-PHI fields (role names, clinic name, expiry)
///
/// This payload may be stored in S3 and processed asynchronously.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailJob {
    /// Unique job ID for correlation and idempotency.
    pub id: Uuid,
    /// Recipient email address.
    pub recipient_email: String,
    /// Email subject line (generic, no PHI).
    pub subject: String,
    /// Which template to render.
    pub template_type: TemplateType,
    /// Template-specific data (must NOT contain PHI).
    pub template_data: TemplateData,
    /// Correlation ID for tracing across services.
    pub correlation_id: String,
    /// When the job was created.
    pub created_at: DateTime<Utc>,
}

/// Supported email template types.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateType {
    /// Staff invitation email.
    StaffInvite,
    /// Password reset email.
    PasswordReset,
}

/// Template-specific data. Each variant contains ONLY non-PHI fields.
///
/// HIPAA: Adding a new variant? Ensure it contains NO:
/// - Patient names or identifiers
/// - Health conditions or treatment details
/// - Appointment dates/times with patient context
/// - Any data that could identify a patient
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TemplateData {
    StaffInvite {
        /// Name of the admin/owner who sent the invite (staff, not patient).
        inviter_name: String,
        /// Clinic/organization name.
        clinic_name: String,
        /// Role being assigned (e.g. "Dentist", "Staff").
        role: String,
        /// Full invite acceptance URL with token.
        invite_link: String,
        /// Hours until the link expires.
        expiry_hours: i64,
    },
    PasswordReset {
        /// First name of the user requesting the reset (staff, not patient).
        first_name: String,
        /// Clinic/organization name.
        clinic_name: String,
        /// Full password reset URL with token.
        reset_link: String,
        /// Hours until the link expires.
        expiry_hours: i64,
    },
}

impl EmailJob {
    /// Create a new staff invite email job.
    pub fn staff_invite(
        recipient_email: String,
        inviter_name: String,
        clinic_name: String,
        role: String,
        invite_link: String,
        expiry_hours: i64,
        correlation_id: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            recipient_email,
            subject: format!("You're invited to join {}", clinic_name),
            template_type: TemplateType::StaffInvite,
            template_data: TemplateData::StaffInvite {
                inviter_name,
                clinic_name,
                role,
                invite_link,
                expiry_hours,
            },
            correlation_id,
            created_at: Utc::now(),
        }
    }

    /// Create a new password reset email job.
    pub fn password_reset(
        recipient_email: String,
        first_name: String,
        clinic_name: String,
        reset_link: String,
        expiry_hours: i64,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            subject: format!("{} — Password Reset", clinic_name),
            template_type: TemplateType::PasswordReset,
            template_data: TemplateData::PasswordReset {
                first_name,
                clinic_name,
                reset_link,
                expiry_hours,
            },
            correlation_id: recipient_email.clone(),
            recipient_email,
            created_at: Utc::now(),
        }
    }
}
