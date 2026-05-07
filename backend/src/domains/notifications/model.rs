use async_graphql::{Enum, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_type", rename_all = "snake_case")]
pub enum NotificationType {
    AppointmentReminder,
    LowStock,
    InvoiceOverdue,
    General,
}

#[derive(Debug, FromRow)]
pub struct NotificationRow {
    pub id:         Uuid,
    /// Fetched from DB for query filtering but not exposed in the GraphQL type.
    /// Prefixed with _ to suppress the unused-field warning.
    pub _user_id:   Option<Uuid>,
    pub r#type:     NotificationType,
    pub title:      String,
    pub body:       String,
    pub color:      String,
    pub is_urgent:  bool,
    pub is_read:    bool,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct Notification {
    pub id:         Uuid,
    pub r#type:     NotificationType,
    pub title:      String,
    pub body:       String,
    pub color:      String,
    pub is_urgent:  bool,
    pub is_read:    bool,
    pub created_at: DateTime<Utc>,
}

impl From<NotificationRow> for Notification {
    fn from(r: NotificationRow) -> Self {
        Notification {
            id:         r.id,
            r#type:     r.r#type,
            title:      r.title,
            body:       r.body,
            color:      r.color,
            is_urgent:  r.is_urgent,
            is_read:    r.is_read,
            created_at: r.created_at,
        }
    }
}
