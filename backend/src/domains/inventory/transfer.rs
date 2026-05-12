use async_graphql::{Context, InputObject, Object, SimpleObject};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

// ── Model ─────────────────────────────────────────────────────────────────────

#[derive(Debug, FromRow)]
pub struct StockTransferRow {
    pub id:                 Uuid,
    pub from_item_id:       Uuid,
    pub to_item_id:         Uuid,
    pub item_name:          String,
    pub from_location_name: String,
    pub to_location_name:   String,
    pub quantity:           i32,
    pub notes:              Option<String>,
    pub _transferred_by:    Option<Uuid>,
    pub transferred_by_name: Option<String>,
    pub created_at:         DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct StockTransfer {
    pub id:                 Uuid,
    pub from_item_id:       Uuid,
    pub to_item_id:         Uuid,
    pub item_name:          String,
    pub from_location_name: String,
    pub to_location_name:   String,
    pub quantity:           i32,
    pub notes:              Option<String>,
    pub transferred_by_name: Option<String>,
    pub created_at:         DateTime<Utc>,
}

impl From<StockTransferRow> for StockTransfer {
    fn from(r: StockTransferRow) -> Self {
        StockTransfer {
            id:                  r.id,
            from_item_id:        r.from_item_id,
            to_item_id:          r.to_item_id,
            item_name:           r.item_name,
            from_location_name:  r.from_location_name,
            to_location_name:    r.to_location_name,
            quantity:            r.quantity,
            notes:               r.notes,
            transferred_by_name: r.transferred_by_name,
            created_at:          r.created_at,
        }
    }
}

#[derive(SimpleObject)]
pub struct StockTransferPage {
    pub items:     Vec<StockTransfer>,
    pub total:     i64,
    pub page:      i32,
    pub page_size: i32,
}

#[derive(InputObject)]
pub struct TransferStockInput {
    /// Source inventory item ID
    pub from_item_id: Uuid,
    /// Destination branch UUID, or null for warehouse.
    /// The item will be created at the destination if it doesn't exist yet.
    pub to_branch_id: Option<Uuid>,
    pub quantity:     i32,
    pub notes:        Option<String>,
}

#[derive(InputObject, Clone)]
pub struct BatchTransferLineInput {
    pub from_item_id:   Uuid,
    /// Destination branch UUID, or null for warehouse
    pub to_branch_id:   Option<Uuid>,
    pub quantity:       i32,
}

#[derive(InputObject)]
pub struct BatchTransferStockInput {
    pub lines: Vec<BatchTransferLineInput>,
    pub notes: Option<String>,
}

// ── Query ─────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct StockTransferQuery;

#[Object]
impl StockTransferQuery {
    /// Paginated transfer history, newest first.
    async fn stock_transfers(
        &self,
        ctx: &Context<'_>,
        item_id: Option<Uuid>,
        page: Option<i32>,
        page_size: Option<i32>,
    ) -> AppResult<StockTransferPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool      = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let page      = page.unwrap_or(1).max(1);
        let page_size = page_size.unwrap_or(20).clamp(1, 100);
        let offset    = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as!(
            StockTransferRow,
            r#"SELECT
                 t.id, t.from_item_id, t.to_item_id,
                 t.item_name, t.from_location_name, t.to_location_name,
                 t.quantity, t.notes, t.created_at,
                 t.transferred_by AS "_transferred_by: _",
                 CONCAT(u.first_name, ' ', u.last_name) AS transferred_by_name
               FROM stock_transfers t
               LEFT JOIN users u ON u.id = t.transferred_by
               WHERE ($1::uuid IS NULL OR t.from_item_id = $1 OR t.to_item_id = $1)
               ORDER BY t.created_at DESC
               LIMIT $2 OFFSET $3"#,
            item_id,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM stock_transfers
               WHERE ($1::uuid IS NULL OR from_item_id = $1 OR to_item_id = $1)"#,
            item_id,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        Ok(StockTransferPage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page,
            page_size,
        })
    }
}

// ── Mutation ──────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct StockTransferMutation;

#[Object]
impl StockTransferMutation {
    /// Transfer a batch of items between locations in a single transaction.
    async fn batch_transfer_stock(
        &self,
        ctx: &Context<'_>,
        input: BatchTransferStockInput,
    ) -> AppResult<Vec<StockTransfer>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        if input.lines.is_empty() {
            return Err(AppError::BadRequest("No items to transfer".into()).extend());
        }

        // Validate all lines before starting the transaction
        for line in &input.lines {
            if line.quantity <= 0 {
                return Err(AppError::BadRequest(
                    "All quantities must be greater than zero".into()
                ).extend());
            }
        }

        // Fetch all source items in one query to validate stock
        let from_ids: Vec<Uuid> = input.lines.iter().map(|l| l.from_item_id).collect();
        let source_items = sqlx::query!(
            r#"SELECT i.id, i.name, i.stock_quantity, COALESCE(b.name, 'Warehouse') AS location_name
               FROM inventory_items i
               LEFT JOIN branches b ON b.id = i.branch_id
               WHERE i.id = ANY($1)"#,
            &from_ids
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        for line in &input.lines {
            let src = source_items.iter().find(|s| s.id == line.from_item_id)
                .ok_or_else(|| AppError::NotFound(format!("Source item {} not found", line.from_item_id)).extend())?;
            if src.stock_quantity < line.quantity {
                return Err(AppError::BadRequest(format!(
                    "'{}' at {} has only {} units available, requested {}.",
                    src.name,
                    src.location_name.as_deref().unwrap_or("Warehouse"),
                    src.stock_quantity,
                    line.quantity
                )).extend());
            }
        }

        // Fetch destination location name for display
        let to_location_name = if let Some(bid) = input.lines.first().and_then(|l| l.to_branch_id) {
            sqlx::query_scalar!("SELECT name FROM branches WHERE id = $1", bid)
                .fetch_optional(pool)
                .await
                .map_err(AppError::Database)
                .gql()?
                .unwrap_or_else(|| "Branch".into())
        } else {
            "Warehouse".into()
        };

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;
        let mut transfer_ids: Vec<Uuid> = Vec::new();

        for line in &input.lines {
            let src = source_items.iter().find(|s| s.id == line.from_item_id).unwrap();
            let from_location = src.location_name.clone().unwrap_or_else(|| "Warehouse".into());

            // Find or create the item at the destination location.
            // If it doesn't exist yet, create it with stock_quantity = 0,
            // inheriting all attributes from the source item.
            let dest_id: Uuid = sqlx::query_scalar!(
                r#"SELECT id FROM inventory_items
                   WHERE name = $1
                     AND ($2::uuid IS NULL AND branch_id IS NULL
                          OR branch_id = $2)"#,
                src.name,
                line.to_branch_id,
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?
            .unwrap_or_else(|| Uuid::nil()); // sentinel — will create below

            let dest_id = if dest_id == Uuid::nil() {
                // Create the item at the destination with 0 stock
                let new_id = Uuid::new_v4();
                sqlx::query!(
                    r#"INSERT INTO inventory_items
                       (id, branch_id, name, category, unit, stock_quantity,
                        min_stock_quantity, unit_cost_cents, supplier, notes)
                       SELECT $1, $2, name, category, unit, 0,
                              min_stock_quantity, unit_cost_cents, supplier, notes
                       FROM inventory_items WHERE id = $3"#,
                    new_id,
                    line.to_branch_id,
                    line.from_item_id,
                )
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)
                .gql()?;
                new_id
            } else {
                dest_id
            };

            // Deduct from source
            sqlx::query!(
                "UPDATE inventory_items SET stock_quantity = stock_quantity - $1, updated_at = NOW() WHERE id = $2",
                line.quantity, line.from_item_id
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            // Add to destination
            sqlx::query!(
                "UPDATE inventory_items SET stock_quantity = stock_quantity + $1, updated_at = NOW() WHERE id = $2",
                line.quantity, dest_id
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            // Record transfer
            let tid = Uuid::new_v4();
            sqlx::query!(
                r#"INSERT INTO stock_transfers
                   (id, from_item_id, to_item_id, item_name, from_location_name, to_location_name,
                    quantity, notes, transferred_by)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)"#,
                tid,
                line.from_item_id,
                dest_id,
                src.name,
                from_location,
                to_location_name,
                line.quantity,
                input.notes,
                user_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;

            transfer_ids.push(tid);
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Fetch all created transfers
        let rows = sqlx::query_as!(
            StockTransferRow,
            r#"SELECT
                 t.id, t.from_item_id, t.to_item_id,
                 t.item_name, t.from_location_name, t.to_location_name,
                 t.quantity, t.notes, t.created_at,
                 t.transferred_by AS "_transferred_by: _",
                 CONCAT(u.first_name, ' ', u.last_name) AS transferred_by_name
               FROM stock_transfers t
               LEFT JOIN users u ON u.id = t.transferred_by
               WHERE t.id = ANY($1)
               ORDER BY t.item_name"#,
            &transfer_ids
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let transfers: Vec<StockTransfer> = rows.into_iter().map(Into::into).collect();

        // Audit — non-fatal (one entry summarising the batch)
        let item_count = transfers.len();
        let detail = format!("{} item(s) transferred to {}",
            item_count, to_location_name);
        let _ = audit(pool,
            user_id,
            Some(claims.name.as_str()),
            "created", "inventory",
            None,
            Some("Batch Transfer"),
            Some(&detail), app_ctx).await;

        Ok(transfers)
    }
    /// Transfer stock between locations. Creates the item at the destination if it doesn't exist.
    async fn transfer_stock(
        &self,
        ctx: &Context<'_>,
        input: TransferStockInput,
    ) -> AppResult<StockTransfer> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool    = ctx.data_unchecked::<PgPool>();
        let claims  = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        if input.quantity <= 0 {
            return Err(AppError::BadRequest("Quantity must be greater than zero".into()).extend());
        }

        // Fetch source item
        let from_item = sqlx::query!(
            r#"SELECT i.name, i.stock_quantity, i.branch_id, COALESCE(b.name, 'Warehouse') AS location_name
               FROM inventory_items i
               LEFT JOIN branches b ON b.id = i.branch_id
               WHERE i.id = $1"#,
            input.from_item_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Source item not found".into()).extend())?;

        // Validate not transferring to same location
        if from_item.branch_id == input.to_branch_id {
            return Err(AppError::BadRequest("Source and destination must be different".into()).extend());
        }

        // Validate sufficient stock
        if from_item.stock_quantity < input.quantity {
            return Err(AppError::BadRequest(format!(
                "Insufficient stock. {} has {} units available, requested {}.",
                from_item.location_name.as_deref().unwrap_or("Source"),
                from_item.stock_quantity,
                input.quantity
            )).extend());
        }

        let item_name          = from_item.name.clone();
        let from_location_name = from_item.location_name.unwrap_or_else(|| "Warehouse".into());

        // Get destination location name
        let to_location_name = if let Some(bid) = input.to_branch_id {
            sqlx::query_scalar!("SELECT name FROM branches WHERE id = $1", bid)
                .fetch_optional(pool).await.ok().flatten()
                .unwrap_or_else(|| "Branch".into())
        } else {
            "Warehouse".into()
        };

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Find or create destination item
        let dest_id: Option<Uuid> = sqlx::query_scalar!(
            r#"SELECT id FROM inventory_items
               WHERE name = $1
                 AND ($2::uuid IS NULL AND branch_id IS NULL OR branch_id = $2)"#,
            item_name,
            input.to_branch_id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let dest_id = match dest_id {
            Some(id) => id,
            None => {
                let new_id = Uuid::new_v4();
                sqlx::query!(
                    r#"INSERT INTO inventory_items
                       (id, branch_id, name, category, unit, stock_quantity,
                        min_stock_quantity, unit_cost_cents, supplier, notes)
                       SELECT $1, $2, name, category, unit, 0,
                              min_stock_quantity, unit_cost_cents, supplier, notes
                       FROM inventory_items WHERE id = $3"#,
                    new_id, input.to_branch_id, input.from_item_id,
                )
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)
                .gql()?;
                new_id
            }
        };

        // Deduct from source
        sqlx::query!(
            "UPDATE inventory_items SET stock_quantity = stock_quantity - $1, updated_at = NOW() WHERE id = $2",
            input.quantity, input.from_item_id
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Add to destination
        sqlx::query!(
            "UPDATE inventory_items SET stock_quantity = stock_quantity + $1, updated_at = NOW() WHERE id = $2",
            input.quantity, dest_id
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Record the transfer
        let transfer_id = Uuid::new_v4();
        sqlx::query!(
            r#"INSERT INTO stock_transfers
               (id, from_item_id, to_item_id, item_name, from_location_name, to_location_name,
                quantity, notes, transferred_by)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)"#,
            transfer_id,
            input.from_item_id,
            dest_id,
            item_name,
            from_location_name,
            to_location_name,
            input.quantity,
            input.notes,
            user_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Fetch the created transfer with user name
        let row = sqlx::query_as!(
            StockTransferRow,
            r#"SELECT
                 t.id, t.from_item_id, t.to_item_id,
                 t.item_name, t.from_location_name, t.to_location_name,
                 t.quantity, t.notes, t.created_at,
                 t.transferred_by AS "_transferred_by: _",
                 CONCAT(u.first_name, ' ', u.last_name) AS transferred_by_name
               FROM stock_transfers t
               LEFT JOIN users u ON u.id = t.transferred_by
               WHERE t.id = $1"#,
            transfer_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let transfer: StockTransfer = row.into();

        // Audit — non-fatal
        let detail = format!("{} unit(s) from {} to {}",
            transfer.quantity, transfer.from_location_name, transfer.to_location_name);
        let _ = audit(pool,
            user_id,
            Some(claims.name.as_str()),
            "created", "inventory",
            Some(&transfer.id.to_string()),
            Some(&transfer.item_name),
            Some(&detail), app_ctx).await;

        Ok(transfer)
    }
}
