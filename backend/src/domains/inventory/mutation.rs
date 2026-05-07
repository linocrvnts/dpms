use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{AdjustStockInput, CreateInventoryItemInput, InventoryItem, InventoryItemRow, UpdateInventoryItemInput};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::domains::notifications::create::notify_low_stock;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Default)]
pub struct InventoryMutation;

#[Object]
impl InventoryMutation {
    async fn create_inventory_item(
        &self,
        ctx: &Context<'_>,
        input: CreateInventoryItemInput,
    ) -> AppResult<InventoryItem> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as_unchecked!(
            InventoryItemRow,
            r#"INSERT INTO inventory_items (id, branch_id, name, category, unit, stock_quantity,
                                            min_stock_quantity, unit_cost_cents, supplier, notes)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
               RETURNING id, branch_id, name, category, unit, stock_quantity, min_stock_quantity,
                         unit_cost_cents, supplier, notes, created_at, updated_at,
                         NULL::text AS branch_name"#,
            Uuid::new_v4(),
            input.branch_id,
            input.name,
            input.category,
            input.unit,
            input.stock_quantity,
            input.min_stock_quantity,
            input.unit_cost_cents,
            input.supplier,
            input.notes,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Add branch_name via a second query since INSERT doesn't support JOIN
        let branch_name = if let Some(bid) = input.branch_id {
            sqlx::query_scalar!("SELECT name FROM branches WHERE id = $1", bid)
                .fetch_optional(pool).await.ok().flatten()
        } else { None };

        let mut item: InventoryItem = row.into();
        item.branch_name = branch_name;

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "created", "inventory",
            Some(&item.id.to_string()),
            Some(&item.name),
            None, app_ctx).await;

        Ok(item)
    }

    async fn update_inventory_item(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateInventoryItemInput,
    ) -> AppResult<InventoryItem> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as_unchecked!(
            InventoryItemRow,
            r#"UPDATE inventory_items SET
                 branch_id          = COALESCE($1, branch_id),
                 name               = COALESCE($2, name),
                 category           = COALESCE($3, category),
                 unit               = COALESCE($4, unit),
                 min_stock_quantity = COALESCE($5, min_stock_quantity),
                 unit_cost_cents    = COALESCE($6, unit_cost_cents),
                 supplier           = COALESCE($7, supplier),
                 notes              = COALESCE($8, notes),
                 updated_at         = NOW()
               WHERE id = $9
               RETURNING id, branch_id, name, category, unit, stock_quantity, min_stock_quantity,
                         unit_cost_cents, supplier, notes, created_at, updated_at,
                         NULL::text AS branch_name"#,
            input.branch_id,
            input.name,
            input.category,
            input.unit,
            input.min_stock_quantity,
            input.unit_cost_cents,
            input.supplier,
            input.notes,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Item {} not found", id)).extend())?;

        // Fetch branch name
        let branch_name = if let Some(bid) = row.branch_id {
            sqlx::query_scalar!("SELECT name FROM branches WHERE id = $1", bid)
                .fetch_optional(pool).await.ok().flatten()
        } else { None };

        let mut item: InventoryItem = row.into();
        item.branch_name = branch_name;

        // Audit — non-fatal
        let claims = app_ctx.require_auth_checked(pool).await.ok();
        let _ = audit(pool,
            claims.as_ref().map(|c| Uuid::parse_str(&c.sub).ok()).flatten(),
            claims.as_ref().map(|c| c.name.as_str()),
            "updated", "inventory",
            Some(&item.id.to_string()),
            Some(&item.name),
            None, app_ctx).await;

        Ok(item)
    }

    /// Adjust stock level. Positive delta = restock, negative = consumption.
    /// Logs the adjustment in stock_adjustments for audit trail.
    async fn adjust_stock(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: AdjustStockInput,
    ) -> AppResult<InventoryItem> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        let row = sqlx::query_as!(
            InventoryItemRow,
            r#"UPDATE inventory_items
               SET stock_quantity = GREATEST(0, stock_quantity + $1),
                   updated_at = NOW()
               WHERE id = $2
               RETURNING id, branch_id, name, category, unit, stock_quantity, min_stock_quantity,
                         unit_cost_cents, supplier, notes, created_at, updated_at,
                         NULL::text AS branch_name"#,
            input.delta,
            id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound(format!("Item {} not found", id)).extend())?;

        // Audit log
        let user_id = uuid::Uuid::parse_str(&claims.sub).ok();
        sqlx::query!(
            r#"INSERT INTO stock_adjustments (id, item_id, delta, reason, adjusted_by)
               VALUES ($1, $2, $3, $4, $5)"#,
            Uuid::new_v4(),
            id,
            input.delta,
            input.reason,
            user_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)
        .gql()?;

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Check low stock before converting row
        let is_low = row.stock_quantity <= row.min_stock_quantity && input.delta < 0;
        let item_name = row.name.clone();
        let item_unit = row.unit.clone();
        let item_qty  = row.stock_quantity;
        let branch_id = row.branch_id;

        let mut item: InventoryItem = row.into();

        // Fetch branch name
        if let Some(bid) = branch_id {
            item.branch_name = sqlx::query_scalar!("SELECT name FROM branches WHERE id = $1", bid)
                .fetch_optional(pool).await.ok().flatten();
        }

        // Fire low stock notification — non-fatal
        if is_low {
            let _ = notify_low_stock(pool, &item_name, item_qty, &item_unit).await;
        }

        // Audit — non-fatal
        let action = if input.delta >= 0 { "updated" } else { "updated" };
        let detail = format!("Stock adjusted by {} (reason: {})",
            input.delta,
            input.reason.as_deref().unwrap_or("—"));
        let _ = audit(pool,
            Some(uuid::Uuid::parse_str(&claims.sub).unwrap_or_else(|_| Uuid::nil())),
            Some(claims.name.as_str()),
            action, "inventory",
            Some(&id.to_string()),
            Some(&item_name),
            Some(&detail), app_ctx).await;

        Ok(item)
    }
}
