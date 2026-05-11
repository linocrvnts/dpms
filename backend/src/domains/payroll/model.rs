use async_graphql::SimpleObject;
use chrono::NaiveDate;
use uuid::Uuid;

// ── Daily summary ─────────────────────────────────────────────────────────────

/// A single day's summary: collections, expenses.
#[derive(SimpleObject, Debug)]
pub struct DailySummary {
    pub date: NaiveDate,
    /// Total collected from patients (all payment methods)
    pub total_collected_cents:   i64,
    /// Breakdown by payment method
    pub cash_collected_cents:    i64,
    pub gcash_collected_cents:   i64,
    pub transfer_collected_cents: i64,
    pub card_collected_cents:    i64,
    /// Total cash disbursements from cash register (excludes internal transfers)
    pub total_expenses_cents:    i64,
    /// Total internal transfers (petty cash draws + replenishments)
    pub total_internal_transfers_cents: i64,
    /// Net cash (cash in − cash out) — "Cash to God"
    pub net_cash_cents:          i64,
}

// ── Payroll summary (bi-monthly) ──────────────────────────────────────────────

/// Per-staff payroll line for a pay period.
#[derive(SimpleObject, Debug)]
pub struct PayrollEntry {
    pub user_id:              Uuid,
    pub staff_name:           String,
    pub role:                 String,
    /// Days present (half-day = 0.5)
    pub days_worked:          f64,
    pub days_absent:          i64,
    pub days_paid_leave:      i64,
    pub days_unpaid_leave:    i64,
    /// Payable days = present + (half_day × 0.5) + paid_leave
    pub payable_days:         f64,
    /// Active daily rate during this period
    pub daily_rate_cents:     i64,
    /// base_salary = payable_days × daily_rate
    pub base_salary_cents:    i64,
    /// Total commission earned in the period (sum of final_amount_cents)
    pub commission_cents:     i64,
    /// Number of commission ledger entries in the period
    pub commission_count:     i32,
    /// total = base_salary + commission
    pub total_pay_cents:      i64,
}

/// Full payroll summary for a bi-monthly period.
#[derive(SimpleObject, Debug)]
pub struct PayrollSummary {
    pub period_from:             NaiveDate,
    pub period_to:               NaiveDate,
    pub entries:                 Vec<PayrollEntry>,
    pub total_base_salary_cents: i64,
    /// Sum of all staff commissions in the period
    pub total_commission_cents:  i64,
    /// total_payroll = total_base_salary + total_commission
    pub total_payroll_cents:     i64,
}
