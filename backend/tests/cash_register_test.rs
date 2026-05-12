#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;

// ── recordCashOut tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_record_cash_out_success(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": {
            "category": "EMERGENCY_PURCHASE",
            "amountCents": 15000,
            "description": "Bought extra gloves",
            "date": "2025-01-15"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { entryType category amountCents description }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entry = &data["recordCashOut"];
    assert_eq!(entry["entryType"], "CASH_OUT");
    assert_eq!(entry["category"], "EMERGENCY_PURCHASE");
    assert_eq!(entry["amountCents"], 15000);

    // Assert — DB
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM cash_register_entries WHERE entry_type = 'cash_out' AND date = '2025-01-15'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);

    // Assert — audit
    assert_audit_logged(&pool, "cash_register_entry", "created").await;
}

#[sqlx::test]
async fn test_cash_out_rejects_zero_amount(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act
    let vars = Variables::from_json(json!({
        "input": { "category": "FOOD", "amountCents": 0, "description": "Should fail", "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_cash_out_rejects_patient_payment_category(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — patient_payment must go through billing flow
    let vars = Variables::from_json(json!({
        "input": { "category": "PATIENT_PAYMENT", "amountCents": 10000, "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_cash_out_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": { "category": "FOOD", "amountCents": 5000, "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── cashRegisterSummary tests ─────────────────────────────────────────────────

#[sqlx::test]
async fn test_cash_register_summary_computes_net(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Seed: cash out ₱50
    let vars = Variables::from_json(json!({
        "input": { "category": "FOOD", "amountCents": 5000, "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Seed: manual cash in ₱200
    let vars = Variables::from_json(json!({
        "input": { "amountCents": 20000, "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashIn($input: RecordCashInInput!) {
            recordCashIn(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-31" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query CashRegisterSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            cashRegisterSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                totalCashInCents totalCashOutCents netCashCents
            }
        }"#,
        vars,
    ).await;

    // Assert — net = 20000 - 5000 = 15000
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let summary = &data["cashRegisterSummary"];
    assert_eq!(summary["totalCashInCents"], 20000);
    assert_eq!(summary["totalCashOutCents"], 5000);
    assert_eq!(summary["netCashCents"], 15000);
}

// ── recordCashIn tests ────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_record_cash_in_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "input": { "amountCents": 10000, "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashIn($input: RecordCashInInput!) {
            recordCashIn(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── reconcilePettyCash tests ──────────────────────────────────────────────────

#[sqlx::test]
async fn test_reconcile_petty_cash_resets_balance(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — reconcile with ₱1000
    let vars = Variables::from_json(json!({
        "input": { "replenishmentAmountCents": 100000 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation ReconcilePettyCash($input: ReconcilePettyCashInput!) {
            reconcilePettyCash(input: $input) {
                balanceCents replenishmentAmountCents lastReconciledAt
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let fund = &data["reconcilePettyCash"];
    assert_eq!(fund["balanceCents"], 100000);
    assert_eq!(fund["replenishmentAmountCents"], 100000);
    assert!(!fund["lastReconciledAt"].is_null());

    // Assert — DB: cash_out entry created for replenishment
    let entry_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM cash_register_entries WHERE category = 'petty_cash_replenishment'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(entry_count, 1);

    // Assert — audit
    assert_audit_logged(&pool, "petty_cash_fund", "updated").await;
}

#[sqlx::test]
async fn test_reconcile_petty_cash_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({
        "input": { "replenishmentAmountCents": 50000 }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation ReconcilePettyCash($input: ReconcilePettyCashInput!) {
            reconcilePettyCash(input: $input) { balanceCents }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

// ── Petty cash draw tests ─────────────────────────────────────────────────────

#[sqlx::test]
async fn test_petty_cash_draw_deducts_from_fund(pool: PgPool) {
    // Arrange — reconcile to ₱500
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let vars = Variables::from_json(json!({
        "input": { "replenishmentAmountCents": 50000 }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation ReconcilePettyCash($input: ReconcilePettyCashInput!) {
            reconcilePettyCash(input: $input) { balanceCents }
        }"#,
        vars,
    ).await;

    // Act — draw ₱150
    let vars = Variables::from_json(json!({
        "input": { "category": "PETTY_CASH_DRAW", "amountCents": 15000, "description": "Office supplies", "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { category amountCents }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);

    // Assert — DB: fund balance = 50000 - 15000 = 35000
    let balance: i64 = sqlx::query_scalar!(
        "SELECT balance_cents FROM petty_cash_fund WHERE branch_id IS NULL"
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(balance, 35000);
}

#[sqlx::test]
async fn test_petty_cash_draw_exceeding_balance_goes_negative(pool: PgPool) {
    // Arrange — reconcile to ₱200, then draw ₱500
    // Documents current behavior: balance goes negative (no floor enforcement)
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let vars = Variables::from_json(json!({
        "input": { "replenishmentAmountCents": 20000 }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation ReconcilePettyCash($input: ReconcilePettyCashInput!) {
            reconcilePettyCash(input: $input) { balanceCents }
        }"#,
        vars,
    ).await;

    // Act — draw ₱500 (more than the ₱200 balance)
    let vars = Variables::from_json(json!({
        "input": { "category": "PETTY_CASH_DRAW", "amountCents": 50000, "date": "2025-01-15" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) {
            recordCashOut(input: $input) { amountCents }
        }"#,
        vars,
    ).await;

    // Assert — mutation succeeds (no overdraw protection currently)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);

    // Assert — DB: balance = 20000 - 50000 = -30000 (negative)
    // NOTE: This documents a gap — consider adding overdraw protection
    let balance: i64 = sqlx::query_scalar!(
        "SELECT balance_cents FROM petty_cash_fund WHERE branch_id IS NULL"
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(balance, -30000, "Balance goes negative — no overdraw protection");
}

// ── Query auth tests ──────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_cash_register_entries_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(
        &schema, &ctx,
        r#"query { cashRegisterEntries { items { id } } }"#,
    ).await;

    assert_unauthorized(&resp);
}
