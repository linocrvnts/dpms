use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct ClinicSettingsRow {
    pub name:       String,
    pub email:      Option<String>,
    pub phone:      Option<String>,
    pub website:    Option<String>,
    pub about:      Option<String>,
    pub appointment_interval_minutes: i32,
    pub npc_registration_number: Option<String>,
    pub npc_registration_date:   Option<NaiveDate>,
    pub dpo_name:   Option<String>,
    pub dpo_email:  Option<String>,
    pub minor_consent_age: i32,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct ClinicSettings {
    pub name:       String,
    pub email:      Option<String>,
    pub phone:      Option<String>,
    pub website:    Option<String>,
    pub about:      Option<String>,
    pub appointment_interval_minutes: i32,
    /// NPC registration number (NPC Circular 17-01)
    pub npc_registration_number: Option<String>,
    /// Date of NPC registration
    pub npc_registration_date: Option<NaiveDate>,
    /// Designated Data Protection Officer name
    pub dpo_name: Option<String>,
    /// DPO contact email
    pub dpo_email: Option<String>,
    /// Age below which guardian consent is required (default 18)
    pub minor_consent_age: i32,
    pub updated_at: DateTime<Utc>,
}

impl From<ClinicSettingsRow> for ClinicSettings {
    fn from(r: ClinicSettingsRow) -> Self {
        ClinicSettings {
            name:       r.name,
            email:      r.email,
            phone:      r.phone,
            website:    r.website,
            about:      r.about,
            appointment_interval_minutes: r.appointment_interval_minutes,
            npc_registration_number: r.npc_registration_number,
            npc_registration_date: r.npc_registration_date,
            dpo_name:   r.dpo_name,
            dpo_email:  r.dpo_email,
            minor_consent_age: r.minor_consent_age,
            updated_at: r.updated_at,
        }
    }
}

#[derive(InputObject)]
pub struct UpdateClinicSettingsInput {
    pub name:    Option<String>,
    pub email:   Option<String>,
    pub phone:   Option<String>,
    pub website: Option<String>,
    pub about:   Option<String>,
    pub appointment_interval_minutes: Option<i32>,
    pub npc_registration_number: Option<String>,
    pub npc_registration_date: Option<NaiveDate>,
    pub dpo_name: Option<String>,
    pub dpo_email: Option<String>,
    pub minor_consent_age: Option<i32>,
}
