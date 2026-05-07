use async_graphql::{Context, Object, SimpleObject};
use sqlx::PgPool;

use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(SimpleObject, Debug)]
pub struct DashboardStats {
    // Appointments
    pub today_total:      i64,
    pub today_confirmed:  i64,
    pub today_pending:    i64,
    pub today_completed:  i64,
    pub upcoming_7_days:  i64,

    // Patients
    pub total_patients:       i64,
    pub new_patients_month:   i64,

    // Billing (current month)
    pub month_billed_cents:      i64,
    pub month_collected_cents:   i64,
    pub month_outstanding_cents: i64,
    pub pending_invoices:        i64,

    // Inventory
    pub low_stock_count: i64,
}

#[derive(SimpleObject, Debug)]
pub struct RevenuePoint {
    pub month:          String,  // "2026-01"
    pub billed_cents:   i64,
    pub collected_cents: i64,
}

#[derive(Default)]
pub struct DashboardQuery;

#[Object]
impl DashboardQuery {
    /// Aggregate dashboard statistics — single round trip.
    async fn dashboard_stats(&self, ctx: &Context<'_>) -> AppResult<DashboardStats> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let today = chrono::Local::now().date_naive();

        // ── Appointments ──────────────────────────────────────────────────────
        let appt = sqlx::query!(
            r#"SELECT
                 COUNT(*) FILTER (WHERE date = $1)                                          AS "today_total!: i64",
                 COUNT(*) FILTER (WHERE date = $1 AND status = 'confirmed')                 AS "today_confirmed!: i64",
                 COUNT(*) FILTER (WHERE date = $1 AND status = 'pending')                   AS "today_pending!: i64",
                 COUNT(*) FILTER (WHERE date = $1 AND status = 'completed')                 AS "today_completed!: i64",
                 COUNT(*) FILTER (WHERE date > $1 AND date <= $1 + INTERVAL '7 days'
                                    AND status NOT IN ('cancelled','no_show'))               AS "upcoming_7_days!: i64"
               FROM appointments"#,
            today
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // ── Patients ──────────────────────────────────────────────────────────
        let patients = sqlx::query!(
            r#"SELECT
                 COUNT(*) FILTER (WHERE status = 'active')                                  AS "total_patients!: i64",
                 COUNT(*) FILTER (WHERE status = 'active'
                                    AND DATE_TRUNC('month', created_at) = DATE_TRUNC('month', NOW())) AS "new_patients_month!: i64"
               FROM patients"#
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // ── Billing (current month) ───────────────────────────────────────────
        let billing = sqlx::query!(
            r#"SELECT
                 COALESCE(SUM(i.total_cents), 0)::BIGINT AS "billed!: i64",
                 COALESCE((SELECT SUM(ip.amount_cents)
                            FROM invoice_payments ip
                            JOIN invoices inv ON inv.id = ip.invoice_id
                            WHERE DATE_TRUNC('month', inv.created_at) = DATE_TRUNC('month', NOW())
                 ), 0)::BIGINT AS "collected!: i64",
                 COALESCE(SUM(i.total_cents - COALESCE(p.paid,0))
                   FILTER (WHERE i.status IN ('pending','overdue')), 0)::BIGINT AS "outstanding!: i64",
                 COUNT(*) FILTER (WHERE i.status IN ('pending','overdue'))::BIGINT AS "pending_invoices!: i64"
               FROM invoices i
               LEFT JOIN (
                 SELECT invoice_id, SUM(amount_cents) AS paid
                 FROM invoice_payments GROUP BY invoice_id
               ) p ON p.invoice_id = i.id
               WHERE DATE_TRUNC('month', i.created_at) = DATE_TRUNC('month', NOW())"#
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // ── Inventory ─────────────────────────────────────────────────────────
        let low_stock: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*)::BIGINT FROM inventory_items
               WHERE stock_quantity <= min_stock_quantity AND min_stock_quantity > 0"#
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        Ok(DashboardStats {
            today_total:             appt.today_total,
            today_confirmed:         appt.today_confirmed,
            today_pending:           appt.today_pending,
            today_completed:         appt.today_completed,
            upcoming_7_days:         appt.upcoming_7_days,
            total_patients:          patients.total_patients,
            new_patients_month:      patients.new_patients_month,
            month_billed_cents:      billing.billed,
            month_collected_cents:   billing.collected,
            month_outstanding_cents: billing.outstanding,
            pending_invoices:        billing.pending_invoices,
            low_stock_count:         low_stock,
        })
    }

    /// Revenue trend — last N months (default 6).
    /// When `year` is provided, returns all 12 months for that year.
    /// Otherwise falls back to the last `months` months from now.
    async fn revenue_trend(
        &self,
        ctx: &Context<'_>,
        months: Option<i32>,
        year: Option<i32>,
    ) -> AppResult<Vec<RevenuePoint>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        if let Some(y) = year {
            // Year-based: return all 12 months, billed by invoice creation month,
            // collected by payment_date month.
            let rows = sqlx::query!(
                r#"SELECT
                     EXTRACT(MONTH FROM d)::INT                           AS "month!: i32",
                     COALESCE(b.billed, 0)::BIGINT                       AS "billed!: i64",
                     COALESCE(c.collected, 0)::BIGINT                    AS "collected!: i64"
                   FROM generate_series(
                     make_date($1, 1, 1)::timestamp,
                     make_date($1, 12, 1)::timestamp,
                     '1 month'::interval
                   ) AS d
                   LEFT JOIN (
                     SELECT EXTRACT(MONTH FROM created_at)::INT AS mo,
                            SUM(total_cents) AS billed
                     FROM invoices
                     WHERE EXTRACT(YEAR FROM created_at) = $1
                     GROUP BY 1
                   ) b ON b.mo = EXTRACT(MONTH FROM d)::INT
                   LEFT JOIN (
                     SELECT EXTRACT(MONTH FROM ip.payment_date)::INT AS mo,
                            SUM(ip.amount_cents) AS collected
                     FROM invoice_payments ip
                     WHERE EXTRACT(YEAR FROM ip.payment_date) = $1
                     GROUP BY 1
                   ) c ON c.mo = EXTRACT(MONTH FROM d)::INT
                   ORDER BY 1"#,
                y
            )
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

            Ok(rows.into_iter().map(|r| RevenuePoint {
                month:           r.month.to_string(),
                billed_cents:    r.billed,
                collected_cents: r.collected,
            }).collect())
        } else {
            let n = months.unwrap_or(6).clamp(1, 24);

            let rows = sqlx::query!(
                r#"SELECT
                     TO_CHAR(DATE_TRUNC('month', i.created_at), 'YYYY-MM') AS "month!: String",
                     COALESCE(SUM(i.total_cents), 0)::BIGINT               AS "billed!: i64",
                     COALESCE(SUM(COALESCE(p.paid, 0)), 0)::BIGINT         AS "collected!: i64"
                   FROM invoices i
                   LEFT JOIN (
                     SELECT invoice_id, SUM(amount_cents) AS paid
                     FROM invoice_payments GROUP BY invoice_id
                   ) p ON p.invoice_id = i.id
                   WHERE i.created_at >= DATE_TRUNC('month', NOW()) - ($1::int - 1) * INTERVAL '1 month'
                   GROUP BY DATE_TRUNC('month', i.created_at)
                   ORDER BY 1"#,
                n
            )
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)
            .gql()?;

            Ok(rows.into_iter().map(|r| RevenuePoint {
                month:           r.month,
                billed_cents:    r.billed,
                collected_cents: r.collected,
            }).collect())
        }
    }
}
