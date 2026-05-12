//! Automated data retention enforcement (RA 10173 §11(e), §20(a)).
//!
//! Scans records against processing purpose retention periods and applies
//! the appropriate action: anonymize, archive, or restrict.
//!
//! Design principles:
//! - Never hard-deletes clinical or financial records
//! - Anonymization replaces PII with placeholder values
//! - Archival sets patient status to 'archived'
//! - Every action is audit-logged
//! - Supports dry-run mode for preview without changes
//! - Produces a structured job report

use chrono::{NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use std::env;
use uuid::Uuid;

use crate::domains::audit::log::audit_full;

/// Default retention period for login attempts (days).
const DEFAULT_LOGIN_ATTEMPTS_RETENTION_DAYS: i64 = 90;

/// Default retention period for security-relevant records (locked accounts, suspicious activity).
/// Kept longer for audit/compliance purposes.
const DEFAULT_SECURITY_RECORDS_RETENTION_DAYS: i64 = 365;

/// Result of a single retention job run.
#[derive(Debug, Clone, Serialize)]
pub struct RetentionJobReport {
    pub job_id: Uuid,
    pub started_at: chrono::DateTime<Utc>,
    pub completed_at: Option<chrono::DateTime<Utc>>,
    pub dry_run: bool,
    pub records_scanned: i32,
    pub records_anonymized: i32,
    pub records_archived: i32,
    pub records_restricted: i32,
    pub records_deleted: i32,
    pub records_skipped: i32,
    pub errors: i32,
    pub error_details: Vec<String>,
}

/// A processing purpose with its retention configuration.
struct RetentionRule {
    id: Uuid,
    code: String,
    #[allow(dead_code)]
    name: String,
    retention_days: i32,
    data_categories: Vec<String>,
    lawful_basis: String,
}

/// Run the retention enforcement job.
///
/// - `dry_run`: if true, no changes are made — only reports what would happen.
/// - `triggered_by`: identifier for who/what triggered the job (e.g. "EventBridge", "admin:user@clinic.local").
pub async fn run_retention_job(
    pool: &PgPool,
    dry_run: bool,
    triggered_by: &str,
) -> RetentionJobReport {
    let started_at = Utc::now();
    let job_id = Uuid::new_v4();

    // Create the job run record
    let _ = sqlx::query!(
        r#"INSERT INTO retention_job_runs (id, started_at, dry_run, status, triggered_by)
           VALUES ($1, $2, $3, 'running', $4)"#,
        job_id,
        started_at,
        dry_run,
        triggered_by,
    )
    .execute(pool)
    .await;

    let mut report = RetentionJobReport {
        job_id,
        started_at,
        completed_at: None,
        dry_run,
        records_scanned: 0,
        records_anonymized: 0,
        records_archived: 0,
        records_restricted: 0,
        records_deleted: 0,
        records_skipped: 0,
        errors: 0,
        error_details: Vec::new(),
    };

    // 1. Load active processing purposes with retention_days set
    let rules = match load_retention_rules(pool).await {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("Failed to load retention rules: {}", e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
            finalize_report(pool, &mut report).await;
            return report;
        }
    };

    if rules.is_empty() {
        tracing::info!("No retention rules with retention_days configured. Nothing to do.");
        finalize_report(pool, &mut report).await;
        return report;
    }

    tracing::info!("Loaded {} retention rules", rules.len());

    // 2. Process each rule
    for rule in &rules {
        let cutoff_date = Utc::now().date_naive() - chrono::Duration::days(rule.retention_days as i64);

        tracing::info!(
            purpose = %rule.code,
            retention_days = rule.retention_days,
            cutoff = %cutoff_date,
            "Processing retention rule"
        );

        // Determine action based on lawful basis and data categories
        let action = determine_retention_action(rule);

        match action {
            RetentionAction::AnonymizeBilling => {
                process_billing_retention(pool, &mut report, &cutoff_date, dry_run, rule, job_id).await;
            }
            RetentionAction::ArchivePatient => {
                process_patient_archival(pool, &mut report, &cutoff_date, dry_run, rule, job_id).await;
            }
            RetentionAction::RestrictProcessing => {
                process_consent_restriction(pool, &mut report, &cutoff_date, dry_run, rule, job_id).await;
            }
            RetentionAction::Skip => {
                tracing::info!(purpose = %rule.code, "Skipping — legal obligation basis, no automated action");
                report.records_skipped += 1;
            }
        }
    }

    // 3. Process expired data exports (clean up old export files)
    process_expired_exports(pool, &mut report, dry_run, job_id).await;

    // 4. Clean up old login_attempts records
    cleanup_login_attempts(pool, &mut report, dry_run).await;

    // 5. Finalize
    finalize_report(pool, &mut report).await;
    report
}

// ── Retention action determination ────────────────────────────────────────────

#[derive(Debug)]
enum RetentionAction {
    /// Anonymize billing/payment records (remove PII, keep financial aggregates)
    AnonymizeBilling,
    /// Archive patient records (set status to archived, restrict access)
    ArchivePatient,
    /// Restrict processing (mark consent-based data as expired)
    RestrictProcessing,
    /// Skip — legal obligation, cannot be automatically enforced
    Skip,
}

fn determine_retention_action(rule: &RetentionRule) -> RetentionAction {
    match rule.lawful_basis.as_str() {
        // Legal obligation — never auto-delete, only flag for manual review
        "legal_obligation" => RetentionAction::Skip,
        // Contract-based billing — anonymize PII but keep financial records
        "contract" if rule.data_categories.iter().any(|c| c.contains("payment") || c.contains("billing")) => {
            RetentionAction::AnonymizeBilling
        }
        // Contract-based with patient records — archive
        "contract" => RetentionAction::ArchivePatient,
        // Consent-based — restrict processing (mark as expired)
        "consent" => RetentionAction::RestrictProcessing,
        // Legitimate interest — restrict
        "legitimate_interest" => RetentionAction::RestrictProcessing,
        // Default: skip
        _ => RetentionAction::Skip,
    }
}

// ── Retention processors ──────────────────────────────────────────────────────

/// Anonymize billing records past retention: replace patient PII in invoice notes,
/// but keep the financial data intact for tax/audit purposes.
async fn process_billing_retention(
    pool: &PgPool,
    report: &mut RetentionJobReport,
    cutoff_date: &NaiveDate,
    dry_run: bool,
    rule: &RetentionRule,
    _job_id: Uuid,
) {
    // Find invoices created before the cutoff that are fully paid and not yet anonymized
    let rows = match sqlx::query!(
        r#"SELECT i.id, i.patient_id, i.notes
           FROM invoices i
           WHERE i.created_at::date < $1
             AND i.status = 'paid'
             AND i.notes IS DISTINCT FROM '[ANONYMIZED]'
           LIMIT 1000"#,
        *cutoff_date,
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("billing_retention query failed: {}", e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
            return;
        }
    };

    report.records_scanned += rows.len() as i32;

    for row in &rows {
        if dry_run {
            tracing::info!(invoice_id = %row.id, "DRY RUN: Would anonymize invoice notes");
            report.records_anonymized += 1;
            continue;
        }

        // Anonymize: clear notes (may contain patient references)
        let result = sqlx::query!(
            "UPDATE invoices SET notes = '[ANONYMIZED]', updated_at = NOW() WHERE id = $1",
            row.id
        )
        .execute(pool)
        .await;

        match result {
            Ok(_) => {
                report.records_anonymized += 1;
                let _ = audit_full(
                    pool, None, Some("retention_system"),
                    "updated", "invoice",
                    Some(&row.id.to_string()), None,
                    Some(&format!("Retention: anonymized notes (purpose: {}, cutoff: {})",
                        rule.code, cutoff_date)),
                    None, None, None).await;
            }
            Err(e) => {
                let msg = format!("Failed to anonymize invoice {}: {}", row.id, e);
                tracing::error!("{}", msg);
                report.errors += 1;
                report.error_details.push(msg);
            }
        }
    }
}

/// Archive patients whose last activity is past the retention period.
/// Only archives patients who have no recent appointments, treatment records,
/// or invoices within the retention window.
async fn process_patient_archival(
    pool: &PgPool,
    report: &mut RetentionJobReport,
    cutoff_date: &NaiveDate,
    dry_run: bool,
    rule: &RetentionRule,
    _job_id: Uuid,
) {
    // Find active patients with no activity since the cutoff
    let rows = match sqlx::query!(
        r#"SELECT p.id, p.first_name, p.last_name
           FROM patients p
           WHERE p.status = 'active'
             AND p.updated_at::date < $1
             AND NOT EXISTS (
               SELECT 1 FROM appointments a
               WHERE a.patient_id = p.id AND a.date >= $1
             )
             AND NOT EXISTS (
               SELECT 1 FROM treatment_records tr
               WHERE tr.patient_id = p.id AND tr.date >= $1
             )
             AND NOT EXISTS (
               SELECT 1 FROM invoices i
               WHERE i.patient_id = p.id AND i.created_at::date >= $1
             )
           LIMIT 500"#,
        *cutoff_date,
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("patient_archival query failed: {}", e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
            return;
        }
    };

    report.records_scanned += rows.len() as i32;

    for row in &rows {
        if dry_run {
            tracing::info!(
                patient_id = %row.id,
                name = %format!("{} {}", row.first_name, row.last_name),
                "DRY RUN: Would archive patient"
            );
            report.records_archived += 1;
            continue;
        }

        let result = sqlx::query!(
            "UPDATE patients SET status = 'archived', updated_at = NOW() WHERE id = $1",
            row.id
        )
        .execute(pool)
        .await;

        match result {
            Ok(_) => {
                report.records_archived += 1;
                let patient_name = format!("{} {}", row.first_name, row.last_name);
                let _ = audit_full(
                    pool, None, Some("retention_system"),
                    "updated", "patient",
                    Some(&row.id.to_string()), Some(&patient_name),
                    Some(&format!("Retention: archived (purpose: {}, no activity since {})",
                        rule.code, cutoff_date)),
                    None, None, None).await;
            }
            Err(e) => {
                let msg = format!("Failed to archive patient {}: {}", row.id, e);
                tracing::error!("{}", msg);
                report.errors += 1;
                report.error_details.push(msg);
            }
        }
    }
}

/// Restrict processing for consent-based purposes past retention:
/// Mark consent records as expired where the consent was granted before the cutoff
/// and no more recent grant exists.
async fn process_consent_restriction(
    pool: &PgPool,
    report: &mut RetentionJobReport,
    cutoff_date: &NaiveDate,
    dry_run: bool,
    rule: &RetentionRule,
    _job_id: Uuid,
) {
    // Find the latest granted consent per (patient, purpose) that is older than cutoff
    let rows = match sqlx::query!(
        r#"SELECT DISTINCT ON (dpc.patient_id)
                  dpc.id, dpc.patient_id, dpc.purpose_id, dpc.consented_at
           FROM data_processing_consents dpc
           WHERE dpc.purpose_id = $1
             AND dpc.status = 'granted'
             AND dpc.consented_at::date < $2
             AND NOT EXISTS (
               SELECT 1 FROM data_processing_consents newer
               WHERE newer.patient_id = dpc.patient_id
                 AND newer.purpose_id = dpc.purpose_id
                 AND newer.consented_at > dpc.consented_at
             )
           ORDER BY dpc.patient_id, dpc.consented_at DESC
           LIMIT 500"#,
        rule.id,
        *cutoff_date,
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("consent_restriction query failed for {}: {}", rule.code, e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
            return;
        }
    };

    report.records_scanned += rows.len() as i32;

    for row in &rows {
        if dry_run {
            tracing::info!(
                patient_id = %row.patient_id,
                purpose = %rule.code,
                "DRY RUN: Would mark consent as expired"
            );
            report.records_restricted += 1;
            continue;
        }

        // Insert an 'expired' event into the append-only consent log
        let result = sqlx::query!(
            r#"INSERT INTO data_processing_consents
               (patient_id, purpose_id, status, given_by, recorded_by_user_id)
               VALUES ($1, $2, 'expired', 'system', NULL)"#,
            row.patient_id,
            row.purpose_id,
        )
        .execute(pool)
        .await;

        match result {
            Ok(_) => {
                report.records_restricted += 1;
                let _ = audit_full(
                    pool, None, Some("retention_system"),
                    "consent_withdrawn", "data_processing_consent",
                    Some(&row.patient_id.to_string()), None,
                    Some(&format!("Retention: consent expired (purpose: {}, granted: {}, retention: {} days)",
                        rule.code, row.consented_at.date_naive(), rule.retention_days)),
                    None, None, None).await;
            }
            Err(e) => {
                let msg = format!("Failed to expire consent for patient {}: {}", row.patient_id, e);
                tracing::error!("{}", msg);
                report.errors += 1;
                report.error_details.push(msg);
            }
        }
    }
}

/// Clean up expired data exports — mark as expired and log.
async fn process_expired_exports(
    pool: &PgPool,
    report: &mut RetentionJobReport,
    dry_run: bool,
    _job_id: Uuid,
) {
    let now = Utc::now();
    let rows = match sqlx::query!(
        r#"SELECT id, patient_id, s3_key
           FROM data_exports
           WHERE status = 'completed'
             AND expires_at IS NOT NULL
             AND expires_at < $1
           LIMIT 200"#,
        now,
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            let msg = format!("expired_exports query failed: {}", e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
            return;
        }
    };

    report.records_scanned += rows.len() as i32;

    for row in &rows {
        if dry_run {
            tracing::info!(export_id = %row.id, "DRY RUN: Would mark export as expired");
            report.records_archived += 1;
            continue;
        }

        let result = sqlx::query!(
            "UPDATE data_exports SET status = 'expired' WHERE id = $1",
            row.id
        )
        .execute(pool)
        .await;

        match result {
            Ok(_) => {
                report.records_archived += 1;
                let _ = audit_full(
                    pool, None, Some("retention_system"),
                    "updated", "data_export",
                    Some(&row.id.to_string()), None,
                    Some("Retention: export marked as expired"),
                    None, None, None).await;
            }
            Err(e) => {
                let msg = format!("Failed to expire export {}: {}", row.id, e);
                tracing::error!("{}", msg);
                report.errors += 1;
                report.error_details.push(msg);
            }
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Resolve the login_attempts retention period from environment variables.
///
/// - `LOGIN_ATTEMPTS_RETENTION_DAYS`: retention for normal login attempts (default: 90).
/// - `SECURITY_RECORDS_RETENTION_DAYS`: retention for security-relevant records
///   (locked-out attempts where failed_count >= threshold). Default: 365.
///   Must be >= LOGIN_ATTEMPTS_RETENTION_DAYS.
fn login_attempts_retention_config() -> (i64, i64) {
    let normal_days = env::var("LOGIN_ATTEMPTS_RETENTION_DAYS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(DEFAULT_LOGIN_ATTEMPTS_RETENTION_DAYS);

    let security_days = env::var("SECURITY_RECORDS_RETENTION_DAYS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(DEFAULT_SECURITY_RECORDS_RETENTION_DAYS)
        .max(normal_days); // security retention must be >= normal retention

    (normal_days, security_days)
}

/// Delete old login_attempts records past their retention period.
///
/// - Normal attempts (succeeded=true, or isolated failures): deleted after `LOGIN_ATTEMPTS_RETENTION_DAYS` (default 90).
/// - Security-relevant records (bursts of failures indicating lockout/brute-force):
///   retained longer per `SECURITY_RECORDS_RETENTION_DAYS` (default 365) for audit policy.
///
/// Login attempts are operational security data, not clinical or financial records,
/// so hard-delete is appropriate.
async fn cleanup_login_attempts(
    pool: &PgPool,
    report: &mut RetentionJobReport,
    dry_run: bool,
) {
    let (normal_days, security_days) = login_attempts_retention_config();
    let normal_cutoff = Utc::now() - chrono::Duration::days(normal_days);
    let security_cutoff = Utc::now() - chrono::Duration::days(security_days);

    tracing::info!(
        normal_retention_days = normal_days,
        security_retention_days = security_days,
        normal_cutoff = %normal_cutoff.format("%Y-%m-%d"),
        security_cutoff = %security_cutoff.format("%Y-%m-%d"),
        "Cleaning up old login_attempts"
    );

    // Count records eligible for deletion:
    // 1. Successful attempts older than normal_cutoff — always safe to delete
    // 2. Failed attempts older than normal_cutoff that are NOT part of a lockout burst
    // 3. Security-relevant failed attempts (lockout bursts) older than security_cutoff
    //
    // A "security-relevant" record is a failed attempt where the same email had
    // >= 5 failures within a 15-minute window around that attempt. We use a simpler
    // heuristic: delete all succeeded=true past normal_cutoff, and all succeeded=false
    // past security_cutoff. This ensures lockout/brute-force evidence is kept longer.

    // Phase 1: Delete successful login attempts past normal retention
    let success_result = if dry_run {
        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM login_attempts
               WHERE succeeded = true AND created_at < $1"#,
            normal_cutoff,
        )
        .fetch_one(pool)
        .await
    } else {
        // Delete and return count via CTE
        sqlx::query_scalar!(
            r#"WITH deleted AS (
                 DELETE FROM login_attempts
                 WHERE succeeded = true AND created_at < $1
                 RETURNING id
               )
               SELECT COUNT(*) FROM deleted"#,
            normal_cutoff,
        )
        .fetch_one(pool)
        .await
    };

    match success_result {
        Ok(count) => {
            let n = count.unwrap_or(0) as i32;
            if n > 0 {
                report.records_deleted += n;
                report.records_scanned += n;
                if dry_run {
                    tracing::info!("DRY RUN: Would delete {} successful login attempts older than {} days", n, normal_days);
                } else {
                    tracing::info!("Deleted {} successful login attempts older than {} days", n, normal_days);
                }
            }
        }
        Err(e) => {
            let msg = format!("login_attempts cleanup (succeeded) failed: {}", e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
        }
    }

    // Phase 2: Delete failed login attempts past security retention
    let failed_result = if dry_run {
        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM login_attempts
               WHERE succeeded = false AND created_at < $1"#,
            security_cutoff,
        )
        .fetch_one(pool)
        .await
    } else {
        sqlx::query_scalar!(
            r#"WITH deleted AS (
                 DELETE FROM login_attempts
                 WHERE succeeded = false AND created_at < $1
                 RETURNING id
               )
               SELECT COUNT(*) FROM deleted"#,
            security_cutoff,
        )
        .fetch_one(pool)
        .await
    };

    match failed_result {
        Ok(count) => {
            let n = count.unwrap_or(0) as i32;
            if n > 0 {
                report.records_deleted += n;
                report.records_scanned += n;
                if dry_run {
                    tracing::info!("DRY RUN: Would delete {} failed login attempts older than {} days", n, security_days);
                } else {
                    tracing::info!("Deleted {} failed login attempts older than {} days", n, security_days);
                }
            }
        }
        Err(e) => {
            let msg = format!("login_attempts cleanup (failed) failed: {}", e);
            tracing::error!("{}", msg);
            report.errors += 1;
            report.error_details.push(msg);
        }
    }

    // Audit summary
    let total_deleted = report.records_deleted;
    if total_deleted > 0 || dry_run {
        let details = format!(
            "Login attempts cleanup: {} records {} (normal retention: {} days, security retention: {} days)",
            total_deleted,
            if dry_run { "would be deleted" } else { "deleted" },
            normal_days,
            security_days,
        );
        let _ = audit_full(
            pool, None, Some("retention_system"),
            "deleted", "login_attempts",
            None, None,
            Some(&details),
            None, None, None).await;
    }
}

// ── Other helpers ─────────────────────────────────────────────────────────────

async fn load_retention_rules(pool: &PgPool) -> Result<Vec<RetentionRule>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT id, code, name, retention_days, data_categories, lawful_basis::text AS "lawful_basis!"
           FROM processing_purposes
           WHERE is_active = TRUE AND retention_days IS NOT NULL
           ORDER BY sort_order"#
    )
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| RetentionRule {
        id: r.id,
        code: r.code,
        name: r.name,
        retention_days: r.retention_days.unwrap_or(0),
        data_categories: r.data_categories,
        lawful_basis: r.lawful_basis,
    }).collect())
}

async fn finalize_report(pool: &PgPool, report: &mut RetentionJobReport) {
    let completed_at = Utc::now();
    report.completed_at = Some(completed_at);

    let status = if report.errors > 0 { "completed_with_errors" } else { "completed" };
    let error_details = if report.error_details.is_empty() {
        None
    } else {
        Some(report.error_details.join("\n"))
    };

    let _ = sqlx::query!(
        r#"UPDATE retention_job_runs SET
             completed_at = $1,
             status = $2,
             records_scanned = $3,
             records_anonymized = $4,
             records_archived = $5,
             records_restricted = $6,
             records_deleted = $7,
             records_skipped = $8,
             errors = $9,
             error_details = $10
           WHERE id = $11"#,
        completed_at,
        status,
        report.records_scanned,
        report.records_anonymized,
        report.records_archived,
        report.records_restricted,
        report.records_deleted,
        report.records_skipped,
        report.errors,
        error_details,
        report.job_id,
    )
    .execute(pool)
    .await;

    // Audit the job completion
    let _ = audit_full(
        pool, None, Some("retention_system"),
        "created", "retention_job",
        Some(&report.job_id.to_string()), None,
        Some(&format!(
            "Retention job {} (dry_run={}): scanned={}, anonymized={}, archived={}, restricted={}, deleted={}, skipped={}, errors={}",
            status, report.dry_run,
            report.records_scanned, report.records_anonymized,
            report.records_archived, report.records_restricted,
            report.records_deleted, report.records_skipped, report.errors,
        )),
        None, None, None).await;

    tracing::info!(
        job_id = %report.job_id,
        dry_run = report.dry_run,
        scanned = report.records_scanned,
        anonymized = report.records_anonymized,
        archived = report.records_archived,
        restricted = report.records_restricted,
        deleted = report.records_deleted,
        skipped = report.records_skipped,
        errors = report.errors,
        "Retention job complete"
    );
}
