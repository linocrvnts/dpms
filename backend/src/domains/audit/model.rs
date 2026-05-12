use async_graphql::{Enum, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "audit_action", rename_all = "snake_case")]
pub enum AuditAction {
    Created,
    Updated,
    Deleted,
    Login,
    Logout,
    PasswordChanged,
    Invited,
    InviteAccepted,
    InviteResent,
    InviteRevoked,
    /// PHI read access — HIPAA §164.312(b)
    Accessed,
    /// DPA (RA 10173): consent granted
    ConsentGranted,
    /// DPA (RA 10173): consent withdrawn
    ConsentWithdrawn,
    /// DPA (RA 10173): personal data exported (portability)
    DataExported,
    /// DPA (RA 10173): breach reported to NPC
    BreachReported,
    /// DPA (RA 10173): data subject request submitted
    DsrSubmitted,
    /// DPA (RA 10173): data subject request fulfilled
    DsrFulfilled,
}

#[derive(Debug, FromRow)]
pub struct AuditLogRow {
    pub id:            Uuid,
    pub _user_id:      Option<Uuid>,
    pub user_name:     Option<String>,
    pub action:        AuditAction,
    pub resource_type: String,
    pub resource_id:   Option<String>,
    pub resource_name: Option<String>,
    pub details:       Option<String>,
    pub user_avatar_key: Option<String>,
    /// DPA (RA 10173) / NPC Circular 2016-01: client source IP
    pub ip_address:    Option<String>,
    /// DPA (RA 10173): client user agent for breach investigation
    pub user_agent:    Option<String>,
    pub created_at:    DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct AuditLog {
    pub id:            Uuid,
    pub user_name:     Option<String>,
    pub action:        AuditAction,
    pub resource_type: String,
    pub resource_id:   Option<String>,
    pub resource_name: Option<String>,
    pub details:       Option<String>,
    pub user_avatar_url: Option<String>,
    pub user_avatar_thumbnail_url: Option<String>,
    /// DPA (RA 10173) / NPC Circular 2016-01: client source IP
    pub ip_address:    Option<String>,
    /// DPA (RA 10173): client user agent
    pub user_agent:    Option<String>,
    pub created_at:    DateTime<Utc>,
}

impl AuditLogRow {
    pub fn into_log(self, cdn_domain: &str) -> AuditLog {
        let user_avatar_url = self.user_avatar_key.as_ref().and_then(|key| {
            if cdn_domain.is_empty() || key.is_empty() {
                None
            } else {
                Some(crate::domains::uploads::model::cdn_url(cdn_domain, key))
            }
        });
        let user_avatar_thumbnail_url = self.user_avatar_key.as_ref().and_then(|key| {
            if cdn_domain.is_empty() || key.is_empty() {
                return None;
            }
            crate::domains::uploads::model::thumbnail_key(key, 128)
                .map(|thumb_key| crate::domains::uploads::model::cdn_url(cdn_domain, &thumb_key))
        });
        AuditLog {
            id:            self.id,
            user_name:     self.user_name,
            action:        self.action,
            resource_type: self.resource_type,
            resource_id:   self.resource_id,
            resource_name: self.resource_name,
            details:       self.details,
            user_avatar_url,
            user_avatar_thumbnail_url,
            ip_address:    self.ip_address,
            user_agent:    self.user_agent,
            created_at:    self.created_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct AuditLogPage {
    pub items:     Vec<AuditLog>,
    pub total:     i64,
    pub page:      i32,
    pub page_size: i32,
}
