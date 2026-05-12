use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "insurance_coverage", rename_all = "snake_case")]
pub enum InsuranceCoverage {
    FullyCovered,
    PartiallyCovered,
    NotCovered,
}

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct TreatmentRow {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub duration_minutes: i32,
    pub base_price_cents: i64,
    pub insurance_coverage: InsuranceCoverage,
    pub is_active: bool,
    pub is_multi_session: bool,
    pub default_sessions: Option<i32>,
    pub default_payment_mode: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct Treatment {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub duration_minutes: i32,
    /// Price in cents to avoid floating-point issues
    pub base_price_cents: i64,
    pub insurance_coverage: InsuranceCoverage,
    pub is_active: bool,
    pub is_multi_session: bool,
    pub default_sessions: Option<i32>,
    pub default_payment_mode: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<TreatmentRow> for Treatment {
    fn from(r: TreatmentRow) -> Self {
        Treatment {
            id: r.id,
            name: r.name,
            category: r.category,
            description: r.description,
            duration_minutes: r.duration_minutes,
            base_price_cents: r.base_price_cents,
            insurance_coverage: r.insurance_coverage,
            is_active: r.is_active,
            is_multi_session: r.is_multi_session,
            default_sessions: r.default_sessions,
            default_payment_mode: r.default_payment_mode,
            created_at: r.created_at,
        }
    }
}

#[derive(InputObject)]
pub struct CreateTreatmentInput {
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub duration_minutes: i32,
    pub base_price_cents: i64,
    pub insurance_coverage: InsuranceCoverage,
    pub is_multi_session: Option<bool>,
    pub default_sessions: Option<i32>,
    pub default_payment_mode: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateTreatmentInput {
    pub name: Option<String>,
    pub category: Option<String>,
    pub description: Option<String>,
    pub duration_minutes: Option<i32>,
    pub base_price_cents: Option<i64>,
    pub insurance_coverage: Option<InsuranceCoverage>,
    pub is_active: Option<bool>,
    pub is_multi_session: Option<bool>,
    pub default_sessions: Option<i32>,
    pub default_payment_mode: Option<String>,
}
