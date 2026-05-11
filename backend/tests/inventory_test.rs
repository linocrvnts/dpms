#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, SEED_BRANCH_ID,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Create an inventory item via GraphQL and return its ID.
async fn create_item(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    name: &str,
    stock: i32,
    min_stock: i32,
) -> String {
    let vars = Variables::from_json(json!({
        "input": {
            "name": name,
            "category": "PPE",
            "unit": "Box",
            "stockQuantity": stock,
            "minStockQuantity": min_stock,
            "unitCostCents": 1000
        }
    }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation CreateInventoryItem($input: CreateInventoryItemInput!) {
            createInventoryItem(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "create_item errors: {:?}", resp.errors);
    resp.data.into_json().unwrap()["createInventoryItem"]["id"]
        .as_str().unwrap().to_string()
}

// ── createInventoryItem tests ─────────────────────────────────────────────────

#[sqlx::test]
async fn test_create_inventory_item_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "name": "Dental Mirrors",
            "category": "Instruments",
            "unit": "Pack of 10",
            "stockQuantity": 50,
            "minStockQuantity": 10,
            "unitCostCents": 2500,
            "supplier": "MedSupply Co."
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInventoryItem($input: CreateInventoryItemInput!) {
            createInventoryItem(input: $input) {
                id name category unit stockQuantity minStockQuantity
                unitCostCents supplier stockStatus
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let item = &data["createInventoryItem"];
    assert_eq!(item["name"], "Dental Mirrors");
    assert_eq!(item["category"], "Instruments");
    assert_eq!(item["stockQuantity"], 50);
    assert_eq!(item["minStockQuantity"], 10);
    assert_eq!(item["unitCostCents"], 2500);
    assert_eq!(item["supplier"], "MedSupply Co.");
    assert_eq!(item["stockStatus"], "IN_STOCK"); // 50 > 10

    // Assert — DB: persisted
    let item_id = Uuid::parse_str(item["id"].as_str().unwrap()).unwrap();
    let db_name: String = sqlx::query_scalar!(
        "SELECT name FROM inventory_items WHERE id = $1", item_id
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_name, "Dental Mirrors");

    // Assert — audit
    assert_audit_logged(&pool, "inventory", "created").await;
}

#[sqlx::test]
async fn test_create_inventory_item_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "input": { "name": "X", "category": "Y", "unit": "Z",
                   "stockQuantity": 1, "minStockQuantity": 0, "unitCostCents": 100 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInventoryItem($input: CreateInventoryItemInput!) {
            createInventoryItem(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── adjustStock tests ─────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_adjust_stock_positive_delta(pool: PgPool) {
    // Arrange — create item with 10 units
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Gloves", 10, 5).await;

    // Act — add 20 units
    let vars = Variables::from_json(json!({
        "id": item_id,
        "input": { "delta": 20, "reason": "Restocked from supplier" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AdjustStock($id: UUID!, $input: AdjustStockInput!) {
            adjustStock(id: $id, input: $input) { stockQuantity stockStatus }
        }"#,
        vars,
    ).await;

    // Assert — 10 + 20 = 30
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["adjustStock"]["stockQuantity"], 30);
    assert_eq!(data["adjustStock"]["stockStatus"], "IN_STOCK");

    // Assert — DB: stock_adjustments row created
    let adj_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM stock_adjustments WHERE item_id = $1 AND delta = 20",
        Uuid::parse_str(&item_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(adj_count, 1, "Stock adjustment should be recorded");
}

#[sqlx::test]
async fn test_adjust_stock_negative_delta_floors_at_zero(pool: PgPool) {
    // Arrange — create item with 5 units
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Masks", 5, 10).await;

    // Act — deduct 100 (more than available)
    let vars = Variables::from_json(json!({
        "id": item_id,
        "input": { "delta": -100, "reason": "Bulk consumption" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AdjustStock($id: UUID!, $input: AdjustStockInput!) {
            adjustStock(id: $id, input: $input) { stockQuantity stockStatus }
        }"#,
        vars,
    ).await;

    // Assert — GREATEST(0, 5 + (-100)) = 0
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["adjustStock"]["stockQuantity"], 0);
    assert_eq!(data["adjustStock"]["stockStatus"], "OUT_OF_STOCK");

    // Assert — DB: stock is 0
    let db_qty: i32 = sqlx::query_scalar!(
        "SELECT stock_quantity FROM inventory_items WHERE id = $1",
        Uuid::parse_str(&item_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_qty, 0);
}

#[sqlx::test]
async fn test_adjust_stock_low_stock_fires_notification(pool: PgPool) {
    // Arrange — item with stock=6, min=5 (currently in stock)
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Resin", 6, 5).await;

    // Act — deduct 2 → stock=4, below min=5 → low stock notification
    let vars = Variables::from_json(json!({
        "id": item_id,
        "input": { "delta": -2, "reason": "Used in procedure" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AdjustStock($id: UUID!, $input: AdjustStockInput!) {
            adjustStock(id: $id, input: $input) { stockQuantity stockStatus }
        }"#,
        vars,
    ).await;

    // Assert — low stock
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["adjustStock"]["stockQuantity"], 4);
    assert_eq!(data["adjustStock"]["stockStatus"], "LOW_STOCK");

    // Assert — DB: notification created for low stock
    let notif_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM notifications WHERE title = 'Low inventory alert'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(notif_count >= 1, "Low stock notification should be created");
}

#[sqlx::test]
async fn test_adjust_stock_nonexistent_item(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "delta": 5 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AdjustStock($id: UUID!, $input: AdjustStockInput!) {
            adjustStock(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("NOT_FOUND"));
}

#[sqlx::test]
async fn test_adjust_stock_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "delta": 1 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AdjustStock($id: UUID!, $input: AdjustStockInput!) {
            adjustStock(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── transferStock tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_transfer_stock_between_locations(pool: PgPool) {
    // Arrange — warehouse item with 20 units, transfer 8 to Main Branch
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Lidocaine", 20, 5).await;

    // Act — transfer 8 to the seed branch
    let vars = Variables::from_json(json!({
        "input": {
            "fromItemId": item_id,
            "toBranchId": SEED_BRANCH_ID,
            "quantity": 8,
            "notes": "Weekly restock"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation TransferStock($input: TransferStockInput!) {
            transferStock(input: $input) {
                itemName fromLocationName toLocationName quantity notes
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let t = &data["transferStock"];
    assert_eq!(t["itemName"], "Lidocaine");
    assert_eq!(t["fromLocationName"], "Warehouse");
    assert_eq!(t["toLocationName"], "Main Branch");
    assert_eq!(t["quantity"], 8);

    // Assert — DB: source stock reduced (20 - 8 = 12)
    let src_qty: i32 = sqlx::query_scalar!(
        "SELECT stock_quantity FROM inventory_items WHERE id = $1",
        Uuid::parse_str(&item_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(src_qty, 12);

    // Assert — DB: destination item created with 8 units
    let dest_qty: i32 = sqlx::query_scalar!(
        r#"SELECT stock_quantity FROM inventory_items
           WHERE name = 'Lidocaine' AND branch_id = $1"#,
        Uuid::parse_str(SEED_BRANCH_ID).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(dest_qty, 8);

    // Assert — DB: transfer record exists
    let transfer_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM stock_transfers WHERE item_name = 'Lidocaine'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(transfer_count, 1);
}

#[sqlx::test]
async fn test_transfer_stock_rejects_insufficient_stock(pool: PgPool) {
    // Arrange — item with 3 units, try to transfer 10
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Floss", 3, 1).await;

    // Act
    let vars = Variables::from_json(json!({
        "input": { "fromItemId": item_id, "toBranchId": SEED_BRANCH_ID, "quantity": 10 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation TransferStock($input: TransferStockInput!) {
            transferStock(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("Insufficient stock"));
}

#[sqlx::test]
async fn test_transfer_stock_rejects_same_location(pool: PgPool) {
    // Arrange — item at Main Branch, try to transfer to Main Branch
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let _branch_id = Uuid::parse_str(SEED_BRANCH_ID).unwrap();
    let vars = Variables::from_json(json!({
        "input": {
            "branchId": SEED_BRANCH_ID,
            "name": "Branch Gloves", "category": "PPE", "unit": "Box",
            "stockQuantity": 10, "minStockQuantity": 2, "unitCostCents": 500
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInventoryItem($input: CreateInventoryItemInput!) {
            createInventoryItem(input: $input) { id }
        }"#,
        vars,
    ).await;
    let item_id = resp.data.into_json().unwrap()["createInventoryItem"]["id"]
        .as_str().unwrap().to_string();

    // Act — transfer to same branch
    let vars = Variables::from_json(json!({
        "input": { "fromItemId": item_id, "toBranchId": SEED_BRANCH_ID, "quantity": 5 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation TransferStock($input: TransferStockInput!) {
            transferStock(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("different"));
}

#[sqlx::test]
async fn test_transfer_stock_rejects_zero_quantity(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Gauze", 10, 2).await;

    let vars = Variables::from_json(json!({
        "input": { "fromItemId": item_id, "toBranchId": SEED_BRANCH_ID, "quantity": 0 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation TransferStock($input: TransferStockInput!) {
            transferStock(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_inventory_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(
        &schema, &ctx,
        r#"query { inventory { items { id } } }"#,
    ).await;

    assert_unauthorized(&resp);
}

// ── batchTransferStock tests ──────────────────────────────────────────────────

#[sqlx::test]
async fn test_batch_transfer_stock_success(pool: PgPool) {
    // Arrange — 2 warehouse items, transfer both to Main Branch in one call
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let item1_id = create_item(&schema, &ctx, "Gloves", 20, 5).await;
    let item2_id = create_item(&schema, &ctx, "Masks", 30, 10).await;

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "lines": [
                { "fromItemId": item1_id, "toBranchId": SEED_BRANCH_ID, "quantity": 8 },
                { "fromItemId": item2_id, "toBranchId": SEED_BRANCH_ID, "quantity": 12 }
            ],
            "notes": "Weekly branch restock"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchTransferStock($input: BatchTransferStockInput!) {
            batchTransferStock(input: $input) {
                itemName fromLocationName toLocationName quantity
            }
        }"#,
        vars,
    ).await;

    // Assert — response: 2 transfers returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let transfers = data["batchTransferStock"].as_array().unwrap();
    assert_eq!(transfers.len(), 2);

    // Assert — DB: source stock reduced
    let gloves_qty: i32 = sqlx::query_scalar!(
        "SELECT stock_quantity FROM inventory_items WHERE id = $1",
        Uuid::parse_str(&item1_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(gloves_qty, 12, "Gloves: 20 - 8 = 12");

    let masks_qty: i32 = sqlx::query_scalar!(
        "SELECT stock_quantity FROM inventory_items WHERE id = $1",
        Uuid::parse_str(&item2_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(masks_qty, 18, "Masks: 30 - 12 = 18");

    // Assert — DB: destination items created at branch with correct stock
    let branch_id = Uuid::parse_str(SEED_BRANCH_ID).unwrap();
    let dest_gloves: i32 = sqlx::query_scalar!(
        "SELECT stock_quantity FROM inventory_items WHERE name = 'Gloves' AND branch_id = $1",
        branch_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(dest_gloves, 8);

    let dest_masks: i32 = sqlx::query_scalar!(
        "SELECT stock_quantity FROM inventory_items WHERE name = 'Masks' AND branch_id = $1",
        branch_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(dest_masks, 12);

    // Assert — DB: 2 transfer records
    let transfer_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM stock_transfers WHERE notes = 'Weekly branch restock'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(transfer_count, 2);
}

#[sqlx::test]
async fn test_batch_transfer_rejects_zero_quantity(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Gloves", 20, 5).await;

    // Act — one line with quantity 0
    let vars = Variables::from_json(json!({
        "input": {
            "lines": [
                { "fromItemId": item_id, "toBranchId": SEED_BRANCH_ID, "quantity": 0 }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchTransferStock($input: BatchTransferStockInput!) {
            batchTransferStock(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_batch_transfer_rejects_insufficient_stock(pool: PgPool) {
    // Arrange — item with 3 units, request 10
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");
    let item_id = create_item(&schema, &ctx, "Floss", 3, 1).await;

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "lines": [
                { "fromItemId": item_id, "toBranchId": SEED_BRANCH_ID, "quantity": 10 }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchTransferStock($input: BatchTransferStockInput!) {
            batchTransferStock(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
    assert!(resp.errors[0].message.contains("available"));
}

#[sqlx::test]
async fn test_batch_transfer_rejects_empty_lines(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": { "lines": [] }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation BatchTransferStock($input: BatchTransferStockInput!) {
            batchTransferStock(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}
