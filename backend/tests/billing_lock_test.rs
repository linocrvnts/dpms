#![recursion_limit = "512"]

//! Tests for the progressive locking business rule:
//!   - Treatment records are editable until an invoice is generated
//!   - Once an invoice exists: procedures should be locked, notes/dentists editable
//!   - Once any payment is recorded: entire record locked for non-admin
//!
//! FINDING: The current backend does NOT enforce invoice/payment-based locking.
//! The only enforcement is `require_role("admin")` when updating lines with
//! non-zero amounts. These tests document the actual behavior and serve as
//! regression tests for when locking is implemented.

mod helpers;

use helpers::{
    auth_context, error_code, test_schema,
    execute_with_vars,
    seed_user, seed_patient, seed_treatment,
    seed_complete_medical_history,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Create a treatment record via GraphQL and return its ID.
async fn create_record(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    patient_id: Uuid,
) -> String {
    let vars = Variables::from_json(json!({
        "input": {
            "patientId": patient_id.to_string(),
            "date": "2025-01-15",
            "dentists": [{ "dentistName": "Dr. Cruz", "role": "primary" }],
            "lines": [{ "procedureName": "Cleaning", "amountChargedCents": 12000 }]
        }
    }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation CreateTreatmentRecord($input: CreateTreatmentRecordInput!) {
            createTreatmentRecord(input: $input) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "create_record: {:?}", resp.errors);
    resp.data.into_json().unwrap()["createTreatmentRecord"]["id"]
        .as_str().unwrap().to_string()
}

/// Generate an invoice from a treatment record and return the invoice ID.
async fn generate_invoice(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    record_id: &str,
) -> String {
    let vars = Variables::from_json(json!({ "recordIds": [record_id] }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation GenerateInvoice($recordIds: [UUID!]!) {
            generateInvoiceFromRecords(recordIds: $recordIds) { id }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "generate_invoice: {:?}", resp.errors);
    resp.data.into_json().unwrap()["generateInvoiceFromRecords"]["id"]
        .as_str().unwrap().to_string()
}

/// Add a payment to an invoice.
async fn add_payment(
    schema: &cervantiq_backend::schema::AppSchema,
    ctx: &cervantiq_backend::context::AppContext,
    invoice_id: &str,
    amount_cents: i64,
) {
    let vars = Variables::from_json(json!({
        "input": { "invoiceId": invoice_id, "amountCents": amount_cents, "paymentMethod": "cash" }
    }));
    let resp = execute_with_vars(
        schema, ctx,
        r#"mutation AddPayment($input: AddInvoicePaymentInput!) {
            addInvoicePayment(input: $input) { status }
        }"#,
        vars,
    ).await;
    assert!(resp.errors.is_empty(), "add_payment: {:?}", resp.errors);
}

// ── Pre-invoice: fully editable ───────────────────────────────────────────────

#[sqlx::test]
async fn test_record_editable_before_invoice(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let _treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;
    let record_id = create_record(&schema, &ctx, patient_id).await;

    // Act — update notes AND lines (both should succeed before invoice)
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": {
            "procedureNotes": "Updated notes",
            "lines": [{ "procedureName": "Filling", "amountChargedCents": 8000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) {
                procedureNotes totalChargedCents lines { procedureName }
            }
        }"#,
        vars,
    ).await;

    // Assert — both updated
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let r = &data["updateTreatmentRecord"];
    assert_eq!(r["procedureNotes"], "Updated notes");
    assert_eq!(r["totalChargedCents"], 8000);
    assert_eq!(r["lines"][0]["procedureName"], "Filling");
}

// ── Post-invoice: notes editable, lines editable (no lock enforcement yet) ────

#[sqlx::test]
async fn test_record_notes_editable_after_invoice(pool: PgPool) {
    // Arrange — create record, generate invoice
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let _treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;
    let record_id = create_record(&schema, &ctx, patient_id).await;
    let _invoice_id = generate_invoice(&schema, &ctx, &record_id).await;

    // Act — update notes (should always be allowed)
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": { "procedureNotes": "Post-invoice note update" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { procedureNotes invoiceId }
        }"#,
        vars,
    ).await;

    // Assert — notes updated, invoice still linked
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatmentRecord"]["procedureNotes"], "Post-invoice note update");
    assert!(!data["updateTreatmentRecord"]["invoiceId"].is_null(), "Invoice should still be linked");
}

#[sqlx::test]
async fn test_record_lines_editable_after_invoice_no_lock_enforced(pool: PgPool) {
    // Arrange — create record, generate invoice
    // DOCUMENTS GAP: The business rule says lines should be locked after invoice,
    // but the backend does not enforce this. This test documents the actual behavior.
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let _treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;
    let record_id = create_record(&schema, &ctx, patient_id).await;
    let _invoice_id = generate_invoice(&schema, &ctx, &record_id).await;

    // Verify invoice is linked
    let invoice_id: Option<Uuid> = sqlx::query_scalar!(
        "SELECT invoice_id FROM treatment_records WHERE id = $1",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap();
    assert!(invoice_id.is_some(), "Record should be linked to invoice");

    // Act — update lines (should be locked per business rules, but isn't)
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": {
            "lines": [{ "procedureName": "Changed After Invoice", "amountChargedCents": 99000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { totalChargedCents }
        }"#,
        vars,
    ).await;

    // Assert — CURRENT BEHAVIOR: update succeeds (no lock enforcement)
    // TODO: When lock enforcement is added, this should return BAD_REQUEST
    assert!(resp.errors.is_empty(),
        "Currently no lock enforcement — lines are editable after invoice. \
         When locking is implemented, change this to assert BAD_REQUEST.");
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatmentRecord"]["totalChargedCents"], 99000);
}

// ── Post-payment: staff locked, admin can still edit ──────────────────────────

#[sqlx::test]
async fn test_staff_cannot_update_line_amounts_after_payment(pool: PgPool) {
    // Arrange — create record → invoice → payment
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let _treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let admin_ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;
    let record_id = create_record(&schema, &admin_ctx, patient_id).await;
    let invoice_id = generate_invoice(&schema, &admin_ctx, &record_id).await;
    add_payment(&schema, &admin_ctx, &invoice_id, 12000).await;

    // Act — staff tries to update lines with amounts
    let staff_ctx = auth_context(staff_id, "Staff", "staff");
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": {
            "lines": [{ "procedureName": "Tampered", "amountChargedCents": 99999 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &staff_ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert — staff cannot change line amounts (require_role("admin") check)
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_admin_can_update_lines_after_payment(pool: PgPool) {
    // Arrange — create record → invoice → payment
    let admin_id = seed_user(&pool, "admin").await;
    let patient_id = seed_patient(&pool).await;
    let _treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;
    let record_id = create_record(&schema, &ctx, patient_id).await;
    let invoice_id = generate_invoice(&schema, &ctx, &record_id).await;
    add_payment(&schema, &ctx, &invoice_id, 12000).await;

    // Act — admin updates lines (admin override)
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": {
            "lines": [{ "procedureName": "Admin Correction", "amountChargedCents": 15000 }]
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { totalChargedCents }
        }"#,
        vars,
    ).await;

    // Assert — admin can override
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatmentRecord"]["totalChargedCents"], 15000);

    // Assert — DB: line updated
    let db_total: i64 = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_charged_cents), 0)::BIGINT FROM treatment_record_lines WHERE record_id = $1",
        Uuid::parse_str(&record_id).unwrap(),
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(db_total, 15000);
}

#[sqlx::test]
async fn test_staff_can_update_notes_after_payment(pool: PgPool) {
    // Arrange — create record → invoice → payment
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user(&pool, "staff").await;
    let patient_id = seed_patient(&pool).await;
    let _treatment_id = seed_treatment(&pool, "Cleaning", 12000).await;
    let schema = test_schema(pool.clone());
    let admin_ctx = auth_context(admin_id, "Admin", "admin");

    seed_complete_medical_history(&pool, patient_id).await;
    let record_id = create_record(&schema, &admin_ctx, patient_id).await;
    let invoice_id = generate_invoice(&schema, &admin_ctx, &record_id).await;
    add_payment(&schema, &admin_ctx, &invoice_id, 12000).await;

    // Act — staff updates only notes (no line amounts → no admin check)
    let staff_ctx = auth_context(staff_id, "Staff", "staff");
    let vars = Variables::from_json(json!({
        "id": record_id,
        "input": { "procedureNotes": "Staff added a note after payment" }
    }));
    let resp = execute_with_vars(
        &schema, &staff_ctx,
        r#"mutation UpdateTreatmentRecord($id: UUID!, $input: UpdateTreatmentRecordInput!) {
            updateTreatmentRecord(id: $id, input: $input) { procedureNotes }
        }"#,
        vars,
    ).await;

    // Assert — notes update succeeds (no amount change → no admin required)
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateTreatmentRecord"]["procedureNotes"], "Staff added a note after payment");
}
