use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct StaffRow {
    pub id:               Uuid,
    pub first_name:       String,
    pub last_name:        String,
    pub email:            String,
    pub role:             String,
    pub specialization:   Option<String>,
    pub phone:            Option<String>,
    pub bio:              Option<String>,
    pub years_experience: Option<i32>,
    pub branch_id:        Option<Uuid>,
    pub branch_name:      Option<String>,
    pub is_active:        bool,
    pub avatar_key:       Option<String>,
    pub has_pending_invite: bool,
    pub created_at:       DateTime<Utc>,
    pub updated_at:       DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct StaffMember {
    pub id:               Uuid,
    pub first_name:       String,
    pub last_name:        String,
    pub email:            String,
    pub role:             String,
    pub specialization:   Option<String>,
    pub phone:            Option<String>,
    pub bio:              Option<String>,
    pub years_experience: Option<i32>,
    pub branch_id:        Option<Uuid>,
    pub branch_name:      Option<String>,
    pub is_active:        bool,
    pub avatar_url:       Option<String>,
    /// CDN URL for the 128px thumbnail. Preferred for list views.
    pub avatar_thumbnail_url: Option<String>,
    /// True when the user has a pending (unaccepted) invite.
    pub has_pending_invite: bool,
    pub created_at:       DateTime<Utc>,
}

impl StaffRow {
    pub fn into_member(self, cdn_domain: &str) -> StaffMember {
        let avatar_url = self.avatar_key.as_ref().and_then(|key| {
            if cdn_domain.is_empty() || key.is_empty() {
                None
            } else {
                Some(crate::domains::uploads::model::cdn_url(cdn_domain, key))
            }
        });
        let avatar_thumbnail_url = self.avatar_key.as_ref().and_then(|key| {
            if cdn_domain.is_empty() || key.is_empty() {
                return None;
            }
            crate::domains::uploads::model::thumbnail_key(key, 128)
                .map(|thumb_key| crate::domains::uploads::model::cdn_url(cdn_domain, &thumb_key))
        });
        StaffMember {
            id:               self.id,
            first_name:       self.first_name,
            last_name:        self.last_name,
            email:            self.email,
            role:             self.role,
            specialization:   self.specialization,
            phone:            self.phone,
            bio:              self.bio,
            years_experience: self.years_experience,
            branch_id:        self.branch_id,
            branch_name:      self.branch_name,
            is_active:        self.is_active,
            avatar_url,
            avatar_thumbnail_url,
            has_pending_invite: self.has_pending_invite,
            created_at:       self.created_at,
        }
    }
}

#[derive(InputObject)]
pub struct UpdateStaffInput {
    pub specialization:   Option<String>,
    pub phone:            Option<String>,
    pub bio:              Option<String>,
    pub years_experience: Option<i32>,
    pub branch_id:        Option<Uuid>,
    pub is_active:        Option<bool>,
}
