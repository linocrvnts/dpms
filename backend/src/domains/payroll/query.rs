use async_graphql::{Context, Object};
use chrono::NaiveDate;
use sqlx::PgPool;

use super::model::{DailySummary, PayrollEntry, PayrollSummary};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct PayrollQuery;

#[Object]
impl PayrollQuery {
    /// Daily summary report: collections (by method), expenses, net cash.
    /// Returns one row per day in the range.
    ///
    /// All grouping and filtering uses business dates:
    /// - `invoice_payments.payment_date` for collections
    /// - `cash_register_entries.date` for expenses and internal transfers
    ///
    /// Expenses exclude internal transfers (petty_cash_draw, petty_cash_replenishment).
    async fn daily_summaries(
        &self,
        ctx: &Context<'_>,
        date_from: NaiveDate,
        date_to:   NaiveDate,
    ) -> AppResult<Vec<DailySummary>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        let rows = sqlx::query!(
            r#"WITH dates AS (
                 SELECT d::date AS date
                 FROM generate_series($1::date, $2::date, '1 day') d
               ),
               collections AS (
                 SELECT
                   ip.payment_date AS date,
                   COALESCE(SUM(ip.amount_cents), 0)                                          AS total,
                   COALESCE(SUM(ip.amount_cents) FILTER (WHERE ip.payment_method = 'cash'), 0) AS cash,
                   COALESCE(SUM(ip.amount_cents) FILTER (WHERE ip.payment_method = 'gcash'), 0) AS gcash,
                   COALESCE(SUM(ip.amount_cents) FILTER (WHERE ip.payment_method = 'transfer'), 0) AS transfer,
                   COALESCE(SUM(ip.amount_cents) FILTER (WHERE ip.payment_method = 'credit_debit'), 0) AS card
                 FROM invoice_payments ip
                 WHERE ip.payment_date BETWEEN $1 AND $2
                 GROUP BY ip.payment_date
               ),
               cash_movements AS (
                 SELECT
                   cre.date,
                   -- Expenses: cash_out excluding internal transfers
                   COALESCE(SUM(cre.amount_cents) FILTER (
                     WHERE cre.entry_type = 'cash_out'
                       AND cre.category NOT IN ('petty_cash_draw', 'petty_cash_replenishment')
                   ), 0) AS expenses_out,
                   -- Internal transfers: petty cash draws + replenishments (cash_out only)
                   COALESCE(SUM(cre.amount_cents) FILTER (
                     WHERE cre.entry_type = 'cash_out'
                       AND cre.category IN ('petty_cash_draw', 'petty_cash_replenishment')
                   ), 0) AS internal_out,
                   -- All cash in
                   COALESCE(SUM(cre.amount_cents) FILTER (WHERE cre.entry_type = 'cash_in'), 0) AS total_in,
                   -- All cash out (for net cash calculation)
                   COALESCE(SUM(cre.amount_cents) FILTER (WHERE cre.entry_type = 'cash_out'), 0) AS total_out
                 FROM cash_register_entries cre
                 WHERE cre.date BETWEEN $1 AND $2
                   AND cre.voided_at IS NULL
                 GROUP BY cre.date
               )
               SELECT
                 d.date                                                AS "date!: NaiveDate",
                 COALESCE(c.total, 0)::BIGINT                         AS "total_collected!: i64",
                 COALESCE(c.cash, 0)::BIGINT                          AS "cash_collected!: i64",
                 COALESCE(c.gcash, 0)::BIGINT                         AS "gcash_collected!: i64",
                 COALESCE(c.transfer, 0)::BIGINT                      AS "transfer_collected!: i64",
                 COALESCE(c.card, 0)::BIGINT                          AS "card_collected!: i64",
                 COALESCE(cm_mv.expenses_out, 0)::BIGINT              AS "total_expenses!: i64",
                 COALESCE(cm_mv.internal_out, 0)::BIGINT              AS "total_internal_transfers!: i64",
                 (COALESCE(cm_mv.total_in, 0) - COALESCE(cm_mv.total_out, 0))::BIGINT AS "net_cash!: i64"
               FROM dates d
               LEFT JOIN collections c ON c.date = d.date
               LEFT JOIN cash_movements cm_mv ON cm_mv.date = d.date
               ORDER BY d.date"#,
            date_from,
            date_to,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(|r| DailySummary {
            date:                          r.date,
            total_collected_cents:         r.total_collected,
            cash_collected_cents:          r.cash_collected,
            gcash_collected_cents:         r.gcash_collected,
            transfer_collected_cents:      r.transfer_collected,
            card_collected_cents:          r.card_collected,
            total_expenses_cents:          r.total_expenses,
            total_internal_transfers_cents: r.total_internal_transfers,
            net_cash_cents:                r.net_cash,
        }).collect())
    }

    /// Payroll summary for a bi-monthly period.
    /// Combines attendance × daily rates × commissions per staff member.
    ///
    /// **Pay period handling**: The frontend determines the period boundaries and
    /// sends `date_from` / `date_to` directly. The backend simply filters within
    /// those dates — no special period logic is needed here.
    ///
    /// Dual pay periods (frontend-driven):
    /// - Dentists (primary/assisting): 5th–19th, 20th–4th of next month
    /// - Staff (assistant, assistant_2, receptionist): 1st–15th, 16th–end of month
    ///
    /// **MVP rate selection**: uses the single rate active at the *start* of the
    /// payroll period (`effective_from <= period_start AND (effective_to IS NULL
    /// OR effective_to >= period_start)`). Segmented calculation across multiple
    /// rate changes within one period is not yet implemented.
    async fn payroll_summary(
        &self,
        ctx: &Context<'_>,
        date_from: NaiveDate,
        date_to:   NaiveDate,
    ) -> AppResult<PayrollSummary> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();

        // Attendance + daily rates + commission aggregation per staff.
        //
        // Commission subquery: aggregates commission_ledger entries where
        // earned_at falls within the pay period and status is 'earned' or
        // 'overridden' (voided entries are excluded).
        //
        // Rate selection: the rate active at period_start (date_from).
        let attendance_rows = sqlx::query!(
            r#"SELECT
                 u.id                                                    AS "user_id!: uuid::Uuid",
                 u.first_name || ' ' || u.last_name                     AS "staff_name!: String",
                 u.role                                                  AS "role!: String",
                 COALESCE(SUM(CASE WHEN a.status = 'present' THEN 1.0
                                   WHEN a.status = 'half_day' THEN 0.5
                                   WHEN a.status = 'paid_leave' THEN 1.0
                                   ELSE 0 END), 0)::FLOAT8              AS "days_worked!: f64",
                 COALESCE(COUNT(*) FILTER (WHERE a.status = 'absent'), 0)::BIGINT
                                                                         AS "days_absent!: i64",
                 COALESCE(COUNT(*) FILTER (WHERE a.status = 'paid_leave'), 0)::BIGINT
                                                                         AS "days_paid_leave!: i64",
                 COALESCE(COUNT(*) FILTER (WHERE a.status = 'unpaid_leave'), 0)::BIGINT
                                                                         AS "days_unpaid_leave!: i64",
                 COALESCE(r.daily_rate_cents, 0)::BIGINT                 AS "daily_rate_cents!: i64",
                 COALESCE(comm.total_commission_cents, 0)::BIGINT        AS "commission_cents!: i64",
                 COALESCE(comm.commission_count, 0)::INT4                AS "commission_count!: i32"
               FROM users u
               LEFT JOIN attendance_logs a ON a.user_id = u.id
                 AND a.date BETWEEN $1 AND $2
               LEFT JOIN LATERAL (
                 SELECT daily_rate_cents
                 FROM staff_daily_rates sr
                 WHERE sr.user_id = u.id
                   AND sr.effective_from <= $1
                   AND (sr.effective_to IS NULL OR sr.effective_to >= $1)
                 ORDER BY sr.effective_from DESC
                 LIMIT 1
               ) r ON true
               LEFT JOIN LATERAL (
                 SELECT
                   COALESCE(SUM(cl.final_amount_cents), 0) AS total_commission_cents,
                   COUNT(*)::INT4 AS commission_count
                 FROM commission_ledger cl
                 WHERE cl.user_id = u.id
                   AND cl.earned_at >= $1::date::timestamptz
                   AND cl.earned_at < ($2::date + 1)::timestamptz
                   AND cl.status IN ('earned', 'overridden')
               ) comm ON true
               WHERE u.is_active = true
                 AND u.role IN ('owner', 'admin', 'dentist', 'staff')
               GROUP BY u.id, u.first_name, u.last_name, u.role,
                        r.daily_rate_cents, comm.total_commission_cents, comm.commission_count
               ORDER BY u.last_name, u.first_name"#,
            date_from,
            date_to,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let mut entries = Vec::with_capacity(attendance_rows.len());
        let mut total_base: i64 = 0;
        let mut total_commission: i64 = 0;

        for r in attendance_rows {
            let payable_days = r.days_worked;
            let base_salary = (payable_days * r.daily_rate_cents as f64).round() as i64;
            let commission = r.commission_cents;
            let total_pay = base_salary + commission;

            total_base += base_salary;
            total_commission += commission;

            entries.push(PayrollEntry {
                user_id:           r.user_id,
                staff_name:        r.staff_name,
                role:              r.role,
                days_worked:       r.days_worked,
                days_absent:       r.days_absent,
                days_paid_leave:   r.days_paid_leave,
                days_unpaid_leave: r.days_unpaid_leave,
                payable_days,
                daily_rate_cents:  r.daily_rate_cents,
                base_salary_cents: base_salary,
                commission_cents:  commission,
                commission_count:  r.commission_count,
                total_pay_cents:   total_pay,
            });
        }

        Ok(PayrollSummary {
            period_from:             date_from,
            period_to:               date_to,
            entries,
            total_base_salary_cents: total_base,
            total_commission_cents:  total_commission,
            total_payroll_cents:     total_base + total_commission,
        })
    }
}
