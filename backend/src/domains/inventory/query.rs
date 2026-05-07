use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{InventoryFilter, InventoryItem, InventoryItemRow, InventoryPage};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct InventoryQuery;

#[Object]
impl InventoryQuery {
    async fn inventory_item(&self, ctx: &Context<'_>, id: Uuid) -> AppResult<InventoryItem> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as_unchecked!(
            InventoryItemRow,
            r#"SELECT i.id, i.branch_id, i.name, i.category, i.unit,
                      i.stock_quantity, i.min_stock_quantity,
                      i.unit_cost_cents, i.supplier, i.notes,
                      i.created_at, i.updated_at,
                      b.name AS branch_name
               FROM inventory_items i
               LEFT JOIN branches b ON b.id = i.branch_id
               WHERE i.id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Item {} not found", id)).extend())?;

        Ok(row.into())
    }

    async fn inventory(
        &self,
        ctx: &Context<'_>,
        filter: Option<InventoryFilter>,
    ) -> AppResult<InventoryPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let f = filter.unwrap_or(InventoryFilter {
            search:         None,
            category:       None,
            branch_id:      None,
            warehouse_only: None,
            low_stock_only: None,
            page:           None,
            page_size:      None,
        });

        let page      = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset    = ((page - 1) * page_size) as i64;
        let search    = f.search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));
        let low_stock      = f.low_stock_only.unwrap_or(false);
        let warehouse_only = f.warehouse_only.unwrap_or(false);

        let rows = sqlx::query_as_unchecked!(
            InventoryItemRow,
            r#"SELECT i.id, i.branch_id, i.name, i.category, i.unit,
                      i.stock_quantity, i.min_stock_quantity,
                      i.unit_cost_cents, i.supplier, i.notes,
                      i.created_at, i.updated_at,
                      b.name AS branch_name
               FROM inventory_items i
               LEFT JOIN branches b ON b.id = i.branch_id
               WHERE
                 ($1::text IS NULL OR LOWER(i.name) LIKE $1)
                 AND ($2::text IS NULL OR i.category = $2)
                 AND ($3::uuid IS NULL OR i.branch_id = $3)
                 AND ($4 = false OR i.branch_id IS NULL)
                 AND ($5 = false OR i.stock_quantity <= i.min_stock_quantity)
               ORDER BY i.category, i.name
               LIMIT $6 OFFSET $7"#,
            search.clone(),
            f.category,
            f.branch_id,
            warehouse_only,
            low_stock,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM inventory_items i
               WHERE
                 ($1::text IS NULL OR LOWER(i.name) LIKE $1)
                 AND ($2::text IS NULL OR i.category = $2)
                 AND ($3::uuid IS NULL OR i.branch_id = $3)
                 AND ($4 = false OR i.branch_id IS NULL)
                 AND ($5 = false OR i.stock_quantity <= i.min_stock_quantity)"#,
            search as Option<String>,
            f.category,
            f.branch_id,
            warehouse_only,
            low_stock,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        Ok(InventoryPage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page,
            page_size,
        })
    }
}
