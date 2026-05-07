use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct ClinicSettingsRow {
    pub name:       String,
    pub email:      Option<String>,
    pub phone:      Option<String>,
    pub website:    Option<String>,
    pub about:      Option<String>,
    pub appointment_interval_minutes: i32,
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
}
