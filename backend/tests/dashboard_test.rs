#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized,
    seed_user, seed_patient, seed_treatment, SEED_BRANCH_ID,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── dashboardStats tests ──────────────────────────────────────────────────────

#[sqlx::test]
async fn test_dashboard_stats_empty_database(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query {
            dashboardStats {
                todayTotal todayConfirmed todayPending todayCompleted upcoming7Days
                totalPatients newPatientsMonth
                monthBilledCents monthCollectedCents monthOutstandingCents pendingInvoices
                lowStockCount
            }
        }"#,
    ).await;

    // Assert — all zeros
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let stats = &data["dashboardStats"];
    assert_eq!(stats["todayTotal"], 0);
    assert_eq!(stats["monthBilledCents"], 0);
    assert_eq!(stats["pendingInvoices"], 0);
}

#[sqlx::test]
async fn test_dashboard_stats_counts_today_appointments(pool: PgPool) {
    // Arrange — 2 today (1 pending, 1 confirmed), 1 tomorrow
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let today = chrono::Local::now().date_naive();
    let tomorrow = today + chrono::Duration::days(1);
    let branch_id = Uuid::parse_str(SEED_BRANCH_ID).unwrap();

    sqlx::query!(
        "INSERT INTO appointments (id, branch_id, patient_id, date, start_time, status)
         VALUES ($1, $2, $3, $4, '10:00', 'pending')",
        Uuid::new_v4(), branch_id, patient_id, today,
    ).execute(&pool).await.unwrap();

    sqlx::query!(
        "INSERT INTO appointments (id, branch_id, patient_id, date, start_time, status)
         VALUES ($1, $2, $3, $4, '14:00', 'confirmed')",
        Uuid::new_v4(), branch_id, patient_id, today,
    ).execute(&pool).await.unwrap();

    sqlx::query!(
        "INSERT INTO appointments (id, branch_id, patient_id, date, start_time, status)
         VALUES ($1, $2, $3, $4, '09:00', 'pending')",
        Uuid::new_v4(), branch_id, patient_id, tomorrow,
    ).execute(&pool).await.unwrap();

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { dashboardStats { todayTotal todayConfirmed todayPending upcoming7Days } }"#,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let stats = &data["dashboardStats"];
    assert_eq!(stats["todayTotal"], 2);
    assert_eq!(stats["todayPending"], 1);
    assert_eq!(stats["todayConfirmed"], 1);
    assert_eq!(stats["upcoming7Days"], 1);

    // Assert — DB: verify seeded row count matches (MI-3)
    let db_today: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM appointments WHERE date = $1", today,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_today, 2, "DB should have 2 appointments for today");
}

#[sqlx::test]
async fn test_dashboard_stats_counts_patients(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    seed_patient(&pool).await;
    seed_patient(&pool).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query { dashboardStats { totalPatients newPatientsMonth } }"#,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["dashboardStats"]["totalPatients"], 2);
    assert_eq!(data["dashboardStats"]["newPatientsMonth"], 2);

    // Assert — DB: verify patient count matches (MI-3)
    let db_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patients WHERE status = 'active'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_count, 2);
}

#[sqlx::test]
async fn test_dashboard_stats_billing_current_month(pool: PgPool) {
    // Arrange — ₱200 invoice, ₱80 paid
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [{ "treatmentId": treatment_id.to_string(), "quantity": 2, "unitPriceCents": 10000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
            createInvoice(input: $input) { id }
        }"#,
        vars,
    ).await;
    let inv_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    let vars = Variables::from_json(json!({
        "input": { "invoiceId": inv_id, "amountCents": 8000, "paymentMethod": "cash" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status }
        }"#,
        vars,
    ).await;

    // Act
    let resp = execute(
        &schema, &ctx,
        r#"query {
            dashboardStats { monthBilledCents monthCollectedCents monthOutstandingCents pendingInvoices }
        }"#,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let stats = &data["dashboardStats"];
    assert_eq!(stats["monthBilledCents"], 20000);
    assert_eq!(stats["monthCollectedCents"], 8000);
    assert_eq!(stats["monthOutstandingCents"], 12000);
    assert_eq!(stats["pendingInvoices"], 1);

    // Assert — DB: verify invoice and payment exist (MI-3)
    let db_invoice_total: i64 = sqlx::query_scalar!(
        "SELECT total_cents FROM invoices WHERE id = $1",
        Uuid::parse_str(&inv_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_invoice_total, 20000);

    let db_paid: i64 = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT FROM invoice_payments WHERE invoice_id = $1",
        Uuid::parse_str(&inv_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_paid, 8000);
}

#[sqlx::test]
async fn test_dashboard_stats_low_stock_count(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    sqlx::query!(
        "INSERT INTO inventory_items (id, name, category, stock_quantity, min_stock_quantity)
         VALUES ($1, 'Test Gloves', 'PPE', 2, 10)",
        Uuid::new_v4(),
    ).execute(&pool).await.unwrap();

    // Act
    let resp = execute(&schema, &ctx, r#"query { dashboardStats { lowStockCount } }"#).await;

    // Assert
    assert!(resp.errors.is_empty());
    assert!(resp.data.into_json().unwrap()["dashboardStats"]["lowStockCount"].as_i64().unwrap() >= 1);

    // Assert — DB: verify the low stock item exists (MI-3)
    let db_low: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM inventory_items WHERE stock_quantity <= min_stock_quantity AND min_stock_quantity > 0"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(db_low >= 1);
}

#[sqlx::test]
async fn test_dashboard_stats_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { dashboardStats { todayTotal } }"#).await;
    assert_unauthorized(&resp);
}

// ── revenueTrend tests ────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_revenue_trend_returns_current_month(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [{ "treatmentId": treatment_id.to_string(), "quantity": 1, "unitPriceCents": 10000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
            createInvoice(input: $input) { id }
        }"#,
        vars,
    ).await;
    let inv_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    let vars = Variables::from_json(json!({
        "input": { "invoiceId": inv_id, "amountCents": 10000, "paymentMethod": "gcash" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status }
        }"#,
        vars,
    ).await;

    // Act
    let vars = Variables::from_json(json!({ "months": 1 }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query RevenueTrend($months: Int) {
            revenueTrend(months: $months) { month billedCents collectedCents }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty());
    let points = resp.data.into_json().unwrap()["revenueTrend"].as_array().unwrap().clone();
    assert!(!points.is_empty());
    let current = &points[points.len() - 1];
    assert_eq!(current["billedCents"], 10000);
    assert_eq!(current["collectedCents"], 10000);
}

#[sqlx::test]
async fn test_revenue_trend_empty_returns_no_points(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "months": 3 }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query RevenueTrend($months: Int) { revenueTrend(months: $months) { month } }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    assert_eq!(resp.data.into_json().unwrap()["revenueTrend"].as_array().unwrap().len(), 0);
}

#[sqlx::test]
async fn test_revenue_trend_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { revenueTrend { month } }"#).await;
    assert_unauthorized(&resp);
}
