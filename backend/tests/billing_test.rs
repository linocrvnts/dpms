#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute_with_vars, assert_audit_logged, assert_unauthorized,
    seed_user, seed_patient, seed_treatment,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── createInvoice tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_create_invoice_computes_totals_server_side(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    // Act — 2 lines with discount + tax
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [
                { "treatmentId": treatment_id.to_string(), "quantity": 2, "unitPriceCents": 12000 },
                { "treatmentId": treatment_id.to_string(), "quantity": 1, "unitPriceCents": 5000 }
            ],
            "discountCents": 1000,
            "taxCents": 500
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
            createInvoice(input: $input) {
                subtotalCents discountCents taxCents totalCents status
            }
        }"#,
        vars,
    ).await;

    // Assert — subtotal = (2×12000)+(1×5000) = 29000, total = 29000-1000+500 = 28500
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let inv = &data["createInvoice"];
    assert_eq!(inv["subtotalCents"], 29000);
    assert_eq!(inv["discountCents"], 1000);
    assert_eq!(inv["taxCents"], 500);
    assert_eq!(inv["totalCents"], 28500);
    assert_eq!(inv["status"], "PENDING");

    // Assert — audit logged
    assert_audit_logged(&pool, "invoice", "created").await;
}

#[sqlx::test]
async fn test_create_invoice_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": Uuid::new_v4().to_string(),
            "lines": [{ "treatmentId": Uuid::new_v4().to_string(), "quantity": 1, "unitPriceCents": 1000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
            createInvoice(input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

// ── addInvoicePayment tests ───────────────────────────────────────────────────

#[sqlx::test]
async fn test_partial_payment_updates_balance(pool: PgPool) {
    // Arrange — ₱120 invoice
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [{ "treatmentId": treatment_id.to_string(), "quantity": 1, "unitPriceCents": 12000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
            createInvoice(input: $input) { id }
        }"#,
        vars,
    ).await;
    let invoice_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    // Act — pay ₱50 (partial)
    let vars = Variables::from_json(json!({
        "input": {
            "invoiceId": invoice_id,
            "amountCents": 5000,
            "paymentMethod": "cash",
            "paymentDate": "2025-01-15"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) {
                status paidCents balanceCents
                payments { amountCents paymentMethod }
            }
        }"#,
        vars,
    ).await;

    // Assert — still pending, balance = 7000
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let inv = &data["addInvoicePayment"];
    assert_eq!(inv["status"], "PENDING");
    assert_eq!(inv["paidCents"], 5000);
    assert_eq!(inv["balanceCents"], 7000);
    assert_eq!(inv["payments"].as_array().unwrap().len(), 1);

    // Assert — DB: payment persisted
    let db_paid: i64 = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT FROM invoice_payments WHERE invoice_id = $1",
        Uuid::parse_str(&invoice_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_paid, 5000);
}

#[sqlx::test]
async fn test_full_payment_auto_marks_paid(pool: PgPool) {
    // Arrange — ₱100 invoice
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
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
    let invoice_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    // Act — pay full amount
    let vars = Variables::from_json(json!({
        "input": { "invoiceId": invoice_id, "amountCents": 10000, "paymentMethod": "gcash" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status paidCents balanceCents }
        }"#,
        vars,
    ).await;

    // Assert — auto-marked as paid, balance = 0
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["addInvoicePayment"]["status"], "PAID");
    assert_eq!(data["addInvoicePayment"]["balanceCents"], 0);

    // Assert — DB: status and paid_at set
    let db_status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM invoices WHERE id = $1"#,
        Uuid::parse_str(&invoice_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db_status, "paid");

    let db_paid_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar!(
        "SELECT paid_at FROM invoices WHERE id = $1",
        Uuid::parse_str(&invoice_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(db_paid_at.is_some(), "paid_at should be set when fully paid");
}

#[sqlx::test]
async fn test_overpayment_still_marks_paid(pool: PgPool) {
    // Arrange — ₱100 invoice, pay ₱150 (overpayment edge case)
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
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
    let invoice_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    // Act — overpay by ₱50
    let vars = Variables::from_json(json!({
        "input": { "invoiceId": invoice_id, "amountCents": 15000, "paymentMethod": "cash" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status paidCents balanceCents }
        }"#,
        vars,
    ).await;

    // Assert — still marked paid (total_paid >= total_cents), negative balance
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["addInvoicePayment"]["status"], "PAID");
    assert_eq!(data["addInvoicePayment"]["paidCents"], 15000);
    assert_eq!(data["addInvoicePayment"]["balanceCents"], -5000);
}

#[sqlx::test]
async fn test_cash_payment_creates_cash_register_entry(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 8000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "lines": [{ "treatmentId": treatment_id.to_string(), "quantity": 1, "unitPriceCents": 8000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CreateInvoice($input: CreateInvoiceInput!) {
            createInvoice(input: $input) { id }
        }"#,
        vars,
    ).await;
    let invoice_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    // Act — pay with cash
    let vars = Variables::from_json(json!({
        "input": {
            "invoiceId": invoice_id,
            "amountCents": 8000,
            "paymentMethod": "cash",
            "paymentDate": "2025-02-10"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Assert — cross-domain: cash_register_entries has a cash_in row
    let entry = sqlx::query!(
        r#"SELECT entry_type::text AS "entry_type!", category::text AS "category!",
                  amount_cents
           FROM cash_register_entries
           WHERE date = '2025-02-10' AND entry_type = 'cash_in'"#
    )
    .fetch_optional(&pool)
    .await
    .unwrap();

    assert!(entry.is_some(), "Cash register entry should exist for cash payment");
    let entry = entry.unwrap();
    assert_eq!(entry.entry_type, "cash_in");
    assert_eq!(entry.category, "patient_payment");
    assert_eq!(entry.amount_cents, 8000);
}

#[sqlx::test]
async fn test_non_cash_payment_does_not_create_cash_register_entry(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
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
    let invoice_id = resp.data.into_json().unwrap()["createInvoice"]["id"]
        .as_str().unwrap().to_string();

    // Act — pay with GCash (not cash)
    let vars = Variables::from_json(json!({
        "input": {
            "invoiceId": invoice_id,
            "amountCents": 10000,
            "paymentMethod": "gcash",
            "paymentDate": "2025-03-01"
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty());

    // Assert — NO cash_register_entries row for GCash payment
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM cash_register_entries WHERE date = '2025-03-01'"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 0, "GCash payment should NOT create a cash register entry");
}

// ── cancelInvoice tests ───────────────────────────────────────────────────────

#[sqlx::test]
async fn test_cancel_invoice_requires_admin(pool: PgPool) {
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(staff_id, "Staff", "staff");

    let vars = Variables::from_json(json!({ "id": Uuid::new_v4().to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CancelInvoice($id: UUID!) { cancelInvoice(id: $id) }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_cancel_invoice_unlinks_treatment_records(pool: PgPool) {
    // Arrange — generate invoice from a treatment record
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let rec_id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO treatment_records (id, patient_id, date) VALUES ($1, $2, '2025-01-10')",
        rec_id, patient_id,
    ).execute(&pool).await.unwrap();
    sqlx::query!(
        "INSERT INTO treatment_record_lines (id, record_id, treatment_id, procedure_name, amount_charged_cents, sort_order)
         VALUES ($1, $2, $3, 'Cleaning', 10000, 0)",
        Uuid::new_v4(), rec_id, treatment_id,
    ).execute(&pool).await.unwrap();

    let vars = Variables::from_json(json!({ "recordIds": [rec_id.to_string()] }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id }
        }"#,
        vars,
    ).await;
    let invoice_id = resp.data.into_json().unwrap()["generateInvoiceFromRecords"]["id"]
        .as_str().unwrap().to_string();

    // Act — cancel
    let vars = Variables::from_json(json!({ "id": invoice_id }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation CancelInvoice($id: UUID!) { cancelInvoice(id: $id) }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);

    // Assert — DB: invoice cancelled
    let status: String = sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM invoices WHERE id = $1"#,
        Uuid::parse_str(&invoice_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(status, "cancelled");

    // Assert — DB: treatment record unlinked
    let linked: Option<Uuid> = sqlx::query_scalar!(
        "SELECT invoice_id FROM treatment_records WHERE id = $1", rec_id,
    ).fetch_one(&pool).await.unwrap();
    assert!(linked.is_none(), "Treatment record should be unlinked after cancel");

    // Assert — audit logged
    assert_audit_logged(&pool, "invoice", "deleted").await;
}

// ── generateInvoiceFromRecords tests ──────────────────────────────────────────

#[sqlx::test]
async fn test_generate_invoice_from_records_success(pool: PgPool) {
    // Arrange — 2 treatment records with procedure lines
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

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

    // Act
    let vars = Variables::from_json(json!({
        "recordIds": [rec1.to_string(), rec2.to_string()]
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) {
                id totalCents status lines { lineTotalCents }
            }
        }"#,
        vars,
    ).await;

    // Assert — total = 12000 + 8000 = 20000
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let inv = &data["generateInvoiceFromRecords"];
    assert_eq!(inv["totalCents"], 20000);
    assert_eq!(inv["status"], "PENDING");
    assert_eq!(inv["lines"].as_array().unwrap().len(), 2);

    // Assert — DB: records linked
    let linked: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM treatment_records WHERE invoice_id IS NOT NULL AND patient_id = $1",
        patient_id,
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(linked, 2);
}

#[sqlx::test]
async fn test_generate_invoice_rejects_already_invoiced_record(pool: PgPool) {
    // Arrange — record already linked to an invoice
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let treatment_id = seed_treatment(&pool, "Cleaning", 10000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    let existing_invoice_id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO invoices (id, invoice_number, patient_id, subtotal_cents, total_cents) VALUES ($1, 'INV-TEST-0001', $2, 10000, 10000)",
        existing_invoice_id, patient_id,
    ).execute(&pool).await.unwrap();

    let rec_id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO treatment_records (id, patient_id, invoice_id, date) VALUES ($1, $2, $3, '2025-01-10')",
        rec_id, patient_id, existing_invoice_id,
    ).execute(&pool).await.unwrap();
    sqlx::query!(
        "INSERT INTO treatment_record_lines (id, record_id, treatment_id, procedure_name, amount_charged_cents, sort_order)
         VALUES ($1, $2, $3, 'Cleaning', 10000, 0)",
        Uuid::new_v4(), rec_id, treatment_id,
    ).execute(&pool).await.unwrap();

    // Act
    let vars = Variables::from_json(json!({ "recordIds": [rec_id.to_string()] }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}

#[sqlx::test]
async fn test_generate_invoice_rejects_empty_record_ids(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin", "admin");

    let vars = Variables::from_json(json!({ "recordIds": [] }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id }
        }"#,
        vars,
    ).await;

    assert_eq!(error_code(&resp).as_deref(), Some("BAD_REQUEST"));
}
