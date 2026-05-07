use async_graphql::{Enum, InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "stock_status", rename_all = "snake_case")]
pub enum StockStatus {
    InStock,
    LowStock,
    OutOfStock,
}

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct InventoryItemRow {
    pub id:                 Uuid,
    pub branch_id:          Option<Uuid>,
    pub name:               String,
    pub category:           String,
    pub unit:               String,
    pub stock_quantity:     i32,
    pub min_stock_quantity: i32,
    pub unit_cost_cents:    i64,
    pub supplier:           Option<String>,
    pub notes:              Option<String>,
    pub created_at:         DateTime<Utc>,
    pub updated_at:         DateTime<Utc>,
    // Joined
    pub branch_name:        Option<String>,
}

#[derive(SimpleObject, Debug)]
pub struct InventoryItem {
    pub id:                 Uuid,
    pub branch_id:          Option<Uuid>,
    pub branch_name:        Option<String>,
    pub name:               String,
    pub category:           String,
    pub unit:               String,
    pub stock_quantity:     i32,
    pub min_stock_quantity: i32,
    pub unit_cost_cents:    i64,
    pub supplier:           Option<String>,
    pub notes:              Option<String>,
    /// Computed from stock_quantity vs min_stock_quantity
    pub stock_status:       StockStatus,
    pub created_at:         DateTime<Utc>,
}

impl From<InventoryItemRow> for InventoryItem {
    fn from(r: InventoryItemRow) -> Self {
        let stock_status = if r.stock_quantity == 0 {
            StockStatus::OutOfStock
        } else if r.stock_quantity <= r.min_stock_quantity {
            StockStatus::LowStock
        } else {
            StockStatus::InStock
        };

        InventoryItem {
            id:                 r.id,
            branch_id:          r.branch_id,
            branch_name:        r.branch_name,
            name:               r.name,
            category:           r.category,
            unit:               r.unit,
            stock_quantity:     r.stock_quantity,
            min_stock_quantity: r.min_stock_quantity,
            unit_cost_cents:    r.unit_cost_cents,
            supplier:           r.supplier,
            notes:              r.notes,
            stock_status,
            created_at:         r.created_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct InventoryPage {
    pub items: Vec<InventoryItem>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

// ── Input types ──────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateInventoryItemInput {
    /// NULL = warehouse/central stock, set to a branch UUID for branch stock
    pub branch_id:          Option<Uuid>,
    pub name:               String,
    pub category:           String,
    pub unit:               String,
    pub stock_quantity:     i32,
    pub min_stock_quantity: i32,
    pub unit_cost_cents:    i64,
    pub supplier:           Option<String>,
    pub notes:              Option<String>,
}

#[derive(InputObject)]
pub struct UpdateInventoryItemInput {
    pub branch_id:          Option<Uuid>,
    pub name:               Option<String>,
    pub category:           Option<String>,
    pub unit:               Option<String>,
    pub min_stock_quantity: Option<i32>,
    pub unit_cost_cents:    Option<i64>,
    pub supplier:           Option<String>,
    pub notes:              Option<String>,
}

#[derive(InputObject)]
pub struct AdjustStockInput {
    /// Positive to add stock, negative to deduct
    pub delta:  i32,
    pub reason: Option<String>,
}

#[derive(InputObject)]
pub struct InventoryFilter {
    pub search:        Option<String>,
    pub category:      Option<String>,
    /// NULL = all locations, specific UUID = that branch, "warehouse" sentinel handled in resolver
    pub branch_id:     Option<Uuid>,
    pub warehouse_only: Option<bool>,
    pub low_stock_only: Option<bool>,
    pub page:          Option<i32>,
    pub page_size:     Option<i32>,
}
