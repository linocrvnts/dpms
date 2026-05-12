use async_graphql::{InputObject, Object, SimpleObject, Context};
use chrono::{DateTime, NaiveTime, Utc};
use sqlx::FromRow;

use crate::context::AppContext;
use crate::error::{AppError, AppResult, IntoGqlError, ErrorExtensions};

#[derive(Debug, FromRow)]
pub struct ClinicHoursRow {
    pub day_of_week: i16,
    pub is_open:     bool,
    pub open_time:   Option<NaiveTime>,
    pub close_time:  Option<NaiveTime>,
    pub updated_at:  DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct ClinicHours {
    /// 0 = Sunday, 1 = Monday … 6 = Saturday
    pub day_of_week: i32,
    pub is_open:     bool,
    pub open_time:   Option<String>,   // "HH:MM"
    pub close_time:  Option<String>,   // "HH:MM"
    pub updated_at:  DateTime<Utc>,
}

impl From<ClinicHoursRow> for ClinicHours {
    fn from(r: ClinicHoursRow) -> Self {
        ClinicHours {
            day_of_week: r.day_of_week as i32,
            is_open:     r.is_open,
            open_time:   r.open_time.map(|t| t.format("%H:%M").to_string()),
            close_time:  r.close_time.map(|t| t.format("%H:%M").to_string()),
            updated_at:  r.updated_at,
        }
    }
}

#[derive(InputObject)]
pub struct ClinicHoursInput {
    pub day_of_week: i32,
    pub is_open:     bool,
    /// "HH:MM" format, required when is_open is true
    pub open_time:   Option<String>,
    pub close_time:  Option<String>,
}

// ── Query ─────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct ClinicHoursQuery;

#[Object]
impl ClinicHoursQuery {
    async fn clinic_hours(&self, ctx: &Context<'_>) -> AppResult<Vec<ClinicHours>> {
        let pool = ctx.data_unchecked::<sqlx::PgPool>();

        let rows = sqlx::query_as!(
            ClinicHoursRow,
            "SELECT day_of_week, is_open, open_time, close_time, updated_at
             FROM clinic_hours ORDER BY day_of_week"
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}

// ── Mutation ──────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct ClinicHoursMutation;

#[Object]
impl ClinicHoursMutation {
    /// Update working hours for all days at once — admin only.
    async fn update_clinic_hours(
        &self,
        ctx: &Context<'_>,
        hours: Vec<ClinicHoursInput>,
    ) -> AppResult<Vec<ClinicHours>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;

        let pool = ctx.data_unchecked::<sqlx::PgPool>();

        // Validate all 7 days are provided
        if hours.len() != 7 {
            return Err(AppError::BadRequest(
                "All 7 days must be provided".into()
            ).extend());
        }

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        for h in &hours {
            let open_time: Option<NaiveTime> = h.open_time.as_deref()
                .map(|s| NaiveTime::parse_from_str(s, "%H:%M"))
                .transpose()
                .map_err(|_| AppError::BadRequest("Invalid time format, use HH:MM".into()).extend())?;

            let close_time: Option<NaiveTime> = h.close_time.as_deref()
                .map(|s| NaiveTime::parse_from_str(s, "%H:%M"))
                .transpose()
                .map_err(|_| AppError::BadRequest("Invalid time format, use HH:MM".into()).extend())?;

            sqlx::query!(
                "UPDATE clinic_hours SET
                   is_open    = $1,
                   open_time  = $2,
                   close_time = $3,
                   updated_at = NOW()
                 WHERE day_of_week = $4",
                h.is_open,
                open_time,
                close_time,
                h.day_of_week as i16,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)
            .gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        // Return updated rows
        let rows = sqlx::query_as!(
            ClinicHoursRow,
            "SELECT day_of_week, is_open, open_time, close_time, updated_at
             FROM clinic_hours ORDER BY day_of_week"
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
