use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    AttendanceFilter, AttendanceLog, AttendanceLogRow, AttendanceStatus,
    StaffDailyRate, StaffDailyRateRow,
};
use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct AttendanceQuery;

#[Object]
impl AttendanceQuery {
    /// List attendance logs with optional filters.
    async fn attendance_logs(
        &self,
        ctx: &Context<'_>,
        filter: Option<AttendanceFilter>,
    ) -> AppResult<Vec<AttendanceLog>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(AttendanceFilter {
            user_id:   None,
            date_from: None,
            date_to:   None,
            status:    None,
        });

        let rows = sqlx::query_as_unchecked!(
            AttendanceLogRow,
            r#"SELECT
                 a.id, a.user_id, a.date,
                 a.status AS "status: AttendanceStatus",
                 a.notes, a.created_by, a.created_at,
                 u.first_name || ' ' || u.last_name AS staff_name
               FROM attendance_logs a
               JOIN users u ON u.id = a.user_id
               WHERE
                 ($1::uuid IS NULL OR a.user_id = $1)
                 AND ($2::date IS NULL OR a.date >= $2)
                 AND ($3::date IS NULL OR a.date <= $3)
                 AND ($4::attendance_status IS NULL OR a.status = $4)
               ORDER BY a.date DESC, u.last_name, u.first_name"#,
            f.user_id,
            f.date_from,
            f.date_to,
            f.status as Option<AttendanceStatus>,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// All daily rates for a specific staff member (history).
    async fn staff_daily_rates(
        &self,
        ctx: &Context<'_>,
        user_id: Option<Uuid>,
    ) -> AppResult<Vec<StaffDailyRate>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await.map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as_unchecked!(
            StaffDailyRateRow,
            r#"SELECT
                 r.id, r.user_id, r.daily_rate_cents,
                 r.effective_from, r.effective_to, r.notes, r.created_at,
                 u.first_name || ' ' || u.last_name AS staff_name
               FROM staff_daily_rates r
               JOIN users u ON u.id = r.user_id
               WHERE ($1::uuid IS NULL OR r.user_id = $1)
               ORDER BY u.last_name, u.first_name, r.effective_from DESC"#,
            user_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
