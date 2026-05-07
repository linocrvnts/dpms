#![recursion_limit = "512"]

//! Smoke test: seeds a full clinic scenario and verifies relational integrity.
//! Proves every seed helper inserts valid data that satisfies all FK,
//! UNIQUE, CHECK, and NOT NULL constraints in the real schema.

mod helpers;

use helpers::seed::SeedClinic;
use sqlx::PgPool;

#[sqlx::test]
async fn test_full_seed_inserts_valid_data(pool: PgPool) {
    let ids = SeedClinic::new(&pool).seed().await;

    // ── Branches ──────────────────────────────────────────────────────────
    let branch_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM branches")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(branch_count >= 2, "Expected ≥2 branches, got {}", branch_count);

    // ── Users ─────────────────────────────────────────────────────────────
    let user_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM users")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(user_count >= 6, "Expected ≥6 users, got {}", user_count);

    // At least one inactive user exists
    let inactive_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM users WHERE is_active = false"
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(inactive_count >= 1, "Expected ≥1 inactive user");

    // ── Staff profiles ────────────────────────────────────────────────────
    let profile_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM staff_profiles")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(profile_count >= 4, "Expected ≥4 staff profiles, got {}", profile_count);

    // ── Patients ──────────────────────────────────────────────────────────
    let patient_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM patients")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(patient_count, 3, "Expected 3 patients");

    // Full patient has all optional fields
    let full_email: Option<String> = sqlx::query_scalar!(
        "SELECT email FROM patients WHERE id = $1", ids.patient_full
    ).fetch_one(&pool).await.unwrap();
    assert!(full_email.is_some(), "Full patient should have email");

    // Minimal patient has no optional fields
    let min_email: Option<String> = sqlx::query_scalar!(
        "SELECT email FROM patients WHERE id = $1", ids.patient_minimal.unwrap()
    ).fetch_one(&pool).await.unwrap();
    assert!(min_email.is_none(), "Minimal patient should have no email");

    // ── Medical / dental history ──────────────────────────────────────────
    let med_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM patient_medical_history WHERE patient_id = $1)",
        ids.patient_full
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(med_exists, "Full patient should have medical history");

    let dental_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM patient_dental_history WHERE patient_id = $1)",
        ids.patient_full
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(dental_exists, "Full patient should have dental history");

    let chart_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM patient_dental_chart WHERE patient_id = $1)",
        ids.patient_full
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(chart_exists, "Full patient should have dental chart");

    // ── Consent signatures ────────────────────────────────────────────────
    let sig_count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM patient_consent_signatures WHERE patient_id = $1",
        ids.patient_full
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(sig_count >= 13, "Expected ≥13 consent signatures, got {}", sig_count);

    // ── Appointments ──────────────────────────────────────────────────────
    let appt_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM appointments")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(appt_count, 5, "Expected 5 appointments");

    for status in &["pending", "confirmed", "completed", "cancelled", "no_show"] {
        let exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM appointments WHERE status::text = $1)", *status
        ).fetch_one(&pool).await.unwrap().unwrap_or(false);
        assert!(exists, "Expected appointment with status '{}'", status);
    }

    // ── Treatment records ─────────────────────────────────────────────────
    let rec_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM treatment_records")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(rec_count, 2, "Expected 2 treatment records");

    // At least one record has multiple dentists
    let multi_dentist_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM treatment_record_dentists GROUP BY record_id HAVING COUNT(*) >= 2)"
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(multi_dentist_exists, "Expected a record with ≥2 dentists");

    // ── Invoices ──────────────────────────────────────────────────────────
    let inv_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM invoices")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(inv_count, 4, "Expected 4 invoices");

    // At least one paid invoice
    let paid_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM invoices WHERE status::text = 'paid' AND paid_at IS NOT NULL)"
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(paid_exists, "Expected a paid invoice with paid_at set");

    // At least one draft with no payments
    let draft_no_pay: bool = sqlx::query_scalar!(
        r#"SELECT EXISTS(
            SELECT 1 FROM invoices i
            WHERE i.status::text = 'draft'
              AND NOT EXISTS (SELECT 1 FROM invoice_payments ip WHERE ip.invoice_id = i.id)
        )"#
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(draft_no_pay, "Expected a draft invoice with 0 payments");

    // ── Cash register ─────────────────────────────────────────────────────
    let cash_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM cash_register_entries")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(cash_count >= 4, "Expected ≥4 cash register entries, got {}", cash_count);

    // ── Inventory ─────────────────────────────────────────────────────────
    let inv_item_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM inventory_items")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(inv_item_count >= 4, "Expected ≥4 inventory items, got {}", inv_item_count);

    // At least one zero-stock and one low-stock item
    let zero_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE stock_quantity = 0)"
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(zero_exists, "Expected a zero-stock inventory item");

    let low_exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE stock_quantity > 0 AND stock_quantity <= min_stock_quantity AND min_stock_quantity > 0)"
    ).fetch_one(&pool).await.unwrap().unwrap_or(false);
    assert!(low_exists, "Expected a low-stock inventory item");

    // ── Staff daily rates ─────────────────────────────────────────────────
    let rate_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM staff_daily_rates")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(rate_count >= 5, "Expected ≥5 daily rates, got {}", rate_count);

    // ── Attendance ────────────────────────────────────────────────────────
    let att_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM attendance_logs")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(att_count >= 8, "Expected ≥8 attendance logs, got {}", att_count);

    // ── Audit logs ────────────────────────────────────────────────────────
    let audit_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM audit_logs")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert!(audit_count >= 3, "Expected ≥3 audit logs, got {}", audit_count);

    // ── Notifications ─────────────────────────────────────────────────────
    let notif_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM notifications")
        .fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(notif_count, 3, "Expected 3 notifications");
}
