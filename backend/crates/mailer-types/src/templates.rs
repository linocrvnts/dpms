//! Email templates — HTML body generation.
//!
//! HIPAA: Templates must produce generic notification content only.
//! No PHI (patient names, health data, appointment details) in email bodies.

use crate::job::{TemplateData, TemplateType};

/// Build the HTML email body for the given template type and data.
pub fn build_email_body(template_type: &TemplateType, data: &TemplateData) -> String {
    match (template_type, data) {
        (TemplateType::StaffInvite, TemplateData::StaffInvite {
            inviter_name, clinic_name, role, invite_link, expiry_hours,
        }) => build_staff_invite_body(inviter_name, clinic_name, role, invite_link, *expiry_hours),
        (TemplateType::PasswordReset, TemplateData::PasswordReset {
            first_name, clinic_name, reset_link, expiry_hours,
        }) => build_password_reset_body(first_name, clinic_name, reset_link, *expiry_hours),
        // Mismatched type/data — should never happen in practice
        _ => String::from("<p>Email template error.</p>"),
    }
}

fn build_staff_invite_body(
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
<td style="background-color:#206bc4;padding:24px 32px;">
  <h1 style="margin:0;color:#ffffff;font-size:20px;font-weight:600;">{clinic_name}</h1>
</td>
</tr>

<!-- Body -->
<tr>
<td style="padding:32px;">
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    Hi there,
  </p>
  <p style="margin:0 0 16px;color:#1e293b;font-size:16px;line-height:1.5;">
    <strong>{inviter_name}</strong> has invited you to join
    <strong>{clinic_name}</strong> as a <strong>{role_display}</strong>.
  </p>
  <p style="margin:0 0 24px;color:#1e293b;font-size:16px;line-height:1.5;">
    Click the button below to set your password and activate your account:
  </p>

  <!-- CTA Button -->
  <table role="presentation" cellpadding="0" cellspacing="0" style="margin:0 auto 24px;">
  <tr>
  <td style="background-color:#206bc4;border-radius:6px;">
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
    <a href="{invite_link}" style="color:#206bc4;font-size:13px;">{invite_link}</a>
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
        inviter_name = inviter_name,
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
<td style="background-color:#206bc4;padding:24px 32px;">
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
  <td style="background-color:#206bc4;border-radius:6px;">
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
    <a href="{reset_link}" style="color:#206bc4;font-size:13px;">{reset_link}</a>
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
