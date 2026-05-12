use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domains::audit::log::audit_full;
use crate::error::{AppError, AppResult, IntoGqlError};

// ─── Internal row types for queries ──────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct TreatmentRecordRow {
    id: Uuid,
}

#[derive(Debug, sqlx::FromRow)]
struct TreatmentRecordLineRow {
    id: Uuid,
    record_id: Uuid,
    treatment_id: Option<Uuid>,
    procedure_name: Option<String>,
    amount_charged_cents: i64,
    lab_fee_cents: Option<i64>,
    quantity: i32,
}

#[derive(Debug, sqlx::FromRow)]
struct StaffAssignmentRow {
    record_id: Uuid,
    user_id: Option<Uuid>,
    #[allow(dead_code)]
    staff_name: String,
    role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
struct RuleRow {
    id: Uuid,
    treatment_id: Option<Uuid>,
    category: Option<String>,
    procedure_match: Option<String>,
    clinical_role: String,
    rate_type: String,
    rate_value: i64,
    per_unit_type: String,
    threshold_cents: Option<i64>,
    threshold_scope: Option<String>,
    formula: Option<String>,
    is_active: bool,
    notes: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct TreatmentCategoryRow {
    id: Uuid,
    category: String,
}

// ─── Rule matching helpers ───────────────────────────────────────────────────

/// Check if a procedure name matches a SQL LIKE pattern (case-insensitive).
/// Supports `%` (any sequence) and `_` (single char) wildcards.
fn like_match(pattern: &str, value: &str) -> bool {
    let pattern_lower = pattern.to_lowercase();
    let value_lower = value.to_lowercase();
    like_match_recursive(pattern_lower.as_bytes(), value_lower.as_bytes())
}

fn like_match_recursive(pattern: &[u8], value: &[u8]) -> bool {
    match (pattern.first(), value.first()) {
        (None, None) => true,
        (Some(b'%'), _) => {
            // '%' matches zero or more characters
            like_match_recursive(&pattern[1..], value)
                || (!value.is_empty() && like_match_recursive(pattern, &value[1..]))
        }
        (Some(b'_'), Some(_)) => like_match_recursive(&pattern[1..], &value[1..]),
        (Some(p), Some(v)) if *p == *v => like_match_recursive(&pattern[1..], &value[1..]),
        _ => false,
    }
}

/// Find the best matching rule for a given line + clinical_role.
/// Priority: treatment_id match > procedure_match (LIKE pattern) > category match.
/// Within the same priority level, first by created_at ASC wins.
fn find_matching_rule<'a>(
    rules: &'a [RuleRow],
    clinical_role: &str,
    treatment_id: Option<Uuid>,
    procedure_name: Option<&str>,
    treatment_category: Option<&str>,
) -> Option<&'a RuleRow> {
    let role_rules: Vec<&RuleRow> = rules
        .iter()
        .filter(|r| r.clinical_role == clinical_role)
        .collect();

    // Priority 1: Exact treatment_id match
    if let Some(tid) = treatment_id {
        let matched = role_rules
            .iter()
            .filter(|r| r.treatment_id == Some(tid))
            .min_by_key(|r| r.created_at);
        if let Some(rule) = matched {
            return Some(rule);
        }
    }

    // Priority 2: Procedure name pattern match (LIKE)
    if let Some(proc_name) = procedure_name {
        let matched = role_rules
            .iter()
            .filter(|r| {
                if let Some(ref pattern) = r.procedure_match {
                    like_match(pattern, proc_name)
                } else {
                    false
                }
            })
            .min_by_key(|r| r.created_at);
        if let Some(rule) = matched {
            return Some(rule);
        }
    }

    // Priority 3: Category match
    if let Some(cat) = treatment_category {
        let matched = role_rules
            .iter()
            .filter(|r| r.category.as_deref() == Some(cat))
            .min_by_key(|r| r.created_at);
        if let Some(rule) = matched {
            return Some(rule);
        }
    }

    None
}

// ─── Formula computation ─────────────────────────────────────────────────────

/// Compute the raw commission amount based on the rule's formula and rate type.
/// Returns (raw_amount_cents, computation_details_json).
fn compute_amount(
    rule: &RuleRow,
    line: &TreatmentRecordLineRow,
) -> (i64, serde_json::Value) {
    let formula = rule.formula.as_deref().unwrap_or("standard");

    match formula {
        "denture" => {
            // Denture formula: (lab_fee_cents + 100_000) × 3000 / 10_000
            let lab_fee = line.lab_fee_cents.unwrap_or_else(|| {
                tracing::warn!(
                    line_id = %line.id,
                    record_id = %line.record_id,
                    "Denture line has NULL lab_fee_cents — using 0"
                );
                0
            });
            let base = lab_fee + 100_000; // lab fee + ₱1,000
            let amount = (base * 3000) / 10_000; // × 30%
            let details = json!({
                "formula": "denture",
                "lab_fee_cents": lab_fee,
                "base_amount": base,
                "rate_basis_points": 3000,
                "raw_amount_cents": amount,
            });
            (amount, details)
        }
        _ => {
            // Standard formula
            match rule.rate_type.as_str() {
                "fixed" => {
                    // Fixed: rate_value × quantity
                    let quantity = line.quantity as i64;
                    let amount = rule.rate_value * quantity;
                    let details = json!({
                        "formula": "standard_fixed",
                        "rate_value_cents": rule.rate_value,
                        "quantity": quantity,
                        "per_unit_type": rule.per_unit_type,
                        "raw_amount_cents": amount,
                    });
                    (amount, details)
                }
                "percent" => {
                    // Percent: (amount_charged_cents × rate_value) / 10_000
                    let amount =
                        (line.amount_charged_cents * rule.rate_value) / 10_000;
                    let details = json!({
                        "formula": "standard_percent",
                        "amount_charged_cents": line.amount_charged_cents,
                        "rate_basis_points": rule.rate_value,
                        "raw_amount_cents": amount,
                    });
                    (amount, details)
                }
                _ => {
                    // Unknown rate type — should not happen with DB constraints
                    tracing::warn!(
                        rule_id = %rule.id,
                        rate_type = %rule.rate_type,
                        "Unknown rate_type on commission rule"
                    );
                    (0, json!({"error": "unknown_rate_type"}))
                }
            }
        }
    }
}

// ─── Rule snapshot ───────────────────────────────────────────────────────────

fn build_rule_snapshot(
    rule: &RuleRow,
    procedure_name: Option<&str>,
    computation_details: &serde_json::Value,
) -> serde_json::Value {
    json!({
        "rule_id": rule.id,
        "treatment_id": rule.treatment_id,
        "category": rule.category,
        "procedure_match": rule.procedure_match,
        "clinical_role": rule.clinical_role,
        "rate_type": rule.rate_type,
        "rate_value": rule.rate_value,
        "per_unit_type": rule.per_unit_type,
        "threshold_cents": rule.threshold_cents,
        "threshold_scope": rule.threshold_scope,
        "formula": rule.formula,
        "matched_procedure_name": procedure_name,
        "computation": computation_details,
    })
}

// ─── Public API ──────────────────────────────────────────────────────────────

/// Compute commissions for a fully-paid invoice.
///
/// This function:
/// 1. Checks idempotency (skips if commissions already exist)
/// 2. Loads all active commission rules
/// 3. Fetches treatment records + lines + staff for the invoice
/// 4. For each (line × staff member), matches a rule and computes the commission
/// 5. Applies dentist split for primary/assisting roles
/// 6. Evaluates record-level thresholds
/// 7. Inserts ledger entries with ON CONFLICT DO NOTHING
pub async fn compute_commissions(
    pool: &PgPool,
    invoice_id: Uuid,
    now: DateTime<Utc>,
) -> AppResult<()> {
    // ── Task 23: Idempotency check ───────────────────────────────────────────
    let existing_count: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*)::BIGINT FROM commission_ledger
           WHERE invoice_id = $1 AND status != 'voided'"#,
        invoice_id
    )
    .fetch_one(pool)
    .await
    .map_err(AppError::Database)
    .gql()?
    .unwrap_or(0);

    if existing_count > 0 {
        tracing::info!(
            invoice_id = %invoice_id,
            "Commissions already exist for invoice — skipping (idempotency)"
        );
        return Ok(());
    }

    // ── Task 24: Load all active commission rules ────────────────────────────
    let rules: Vec<RuleRow> = sqlx::query_as!(
        RuleRow,
        r#"SELECT id, treatment_id, category, procedure_match, clinical_role,
                  rate_type, rate_value, per_unit_type, threshold_cents,
                  threshold_scope, formula, is_active, notes, created_at, updated_at
           FROM commission_rules
           WHERE is_active = TRUE
           ORDER BY created_at ASC"#
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    if rules.is_empty() {
        tracing::info!("No active commission rules found — skipping computation");
        return Ok(());
    }

    // ── Task 22: Fetch treatment records linked to this invoice ──────────────
    let records: Vec<TreatmentRecordRow> = sqlx::query_as!(
        TreatmentRecordRow,
        r#"SELECT id FROM treatment_records WHERE invoice_id = $1"#,
        invoice_id
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    if records.is_empty() {
        tracing::info!(
            invoice_id = %invoice_id,
            "No treatment records linked to invoice — no commissions to compute"
        );
        return Ok(());
    }

    let record_ids: Vec<Uuid> = records.iter().map(|r| r.id).collect();

    // Fetch all lines for these records
    let lines: Vec<TreatmentRecordLineRow> = sqlx::query_as!(
        TreatmentRecordLineRow,
        r#"SELECT id, record_id, treatment_id, procedure_name,
                  amount_charged_cents, lab_fee_cents, quantity
           FROM treatment_record_lines
           WHERE record_id = ANY($1)
           ORDER BY record_id, sort_order"#,
        &record_ids
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    // Fetch staff assignments for these records
    let staff: Vec<StaffAssignmentRow> = sqlx::query_as!(
        StaffAssignmentRow,
        r#"SELECT record_id, user_id, staff_name, role
           FROM treatment_record_staff
           WHERE record_id = ANY($1)"#,
        &record_ids
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    // Fetch treatment categories for rule matching (category priority)
    let treatment_ids: Vec<Uuid> = lines
        .iter()
        .filter_map(|l| l.treatment_id)
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();

    let treatment_categories: Vec<TreatmentCategoryRow> = if !treatment_ids.is_empty() {
        sqlx::query_as!(
            TreatmentCategoryRow,
            r#"SELECT id, category FROM treatments WHERE id = ANY($1)"#,
            &treatment_ids
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
    } else {
        vec![]
    };

    let category_map: std::collections::HashMap<Uuid, String> = treatment_categories
        .into_iter()
        .map(|t| (t.id, t.category))
        .collect();

    // ── Task 29: Count dentists per record (for split) ───────────────────────
    let mut dentist_count_per_record: std::collections::HashMap<Uuid, i64> =
        std::collections::HashMap::new();
    for s in &staff {
        if s.role == "primary" || s.role == "assisting" {
            *dentist_count_per_record.entry(s.record_id).or_insert(0) += 1;
        }
    }

    // ── Task 30: Pre-compute record-level sums for threshold evaluation ──────
    // Group lines by record_id and sum amount_charged_cents
    let mut record_line_sum: std::collections::HashMap<Uuid, i64> =
        std::collections::HashMap::new();
    for line in &lines {
        *record_line_sum.entry(line.record_id).or_insert(0) += line.amount_charged_cents;
    }

    // ── Begin transaction for all inserts ────────────────────────────────────
    let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;
    let mut entries_inserted: u64 = 0;

    // ── Process each record ──────────────────────────────────────────────────
    for record_id in &record_ids {
        let record_lines: Vec<&TreatmentRecordLineRow> =
            lines.iter().filter(|l| &l.record_id == record_id).collect();
        let record_staff: Vec<&StaffAssignmentRow> =
            staff.iter().filter(|s| &s.record_id == record_id).collect();

        let dentist_count = dentist_count_per_record.get(record_id).copied().unwrap_or(0);

        // For each line × staff member
        for line in &record_lines {
            for staff_member in &record_staff {
                // Staff must have a user_id to earn commission
                let user_id = match staff_member.user_id {
                    Some(uid) => uid,
                    None => continue,
                };

                let clinical_role = &staff_member.role;

                // ── Task 25: Rule matching ───────────────────────────────────
                let treatment_category = line
                    .treatment_id
                    .and_then(|tid| category_map.get(&tid))
                    .map(|s| s.as_str());

                let matched_rule = find_matching_rule(
                    &rules,
                    clinical_role,
                    line.treatment_id,
                    line.procedure_name.as_deref(),
                    treatment_category,
                );

                let rule = match matched_rule {
                    Some(r) => r,
                    None => continue, // No rule matches → no commission
                };

                // ── Task 30: Record-level threshold evaluation ───────────────
                if let (Some(threshold), Some(scope)) =
                    (rule.threshold_cents, rule.threshold_scope.as_deref())
                {
                    if scope == "record" {
                        let record_sum =
                            record_line_sum.get(record_id).copied().unwrap_or(0);
                        if record_sum <= threshold {
                            // Below threshold — no commission for this line/staff
                            continue;
                        }
                    }
                }

                // ── Tasks 26, 27, 28: Compute amount ─────────────────────────
                let (raw_amount, computation_details) = compute_amount(rule, line);

                if raw_amount <= 0 {
                    continue;
                }

                // ── Task 29: Dentist split ───────────────────────────────────
                let final_amount = if (clinical_role == "primary" || clinical_role == "assisting")
                    && dentist_count > 1
                {
                    raw_amount / dentist_count // floor division
                } else {
                    raw_amount
                };

                // ── Task 31: Rule snapshot ───────────────────────────────────
                let rule_snapshot = build_rule_snapshot(
                    rule,
                    line.procedure_name.as_deref(),
                    &computation_details,
                );

                let full_computation_details = json!({
                    "line_amount_cents": line.amount_charged_cents,
                    "unit_count": line.quantity,
                    "raw_commission_cents": raw_amount,
                    "dentist_count": dentist_count,
                    "split_applied": (clinical_role == "primary" || clinical_role == "assisting") && dentist_count > 1,
                    "final_per_person_cents": final_amount,
                });

                // ── Task 32: Insert ledger entry ─────────────────────────────
                let insert_result = sqlx::query!(
                    r#"INSERT INTO commission_ledger
                        (id, user_id, clinical_role, treatment_record_id,
                         treatment_record_line_id, invoice_id, rule_id,
                         rule_snapshot, computed_amount_cents, final_amount_cents,
                         computation_details, status, earned_at)
                       VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'earned', $12)
                       ON CONFLICT (user_id, treatment_record_line_id, clinical_role)
                           WHERE status != 'voided'
                       DO NOTHING"#,
                    Uuid::new_v4(),
                    user_id,
                    clinical_role.as_str(),
                    *record_id,
                    Some(line.id),
                    invoice_id,
                    Some(rule.id),
                    rule_snapshot,
                    final_amount,
                    final_amount,
                    full_computation_details,
                    now,
                )
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)
                .gql()?;

                entries_inserted += insert_result.rows_affected();
            }
        }
    }

    tx.commit().await.map_err(AppError::Database).gql()?;

    tracing::info!(
        invoice_id = %invoice_id,
        entries_inserted = entries_inserted,
        "Commission computation completed"
    );

    // ── Task 36: Audit log — commission.earned ───────────────────────────────
    if entries_inserted > 0 {
        let _ = audit_full(
            pool,
            None, // no specific user — system action
            Some("system"),
            "created",
            "commission",
            Some(&invoice_id.to_string()),
            None,
            Some(&format!(
                "commission.earned: {} entries created for invoice {}",
                entries_inserted, invoice_id
            )),
            None, None, None,
        )
        .await;
    }

    Ok(())
}

// ─── Task 33: Commission voiding ─────────────────────────────────────────────

/// Void all commission entries for a cancelled invoice.
/// Sets status = 'voided', voided_at = now, voided_reason = reason
/// for all non-voided entries linked to the invoice.
pub async fn void_commissions_for_invoice(
    pool: &PgPool,
    invoice_id: Uuid,
    reason: &str,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let result = sqlx::query!(
        r#"UPDATE commission_ledger
           SET status = 'voided', voided_at = $1, voided_reason = $2
           WHERE invoice_id = $3 AND status IN ('earned', 'overridden')"#,
        now,
        reason,
        invoice_id,
    )
    .execute(pool)
    .await
    .map_err(AppError::Database)
    .gql()?;

    let voided_count = result.rows_affected();

    tracing::info!(
        invoice_id = %invoice_id,
        voided_count = voided_count,
        reason = reason,
        "Voided commission entries for invoice"
    );

    // ── Task 36: Audit log — commission.voided ───────────────────────────────
    if voided_count > 0 {
        let _ = audit_full(
            pool,
            None, // no specific user — system action
            Some("system"),
            "deleted",
            "commission",
            Some(&invoice_id.to_string()),
            None,
            Some(&format!(
                "commission.voided: {} entries voided for invoice {}, reason: {}",
                voided_count, invoice_id, reason
            )),
            None, None, None,
        )
        .await;
    }

    Ok(())
}
