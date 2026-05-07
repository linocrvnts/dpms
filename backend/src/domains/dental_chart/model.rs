use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Database row ──────────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct DentalChartRow {
    pub patient_id: Uuid,
    pub chart_data: serde_json::Value, // JSONB
    pub notes:      Option<String>,
    pub updated_at: DateTime<Utc>,
}

// ── GraphQL output type ───────────────────────────────────────────────────────

#[derive(SimpleObject, Debug)]
pub struct DentalChart {
    pub patient_id: Uuid,
    /// JSON string of the chart data.
    /// Structure: { "1": { "O": "caries", "M": "restored", ... }, ... }
    /// Tooth numbers: Universal 1–32 (permanent), A–T (primary)
    /// Surfaces: O=Occlusal/Incisal, M=Mesial, D=Distal, B=Buccal, L=Lingual
    /// Conditions: null=healthy, "caries","restored","crown","missing","rct",
    ///             "implant","fpd","veneer","sealant","onlay_inlay","fractured","observe"
    pub chart_data: String,
    pub notes:      Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl From<DentalChartRow> for DentalChart {
    fn from(r: DentalChartRow) -> Self {
        DentalChart {
            patient_id: r.patient_id,
            chart_data: r.chart_data.to_string(),
            notes:      r.notes,
            updated_at: r.updated_at,
        }
    }
}

// ── Input type ────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct UpsertDentalChartInput {
    /// JSON string of the full chart data object.
    pub chart_data: String,
    pub notes:      Option<String>,
}
