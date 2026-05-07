#![recursion_limit = "512"]

//! End-to-end financial workflow tests.
//! Covers the full money chain: treatment record → invoice → payment →
//! cash register → payroll, and the cancel-regenerate lifecycle.

mod helpers;

use helpers::{
    auth_context, test_schema, execute_with_vars, assert_audit_logged,
    seed_user, seed_user_named, seed_patient, seed_treatment, SEED_BRANCH_ID,
    seed_complete_medical_history,
};
use async_graphql::Variables;
use chrono::Datelike;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── HI-3: Full financial chain ────────────────────────────────────────────────

#[sqlx::test]
async fn test_full_financial_chain(pool: PgPool) {
    // This test walks the complete money flow:
    //   1. Create treatment record with dentist + procedure lines
    //   2. Generate invoice from the record
    //   3. Record a cash payment
    //   4. Verify cash register entry auto-created
    //   5. Seed attendance + daily rate
    //   6. Query payroll — verify total_pay = base_salary

    let admin_id = seed_user(&pool, "admin").await;
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Root Canal", 85000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let today = chrono::Local::now().date_naive();
    let today_str = today.to_string();

    seed_complete_medical_history(&pool, patient_id).await;

    // ── Step 1: Create treatment record ───────────────────────────────────
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": today_str,
            "procedureNotes": "Root canal on tooth 36",
            "dentists": [
                { "userId": dentist_id.to_string(), "dentistName": "Doc Smith", "role": "primary" }
            ],
            "lines": [
                { "treatmentId": treatment_id.to_string(), "procedureName": "Root Canal", "amountChargedCents": 8500000 }
            ]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id totalChargedCents }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Step 1 failed: {:?}", resp.errors);
    let record_id = resp.data.into_json().unwrap()["createTreatmentRecord"]["id"]
        .as_str().unwrap().to_string();

    // ── Step 2: Generate invoice ──────────────────────────────────────────
    let vars = Variables::from_json(json!({ "recordIds": [record_id] }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id totalCents status }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Step 2 failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let invoice_id = data["generateInvoiceFromRecords"]["id"].as_str().unwrap().to_string();
    assert_eq!(data["generateInvoiceFromRecords"]["totalCents"], 8500000);
    assert_eq!(data["generateInvoiceFromRecords"]["status"], "PENDING");

    // Verify: treatment record linked to invoice
    let linked_invoice: Option<Uuid> = sqlx::query_scalar!(
        "SELECT invoice_id FROM treatment_records WHERE id = $1",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(linked_invoice.is_some(), "Record should be linked to invoice");

    // ── Step 3: Record cash payment (partial — ₱50,000 of ₱85,000) ───────
    let vars = Variables::from_json(json!({
        "input": {
            "invoiceId": invoice_id,
            "amountCents": 5000000,
            "paymentMethod": "cash",
            "paymentDate": today_str
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status paidCents balanceCents }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Step 3 failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["addInvoicePayment"]["paidCents"], 5000000);
    assert_eq!(data["addInvoicePayment"]["balanceCents"], 3500000);

    // ── Step 4: Verify cash register entry ────────────────────────────────
    let cash_entry = sqlx::query!(
        r#"SELECT entry_type::text AS "entry_type!", category::text AS "category!", amount_cents
           FROM cash_register_entries WHERE date = $1 AND entry_type = 'cash_in'"#,
        today,
    ).fetch_optional(&pool).await.unwrap();
    assert!(cash_entry.is_some(), "Cash register entry should exist");
    let cash_entry = cash_entry.unwrap();
    assert_eq!(cash_entry.category, "patient_payment");
    assert_eq!(cash_entry.amount_cents, 5000000);

    // ── Step 5: Seed attendance + daily rate ──────────────────────────────
    let first = today.with_day(1).unwrap();
    let last = (first + chrono::Months::new(1)) - chrono::Duration::days(1);

    // Daily rate: ₱500/day
    sqlx::query!(
        "INSERT INTO staff_daily_rates (id, user_id, daily_rate_cents, effective_from) VALUES ($1, $2, 50000, $3)",
        Uuid::new_v4(), dentist_id, first,
    ).execute(&pool).await.unwrap();

    // Attendance: present today
    sqlx::query(
        "INSERT INTO attendance_logs (id, user_id, date, status, created_by)
         VALUES ($1, $2, $3, 'present'::attendance_status, $4)")
        .bind(Uuid::new_v4()).bind(dentist_id).bind(today).bind(admin_id)
        .execute(&pool).await.unwrap();

    // ── Step 6: Payroll summary ───────────────────────────────────────────
    let vars = Variables::from_json(json!({
        "dateFrom": first.to_string(), "dateTo": last.to_string()
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query PayrollSummary($dateFrom: NaiveDate!, $dateTo: NaiveDate!) {
            payrollSummary(dateFrom: $dateFrom, dateTo: $dateTo) {
                totalPayrollCents
                entries { staffName daysWorked dailyRateCents baseSalaryCents totalPayCents }
            }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Step 6 failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let entries = data["payrollSummary"]["entries"].as_array().unwrap();
    let doc = entries.iter().find(|e| e["staffName"] == "Doc Smith").unwrap();

    assert_eq!(doc["daysWorked"], 1.0);
    assert_eq!(doc["dailyRateCents"], 50000);
    assert_eq!(doc["baseSalaryCents"], 50000);       // 1 day × ₱500
    assert_eq!(doc["totalPayCents"], 50000);         // base salary only
}

// ── HI-5: Cancel and regenerate invoice ───────────────────────────────────────

#[sqlx::test]
async fn test_cancel_then_regenerate_invoice_from_same_records(pool: PgPool) {
    // Full lifecycle: generate → cancel → re-generate from the same records.
    // Verifies treatment records are unlinked on cancel and re-linkable.

    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // ── Create 2 treatment records ────────────────────────────────────────
    let rec1 = Uuid::new_v4();
    let rec2 = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO treatment_records (id, patient_id, date) VALUES ($1, $2, '2025-01-10'), ($3, $2, '2025-01-11')",
        rec1, patient_id, rec2,
    ).execute(&pool).await.unwrap();
    sqlx::query!(
        "INSERT INTO treatment_record_lines (id, record_id, treatment_id, procedure_name, amount_charged_cents, sort_order)
         VALUES ($1, $2, $3, 'Cleaning', 12000, 0), ($4, $5, $3, 'Filling', 8000, 0)",
        Uuid::new_v4(), rec1, treatment_id, Uuid::new_v4(), rec2,
    ).execute(&pool).await.unwrap();

    // ── Generate first invoice ────────────────────────────────────────────
    let vars = Variables::from_json(json!({
        "recordIds": [rec1.to_string(), rec2.to_string()]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id totalCents }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Generate 1 failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let first_invoice_id = data["generateInvoiceFromRecords"]["id"].as_str().unwrap().to_string();
    assert_eq!(data["generateInvoiceFromRecords"]["totalCents"], 20000);

    // Verify: both records linked
    let linked: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_records WHERE invoice_id IS NOT NULL AND patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(linked, 2, "Both records should be linked after first generate");

    // ── Cancel the invoice ────────────────────────────────────────────────
    let vars = Variables::from_json(json!({ "id": first_invoice_id }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CancelInvoice($id: UUID!) { cancelInvoice(id: $id) }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Cancel failed: {:?}", resp.errors);

    // Verify: records unlinked
    let linked: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_records WHERE invoice_id IS NOT NULL AND patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(linked, 0, "Records should be unlinked after cancel");

    // Verify: first invoice is cancelled
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM invoices WHERE id = $1"#,
        Uuid::parse_str(&first_invoice_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "cancelled");

    // ── Re-generate from the same records ─────────────────────────────────
    let vars = Variables::from_json(json!({
        "recordIds": [rec1.to_string(), rec2.to_string()]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id totalCents status invoiceNumber }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Re-generate failed: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let second_invoice_id = data["generateInvoiceFromRecords"]["id"].as_str().unwrap().to_string();

    // Verify: new invoice has correct total and is a different invoice
    assert_eq!(data["generateInvoiceFromRecords"]["totalCents"], 20000);
    assert_eq!(data["generateInvoiceFromRecords"]["status"], "PENDING");
    assert_ne!(first_invoice_id, second_invoice_id, "Should be a new invoice");

    // Verify: records re-linked to the new invoice
    let linked: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_records WHERE invoice_id = $1",
        Uuid::parse_str(&second_invoice_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(linked, 2, "Both records should be re-linked to the new invoice");

    // Verify: 2 invoices total (1 cancelled + 1 pending)
    let total_invoices: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM invoices WHERE patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(total_invoices, 2);
}

#[sqlx::test]
async fn test_cannot_regenerate_from_records_still_linked_to_active_invoice(pool: PgPool) {
    // Verify that records linked to a non-cancelled invoice cannot be re-invoiced.

    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let rec_id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO treatment_records (id, patient_id, date) VALUES ($1, $2, '2025-01-10')",
        rec_id, patient_id,
    ).execute(&pool).await.unwrap();
    sqlx::query!(
        "INSERT INTO treatment_record_lines (id, record_id, treatment_id, procedure_name, amount_charged_cents, sort_order)
         VALUES ($1, $2, $3, 'Cleaning', 12000, 0)",
        Uuid::new_v4(), rec_id, treatment_id,
    ).execute(&pool).await.unwrap();

    // Generate first invoice (don't cancel it)
    let vars = Variables::from_json(json!({ "recordIds": [rec_id.to_string()] }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Act — try to generate again from the same record (still linked)
    let vars = Variables::from_json(json!({ "recordIds": [rec_id.to_string()] }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id }
        }"#,
        vars,
    ).await;

    // Assert — rejected because record already has an invoice
    assert!(!resp.errors.is_empty());
    assert_eq!(helpers::error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}
