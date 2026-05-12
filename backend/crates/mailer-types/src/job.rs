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
    /// Data breach notification to affected data subjects (RA 10173 §20(f)).
    BreachNotification,
}

/// Template-specific data. Each variant contains ONLY non-PHI fields.
///
/// HIPAA: Adding a new variant? Ensure it contains NO:
/// - Patient names or identifiers
/// - Health conditions or treatment details
/// - Appointment dates/times with patient context
/// - Any data that could identify a patient
///
/// NOTE: BreachNotification contains the recipient's name because the
/// notification is legally required to address the affected individual.
/// This is the minimum PII necessary for the legal obligation (RA 10173 §20(f)).
/// The name is NOT health information and is permissible in breach notices.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TemplateData {
    StaffInvite {
        /// First name of the invited staff member (not a patient).
        first_name: String,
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
    BreachNotification {
        /// Recipient name (the affected data subject).
        recipient_name: String,
        /// Clinic/organization name.
        clinic_name: String,
        /// Brief summary of the incident.
        incident_summary: String,
        /// When the breach was discovered (human-readable date string).
        discovered_at: String,
        /// Categories of affected personal/sensitive personal information.
        affected_categories: Vec<String>,
        /// Likely consequences or risks to the data subject.
        likely_consequences: String,
        /// Containment and remediation steps taken by the clinic.
        containment_steps: String,
        /// Recommended actions for the data subject.
        recommended_actions: String,
        /// DPO or clinic contact information.
        dpo_contact: String,
        /// Incident reference number / case ID.
        reference_number: String,
    },
}

impl EmailJob {
    /// Create a new staff invite email job.
    pub fn staff_invite(
        recipient_email: String,
        first_name: String,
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
                first_name,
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

    /// Create a breach notification email job (RA 10173 §20(f)).
    ///
    /// Sent to affected data subjects after DPO/admin review and approval.
    /// The correlation_id links back to the breach incident for audit tracing.
    pub fn breach_notification(
        recipient_email: String,
        recipient_name: String,
        clinic_name: String,
        incident_summary: String,
        discovered_at: String,
        affected_categories: Vec<String>,
        likely_consequences: String,
        containment_steps: String,
        recommended_actions: String,
        dpo_contact: String,
        reference_number: String,
        correlation_id: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            subject: format!("{} — Important Notice About Your Personal Information", clinic_name),
            template_type: TemplateType::BreachNotification,
            template_data: TemplateData::BreachNotification {
                recipient_name,
                clinic_name,
                incident_summary,
                discovered_at,
                affected_categories,
                likely_consequences,
                containment_steps,
                recommended_actions,
                dpo_contact,
                reference_number,
            },
            correlation_id,
            recipient_email,
            created_at: Utc::now(),
        }
    }
}
