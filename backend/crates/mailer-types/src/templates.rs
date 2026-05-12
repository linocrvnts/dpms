//! Email templates — HTML body generation.
//!
//! HIPAA: Templates must produce generic notification content only.
//! No PHI (patient names, health data, appointment details) in email bodies.

use crate::job::{TemplateData, TemplateType};

/// Build the HTML email body for the given template type and data.
pub fn build_email_body(template_type: &TemplateType, data: &TemplateData) -> String {
    match (template_type, data) {
        (TemplateType::StaffInvite, TemplateData::StaffInvite {
            first_name, inviter_name, clinic_name, role, invite_link, expiry_hours,
        }) => build_staff_invite_body(first_name, inviter_name, clinic_name, role, invite_link, *expiry_hours),
        (TemplateType::PasswordReset, TemplateData::PasswordReset {
            first_name, clinic_name, reset_link, expiry_hours,
        }) => build_password_reset_body(first_name, clinic_name, reset_link, *expiry_hours),
        (TemplateType::BreachNotification, TemplateData::BreachNotification {
            recipient_name, clinic_name, incident_summary, discovered_at,
            affected_categories, likely_consequences, containment_steps,
            recommended_actions, dpo_contact, reference_number,
        }) => build_breach_notification_body(
            recipient_name, clinic_name, incident_summary, discovered_at,
            affected_categories, likely_consequences, containment_steps,
            recommended_actions, dpo_contact, reference_number,
        ),
        // Mismatched type/data — should never happen in practice
        _ => String::from("<p>Email template error.</p>"),
    }
}

fn build_staff_invite_body(
    first_name: &str,
    inviter_name: &str,
    clinic_name: &str,
    role: &str,
    invite_link: &str,
    expiry_hours: i64,
) -> String {
    let role_display = match role {
        "owner" => "Owner",
        "admin" => "Admin",
        "dentist" => "Dentist",
        "staff" => "Staff",
        other => other,
    };

    // Use "an" for roles starting with a vowel sound, "a" otherwise
    let article = match role {
        "owner" | "admin" => "an",
        _ => "a",
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1.0"/>
<title>You're Invited to {clinic_name}</title>
</head>
<body style="margin:0;padding:0;background-color:#f4f6fa;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background-color:#f4f6fa;padding:40px 0;">
<tr><td align="center">
<table role="presentation" width="560" cellpadding="0" cellspacing="0" style="background-color:#ffffff;border-radius:8px;overflow:hidden;box-shadow:0 1px 3px rgba(0,0,0,0.08);">

<!-- Header -->
<tr>
<td style="background-color:#d63384;padding:24px 32px;">
  <h1 style="margin:0;color:#ffffff;font-size:20px;font-weight:600;">{clinic_name}</h1>
</td>
</tr>

<!-- Body -->
<tr>
<td style="padding:32px;">
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    Hi {first_name},
  </p>
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    <strong>{inviter_name}</strong> has invited you to join
    <strong>{clinic_name}</strong> as {article} <strong>{role_display}</strong>.
  </p>
  <p style="margin:0 0 24px;color:#1e293b;font-size:16px;line-height:1.5;">
    Click the button below to set your password and activate your account:
  </p>

  <!-- CTA Button -->
  <table role="presentation" cellpadding="0" cellspacing="0" style="margin:0 auto 24px;">
  <tr>
  <td style="background-color:#d63384;border-radius:6px;">
    <a href="{invite_link}"
       style="display:inline-block;padding:12px 32px;color:#ffffff;font-size:16px;font-weight:600;text-decoration:none;border-radius:6px;">
      Accept Invitation
    </a>
  </td>
  </tr>
  </table>

  <p style="margin:0 0 8px;color:#64748b;font-size:14px;line-height:1.5;">
    This link expires in <strong>{expiry_hours} hours</strong>. If it has expired,
    ask your administrator to resend the invitation.
  </p>

  <p style="margin:0 0 8px;color:#64748b;font-size:14px;line-height:1.5;">
    If the button doesn't work, copy and paste this URL into your browser:
  </p>
  <p style="margin:0 0 16px;word-break:break-all;">
    <a href="{invite_link}" style="color:#d63384;font-size:13px;">{invite_link}</a>
  </p>
</td>
</tr>

<!-- Footer -->
<tr>
<td style="padding:16px 32px;background-color:#f8fafc;border-top:1px solid #e2e8f0;">
  <p style="margin:0;color:#94a3b8;font-size:13px;line-height:1.5;">
    If you didn't expect this invitation, you can safely ignore this email.
    For questions or support, contact your clinic administrator.
  </p>
</td>
</tr>

</table>
</td></tr>
</table>
</body>
</html>"#,
        clinic_name = clinic_name,
        first_name = first_name,
        inviter_name = inviter_name,
        article = article,
        role_display = role_display,
        invite_link = invite_link,
        expiry_hours = expiry_hours,
    )
}

fn build_password_reset_body(
    first_name: &str,
    clinic_name: &str,
    reset_link: &str,
    expiry_hours: i64,
) -> String {
    let expiry_label = if expiry_hours == 1 {
        "1 hour".to_string()
    } else {
        format!("{} hours", expiry_hours)
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1.0"/>
<title>Reset Your Password — {clinic_name}</title>
</head>
<body style="margin:0;padding:0;background-color:#f4f6fa;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background-color:#f4f6fa;padding:40px 0;">
<tr><td align="center">
<table role="presentation" width="560" cellpadding="0" cellspacing="0" style="background-color:#ffffff;border-radius:8px;overflow:hidden;box-shadow:0 1px 3px rgba(0,0,0,0.08);">

<!-- Header -->
<tr>
<td style="background-color:#d63384;padding:24px 32px;">
  <h1 style="margin:0;color:#ffffff;font-size:20px;font-weight:600;">{clinic_name}</h1>
</td>
</tr>

<!-- Body -->
<tr>
<td style="padding:32px;">
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    Hi {first_name},
  </p>
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    We received a request to reset your password for your
    <strong>{clinic_name}</strong> account.
  </p>
  <p style="margin:0 0 24px;color:#1e293b;font-size:16px;line-height:1.5;">
    Click the button below to choose a new password:
  </p>

  <!-- CTA Button -->
  <table role="presentation" cellpadding="0" cellspacing="0" style="margin:0 auto 24px;">
  <tr>
  <td style="background-color:#d63384;border-radius:6px;">
    <a href="{reset_link}"
       style="display:inline-block;padding:12px 32px;color:#ffffff;font-size:16px;font-weight:600;text-decoration:none;border-radius:6px;">
      Reset Password
    </a>
  </td>
  </tr>
  </table>

  <p style="margin:0 0 8px;color:#64748b;font-size:14px;line-height:1.5;">
    This link expires in <strong>{expiry_label}</strong>. After that you'll need
    to request a new reset link.
  </p>

  <p style="margin:0 0 8px;color:#64748b;font-size:14px;line-height:1.5;">
    If the button doesn't work, copy and paste this URL into your browser:
  </p>
  <p style="margin:0 0 16px;word-break:break-all;">
    <a href="{reset_link}" style="color:#d63384;font-size:13px;">{reset_link}</a>
  </p>
</td>
</tr>

<!-- Footer -->
<tr>
<td style="padding:16px 32px;background-color:#f8fafc;border-top:1px solid #e2e8f0;">
  <p style="margin:0;color:#94a3b8;font-size:13px;line-height:1.5;">
    If you didn't request a password reset, you can safely ignore this email.
    Your password will remain unchanged.
  </p>
</td>
</tr>

</table>
</td></tr>
</table>
</body>
</html>"#,
        clinic_name = clinic_name,
        first_name = first_name,
        reset_link = reset_link,
        expiry_label = expiry_label,
    )
}

fn build_breach_notification_body(
    recipient_name: &str,
    clinic_name: &str,
    incident_summary: &str,
    discovered_at: &str,
    affected_categories: &[String],
    likely_consequences: &str,
    containment_steps: &str,
    recommended_actions: &str,
    dpo_contact: &str,
    reference_number: &str,
) -> String {
    let categories_html = affected_categories
        .iter()
        .map(|c| format!("<li style=\"margin:0 0 4px;color:#1e293b;font-size:14px;\">{}</li>", html_escape(c)))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1.0"/>
<title>Important Notice About Your Personal Information — {clinic_name}</title>
</head>
<body style="margin:0;padding:0;background-color:#f4f6fa;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background-color:#f4f6fa;padding:40px 0;">
<tr><td align="center">
<table role="presentation" width="600" cellpadding="0" cellspacing="0" style="background-color:#ffffff;border-radius:8px;overflow:hidden;box-shadow:0 1px 3px rgba(0,0,0,0.08);">

<!-- Header -->
<tr>
<td style="background-color:#d63939;padding:24px 32px;">
  <h1 style="margin:0;color:#ffffff;font-size:20px;font-weight:600;">{clinic_name}</h1>
  <p style="margin:8px 0 0;color:#fecaca;font-size:14px;">Data Privacy Incident Notification</p>
</td>
</tr>

<!-- Body -->
<tr>
<td style="padding:32px;">
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    Dear {recipient_name},
  </p>
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    In compliance with Republic Act No. 10173 (Data Privacy Act of 2012), we are writing to
    inform you of a data privacy incident that may have affected your personal information.
  </p>

  <!-- Reference -->
  <table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="margin:0 0 24px;background-color:#fef2f2;border-radius:6px;border:1px solid #fecaca;">
  <tr>
  <td style="padding:12px 16px;">
    <p style="margin:0;color:#991b1b;font-size:13px;font-weight:600;">Reference: {reference_number}</p>
    <p style="margin:4px 0 0;color:#991b1b;font-size:13px;">Discovered: {discovered_at}</p>
  </td>
  </tr>
  </table>

  <!-- Incident Summary -->
  <h2 style="margin:0 0 8px;color:#1e293b;font-size:16px;font-weight:600;">What Happened</h2>
  <p style="margin:0 0 20px;color:#1e293b;font-size:14px;line-height:1.6;">
    {incident_summary}
  </p>

  <!-- Affected Data -->
  <h2 style="margin:0 0 8px;color:#1e293b;font-size:16px;font-weight:600;">Information Affected</h2>
  <p style="margin:0 0 8px;color:#64748b;font-size:14px;">
    The following categories of personal information may have been affected:
  </p>
  <ul style="margin:0 0 20px;padding-left:20px;">
    {categories_html}
  </ul>

  <!-- Consequences -->
  <h2 style="margin:0 0 8px;color:#1e293b;font-size:16px;font-weight:600;">Potential Risks</h2>
  <p style="margin:0 0 20px;color:#1e293b;font-size:14px;line-height:1.6;">
    {likely_consequences}
  </p>

  <!-- Containment -->
  <h2 style="margin:0 0 8px;color:#1e293b;font-size:16px;font-weight:600;">Steps We Have Taken</h2>
  <p style="margin:0 0 20px;color:#1e293b;font-size:14px;line-height:1.6;">
    {containment_steps}
  </p>

  <!-- Recommended Actions -->
  <h2 style="margin:0 0 8px;color:#1e293b;font-size:16px;font-weight:600;">What You Can Do</h2>
  <p style="margin:0 0 20px;color:#1e293b;font-size:14px;line-height:1.6;">
    {recommended_actions}
  </p>

  <!-- Contact -->
  <h2 style="margin:0 0 8px;color:#1e293b;font-size:16px;font-weight:600;">Contact Us</h2>
  <p style="margin:0 0 8px;color:#1e293b;font-size:14px;line-height:1.6;">
    If you have questions or concerns about this incident, please contact our Data Protection Officer:
  </p>
  <p style="margin:0 0 20px;color:#1e293b;font-size:14px;line-height:1.6;font-weight:500;">
    {dpo_contact}
  </p>

  <p style="margin:0 0 8px;color:#64748b;font-size:13px;line-height:1.5;">
    You also have the right to file a complaint with the National Privacy Commission (NPC)
    at <a href="https://www.privacy.gov.ph" style="color:#d63384;">www.privacy.gov.ph</a>.
  </p>
</td>
</tr>

<!-- Footer -->
<tr>
<td style="padding:16px 32px;background-color:#f8fafc;border-top:1px solid #e2e8f0;">
  <p style="margin:0 0 4px;color:#94a3b8;font-size:13px;line-height:1.5;">
    This notification is sent in compliance with RA 10173 (Data Privacy Act of 2012)
    and NPC Circular 16-03.
  </p>
  <p style="margin:0;color:#94a3b8;font-size:13px;line-height:1.5;">
    Reference: {reference_number} | {clinic_name}
  </p>
</td>
</tr>

</table>
</td></tr>
</table>
</body>
</html>"#,
        clinic_name = html_escape(clinic_name),
        recipient_name = html_escape(recipient_name),
        reference_number = html_escape(reference_number),
        discovered_at = html_escape(discovered_at),
        incident_summary = html_escape(incident_summary),
        categories_html = categories_html,
        likely_consequences = html_escape(likely_consequences),
        containment_steps = html_escape(containment_steps),
        recommended_actions = html_escape(recommended_actions),
        dpo_contact = html_escape(dpo_contact),
    )
}

/// Basic HTML escaping for user-provided content in email templates.
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
     .replace('\'', "&#39;")
}
