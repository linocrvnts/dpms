use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub struct BranchRow {
    pub id:         Uuid,
    pub name:       String,
    pub address:    Option<String>,
    pub phone:      Option<String>,
    pub email:      Option<String>,
    pub is_active:  bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct Branch {
    pub id:         Uuid,
    pub name:       String,
    pub address:    Option<String>,
    pub phone:      Option<String>,
    pub email:      Option<String>,
    pub is_active:  bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<BranchRow> for Branch {
    fn from(r: BranchRow) -> Self {
        Branch {
            id:         r.id,
            name:       r.name,
            address:    r.address,
            phone:      r.phone,
            email:      r.email,
            is_active:  r.is_active,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(InputObject)]
pub struct CreateBranchInput {
    pub name:    String,
    pub address: Option<String>,
    pub phone:   Option<String>,
    pub email:   Option<String>,
}

#[derive(InputObject)]
pub struct UpdateBranchInput {
    pub name:      Option<String>,
    pub address:   Option<String>,
    pub phone:     Option<String>,
    pub email:     Option<String>,
    pub is_active: Option<bool>,
}
