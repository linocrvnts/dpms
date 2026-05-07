#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute_with_vars, assert_unauthorized,
    seed_user_named, seed_patient, seed_treatment,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Seed attendance using runtime query (custom enum requires text cast).
async fn seed_attendance(pool: &PgPool, user_id: Uuid, day: u32, status: &str, created_by: Uuid) {
    sqlx::query(
        "INSERT INTO attendance_logs (id, user_id, date, status, created_by)
         VALUES ($1, $2, $3, $4::attendance_status, $5)")
        .bind(Uuid::new_v4()).bind(user_id)
        .bind(chrono::NaiveDate::from_ymd_opt(2025, 1, day).unwrap())
        .bind(status).bind(created_by)
        .execute(pool).await.unwrap();
}

// ── payrollSummary tests ──────────────────────────────────────────────────────

#[sqlx::test]
async fn test_payroll_summary_computes_base_salary(pool: PgPool) {
    // Arrange — dentist with ₱500/day, 3 present + 1 half-day + 1 absent
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    sqlx::query!(
        "INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from) VALUES ($1, $2, 50000, '2025-01-01')",
        Uuid::new_v4(), dentist_id,
    ).execute(&pool).await.unwrap();

    for (day, status) in [(1, "present"), (2, "present"), (3, "present"), (4, "half_day"), (5, "absent")] {
        seed_attendance(&pool, dentist_id, day, status, admin_id).await;
    }

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                totalBaseSalaryCents totalPayrollCents
                entries { staffName daysWorked daysAbsent payableDays dailyRateCents baseSalaryCents totalPayCents }
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entries = data["payrollSummary"]["entries"].as_array().unwrap();
    let doc = entries.iter().find(|e| e["staffName"] == "Doc Smith").unwrap();

    assert_eq!(doc["daysWorked"], 3.5);     // 3 present + 0.5 half_day
    assert_eq!(doc["payableDays"], 3.5);    // same as daysWorked
    assert_eq!(doc["daysAbsent"], 1);
    assert_eq!(doc["dailyRateCents"], 50000);
    assert_eq!(doc["baseSalaryCents"], 175000); // 3.5 × 50000
    assert_eq!(doc["totalPayCents"], 175000);

    // Assert — DB: verify attendance rows persisted
    let att_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attendance_logs WHERE user_id = $1", dentist_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(att_count, 5);
}

#[sqlx::test]
async fn test_payroll_summary_includes_paid_leave_in_payable_days(pool: PgPool) {
    // Arrange — 2 present + 1 paid_leave + 1 unpaid_leave at ₱400/day
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let staff_id = seed_user_named(&pool, "Ana", "Cruz", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    sqlx::query!(
        "INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from) VALUES ($1, $2, 40000, '2025-01-01')",
        Uuid::new_v4(), staff_id,
    ).execute(&pool).await.unwrap();

    for (day, status) in [(1, "present"), (2, "present"), (3, "paid_leave"), (4, "unpaid_leave")] {
        seed_attendance(&pool, staff_id, day, status, admin_id).await;
    }

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                entries { staffName daysWorked daysPaidLeave daysUnpaidLeave payableDays baseSalaryCents }
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entries = data["payrollSummary"]["entries"].as_array().unwrap();
    let ana = entries.iter().find(|e| e["staffName"] == "Ana Cruz").unwrap();

    assert_eq!(ana["daysWorked"], 3.0);       // 2 present + 1 paid_leave
    assert_eq!(ana["payableDays"], 3.0);      // same as daysWorked
    assert_eq!(ana["daysPaidLeave"], 1);
    assert_eq!(ana["daysUnpaidLeave"], 1);
    assert_eq!(ana["baseSalaryCents"], 120000); // 3.0 × 40000

    // Assert — DB: rate persisted correctly
    let rate: i64 = sqlx::query_scalar!(
        "SELECT daily_rate_cents FROM staff_daily_rates WHERE user_id = $1", staff_id
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(rate, 40000);
}

#[sqlx::test]
async fn test_payroll_summary_half_day_contributes_half_to_payable_days(pool: PgPool) {
    // Arrange — 1 present + 2 half_day + 1 absent at ₱600/day
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let staff_id = seed_user_named(&pool, "Ben", "Reyes", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    sqlx::query!(
        "INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from) VALUES ($1, $2, 60000, '2025-01-01')",
        Uuid::new_v4(), staff_id,
    ).execute(&pool).await.unwrap();

    for (day, status) in [(1, "present"), (2, "half_day"), (3, "half_day"), (4, "absent")] {
        seed_attendance(&pool, staff_id, day, status, admin_id).await;
    }

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                entries { staffName daysWorked payableDays daysAbsent baseSalaryCents }
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entries = data["payrollSummary"]["entries"].as_array().unwrap();
    let ben = entries.iter().find(|e| e["staffName"] == "Ben Reyes").unwrap();

    assert_eq!(ben["payableDays"], 2.0);      // 1 present + 2 × 0.5 half_day
    assert_eq!(ben["daysWorked"], 2.0);
    assert_eq!(ben["daysAbsent"], 1);
    assert_eq!(ben["baseSalaryCents"], 120000); // 2.0 × 60000
}

#[sqlx::test]
async fn test_payroll_summary_unpaid_leave_contributes_zero(pool: PgPool) {
    // Arrange — 1 present + 2 unpaid_leave at ₱500/day
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let staff_id = seed_user_named(&pool, "Cara", "Lim", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    sqlx::query!(
        "INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from) VALUES ($1, $2, 50000, '2025-01-01')",
        Uuid::new_v4(), staff_id,
    ).execute(&pool).await.unwrap();

    for (day, status) in [(1, "present"), (2, "unpaid_leave"), (3, "unpaid_leave")] {
        seed_attendance(&pool, staff_id, day, status, admin_id).await;
    }

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                entries { staffName payableDays daysUnpaidLeave baseSalaryCents }
            }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entries = data["payrollSummary"]["entries"].as_array().unwrap();
    let cara = entries.iter().find(|e| e["staffName"] == "Cara Lim").unwrap();

    assert_eq!(cara["payableDays"], 1.0);       // only 1 present
    assert_eq!(cara["daysUnpaidLeave"], 2);
    assert_eq!(cara["baseSalaryCents"], 50000);  // 1.0 × 50000
}

#[sqlx::test]
async fn test_payroll_summary_base_salary_uses_payable_days(pool: PgPool) {
    // Arrange — mixed attendance: 2 present + 1 half_day + 1 paid_leave + 1 absent at ₱1000/day
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let staff_id = seed_user_named(&pool, "Dan", "Tan", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    sqlx::query!(
        "INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from) VALUES ($1, $2, 100000, '2025-01-01')",
        Uuid::new_v4(), staff_id,
    ).execute(&pool).await.unwrap();

    for (day, status) in [(1, "present"), (2, "present"), (3, "half_day"), (4, "paid_leave"), (5, "absent")] {
        seed_attendance(&pool, staff_id, day, status, admin_id).await;
    }

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                entries { staffName payableDays baseSalaryCents totalPayCents }
            }
        }"#,
        vars,
    ).await;

    // Assert — payable_days = 2 + 0.5 + 1 = 3.5, base = 3.5 × 100000 = 350000
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entries = data["payrollSummary"]["entries"].as_array().unwrap();
    let dan = entries.iter().find(|e| e["staffName"] == "Dan Tan").unwrap();

    assert_eq!(dan["payableDays"], 3.5);
    assert_eq!(dan["baseSalaryCents"], 350000);
    assert_eq!(dan["totalPayCents"], 350000);
}

#[sqlx::test]
async fn test_payroll_summary_requires_admin(pool: PgPool) {
    let staff_id = seed_user_named(&pool, "Staff", "User", "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff User", "staff");

    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) { totalPayrollCents }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_payroll_summary_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) { totalPayrollCents }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── dailySummaries tests ──────────────────────────────────────────────────────

#[sqlx::test]
async fn test_daily_summaries_breaks_down_by_payment_method(pool: PgPool) {
    // Arrange — 2 invoices paid with different methods + 1 expense, same day
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let create_q = r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
        createInvoice(input: $input) { id }
    }"#;
    let line_vars = json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [{ "treatmentId": treatment_id.to_string(), "quantity": 1, "unitPriceCents": 10000 }]
        }
    });

    let resp = execute_with_vars(&schema, &ctx, create_q, Variables::from_json(line_vars.clone())).await;
    let inv1_id = resp.data.into_json().unwrap()["createInvoice"]["id"].as_str().unwrap().to_string();
    let resp = execute_with_vars(&schema, &ctx, create_q, Variables::from_json(line_vars)).await;
    let inv2_id = resp.data.into_json().unwrap()["createInvoice"]["id"].as_str().unwrap().to_string();

    let pay_q = r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
        addInvoicePayment(input: $input) { status }
    }"#;

    // Pay inv1 with cash, inv2 with gcash — both on Jan 10
    execute_with_vars(&schema, &ctx, pay_q, Variables::from_json(json!({
        "input": { "invoiceId": inv1_id, "amountCents": 10000, "paymentMethod": "cash", "paymentDate": "2025-01-10" }
    }))).await;
    execute_with_vars(&schema, &ctx, pay_q, Variables::from_json(json!({
        "input": { "invoiceId": inv2_id, "amountCents": 10000, "paymentMethod": "gcash", "paymentDate": "2025-01-10" }
    }))).await;

    // Record a ₱30 food expense on Jan 10
    execute_with_vars(&schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) { recordCashOut(input: $input) { id } }"#,
        Variables::from_json(json!({ "input": { "category": "FOOD", "amountCents": 3000, "date": "2025-01-10" } })),
    ).await;

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-10", "dateTo": "2025-01-10" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) {
                date totalCollectedCents cashCollectedCents gcashCollectedCents
                totalExpensesCents totalInternalTransfersCents netCashCents
            }
        }"#,
        vars,
    ).await;

    // Assert — response breakdown
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let day = &data["dailySummaries"].as_array().unwrap()[0];
    assert_eq!(day["totalCollectedCents"], 20000);
    assert_eq!(day["cashCollectedCents"], 10000);
    assert_eq!(day["gcashCollectedCents"], 10000);
    assert_eq!(day["totalExpensesCents"], 3000);
    assert_eq!(day["totalInternalTransfersCents"], 0);
    assert_eq!(day["netCashCents"], 7000); // 10000 auto cash_in - 3000 food

    // Assert — DB: verify cash_register_entries created by the cross-domain side effect
    let cash_in_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM cash_register_entries WHERE entry_type = 'cash_in' AND date = '2025-01-10'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(cash_in_count, 1, "Cash payment should auto-create a cash_in entry");
}

#[sqlx::test]
async fn test_daily_summaries_excludes_petty_cash_from_expenses(pool: PgPool) {
    // Arrange — food expense + petty cash draw + petty cash replenishment on same day
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Record a ₱50 food expense
    execute_with_vars(&schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) { recordCashOut(input: $input) { id } }"#,
        Variables::from_json(json!({ "input": { "category": "FOOD", "amountCents": 5000, "date": "2025-01-15" } })),
    ).await;

    // Record a ₱200 petty cash draw
    execute_with_vars(&schema, &ctx,
        r#"mutation RecordCashOut($input: RecordCashOutInput!) { recordCashOut(input: $input) { id } }"#,
        Variables::from_json(json!({ "input": { "category": "PETTY_CASH_DRAW", "amountCents": 20000, "date": "2025-01-15" } })),
    ).await;

    // Act
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-15", "dateTo": "2025-01-15" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) {
                date totalExpensesCents totalInternalTransfersCents netCashCents
            }
        }"#,
        vars,
    ).await;

    // Assert — petty cash draw excluded from expenses, shown as internal transfer
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let day = &data["dailySummaries"].as_array().unwrap()[0];
    assert_eq!(day["totalExpensesCents"], 5000, "Only food expense should count");
    assert_eq!(day["totalInternalTransfersCents"], 20000, "Petty cash draw is internal transfer");
    // net_cash = 0 cash_in - (5000 food + 20000 petty_cash_draw) = -25000
    assert_eq!(day["netCashCents"], -25000, "Net cash includes all movements");
}

#[sqlx::test]
async fn test_daily_summaries_returns_row_per_day(pool: PgPool) {
    // Arrange
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — 3-day range with no data
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-03" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) { date totalCollectedCents totalExpensesCents totalInternalTransfersCents }
        }"#,
        vars,
    ).await;

    // Assert — one row per day, all zeros
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let days = data["dailySummaries"].as_array().unwrap();
    assert_eq!(days.len(), 3);
    assert_eq!(days[0]["date"], "2025-01-01");
    assert_eq!(days[2]["date"], "2025-01-03");
    assert_eq!(days[0]["totalCollectedCents"], 0);
    assert_eq!(days[0]["totalInternalTransfersCents"], 0);
}

#[sqlx::test]
async fn test_daily_summaries_groups_by_business_date(pool: PgPool) {
    // Arrange — payment on Jan 10 (business date), verify it appears on Jan 10 row
    let admin_id = seed_user_named(&pool, "Admin", "User", "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Filling", 15000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let create_q = r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
        createInvoice(input: $input) { id }
    }"#;
    let resp = execute_with_vars(&schema, &ctx, create_q, Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [{ "treatmentId": treatment_id.to_string(), "quantity": 1, "unitPriceCents": 15000 }]
        }
    }))).await;
    let inv_id = resp.data.into_json().unwrap()["createInvoice"]["id"].as_str().unwrap().to_string();

    // Pay on Jan 10 (business date)
    execute_with_vars(&schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) { addInvoicePayment(input: $input) { status } }"#,
        Variables::from_json(json!({
            "input": { "invoiceId": inv_id, "amountCents": 15000, "paymentMethod": "cash", "paymentDate": "2025-01-10" }
        })),
    ).await;

    // Act — query Jan 10 only
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-10", "dateTo": "2025-01-10" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) { date totalCollectedCents cashCollectedCents }
        }"#,
        vars,
    ).await;

    // Assert — payment appears on the business date
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let day = &data["dailySummaries"].as_array().unwrap()[0];
    assert_eq!(day["date"], "2025-01-10");
    assert_eq!(day["totalCollectedCents"], 15000);
    assert_eq!(day["cashCollectedCents"], 15000);

    // Act — query Jan 9 (day before) should show nothing
    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-09", "dateTo": "2025-01-09" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) { date totalCollectedCents }
        }"#,
        vars,
    ).await;

    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let day = &data["dailySummaries"].as_array().unwrap()[0];
    assert_eq!(day["totalCollectedCents"], 0, "No payment on Jan 9");
}

#[sqlx::test]
async fn test_daily_summaries_requires_admin(pool: PgPool) {
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Doc Smith", "dentist");

    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-31" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) { date }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_daily_summaries_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({ "dateFrom": "2025-01-01", "dateTo": "2025-01-31" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query DailySummaries($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            dailySummaries(dateFrom: $dateFrom, dateTo: $dateTo) { date }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}
