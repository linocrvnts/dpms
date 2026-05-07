use async_graphql::{Context, Object};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::{
    DuplicateCandidateEntry, DuplicateCandidateFilter, DuplicateCandidatePage,
    DuplicateCandidateRow, DuplicateCandidateSort, DuplicateCandidateStatus,
    MergeHistoryEntry, MergeHistoryRow,
};
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, IntoGqlError};

#[derive(Default)]
pub struct PatientDuplicateQuery;

#[Object]
impl PatientDuplicateQuery {
    /// Paginated list of duplicate candidates, optionally filtered by status or patient.
    async fn patient_duplicate_candidates(
        &self,
        ctx: &Context<'_>,
        filter: Option<DuplicateCandidateFilter>,
    ) -> AppResult<DuplicateCandidatePage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let f = filter.unwrap_or(DuplicateCandidateFilter {
            status: None,
            patient_id: None,
            min_confidence: None,
            sort_by: None,
            page: None,
            page_size: None,
        });

        let page = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;
        let sort_by = f.sort_by.unwrap_or(DuplicateCandidateSort::ConfidenceDesc);

        // sqlx doesn't support dynamic ORDER BY via bind params, so we branch.
        let rows = match sort_by {
            DuplicateCandidateSort::ConfidenceDesc => {
                sqlx::query_as_unchecked!(
                    DuplicateCandidateRow,
                    r#"SELECT
                         dc.id,
                         dc.source_patient_id,
                         dc.matched_patient_id,
                         dc.confidence_score::FLOAT8 AS confidence_score,
                         dc.match_reason,
                         dc.status AS "status: DuplicateCandidateStatus",
                         dc.reviewed_by,
                         dc.reviewed_at,
                         dc.created_at,
                         dc.updated_at,
                         sp.first_name  AS source_first_name,
                         sp.last_name   AS source_last_name,
                         sp.date_of_birth AS source_date_of_birth,
                         sp.phone       AS source_phone,
                         mp.first_name  AS matched_first_name,
                         mp.last_name   AS matched_last_name,
                         mp.date_of_birth AS matched_date_of_birth,
                         mp.phone       AS matched_phone
                       FROM patient_duplicate_candidates dc
                       JOIN patients sp ON sp.id = dc.source_patient_id
                       JOIN patients mp ON mp.id = dc.matched_patient_id
                       WHERE
                         ($1::duplicate_candidate_status IS NULL OR dc.status = $1)
                         AND ($2::uuid IS NULL OR dc.source_patient_id = $2 OR dc.matched_patient_id = $2)
                         AND ($5::FLOAT8 IS NULL OR dc.confidence_score >= $5)
                       ORDER BY dc.confidence_score DESC, dc.created_at DESC
                       LIMIT $3 OFFSET $4"#,
                    f.status as Option<DuplicateCandidateStatus>,
                    f.patient_id,
                    page_size as i64,
                    offset,
                    f.min_confidence,
                )
                .fetch_all(pool)
                .await
            }
            DuplicateCandidateSort::CreatedDesc => {
                sqlx::query_as_unchecked!(
                    DuplicateCandidateRow,
                    r#"SELECT
                         dc.id,
                         dc.source_patient_id,
                         dc.matched_patient_id,
                         dc.confidence_score::FLOAT8 AS confidence_score,
                         dc.match_reason,
                         dc.status AS "status: DuplicateCandidateStatus",
                         dc.reviewed_by,
                         dc.reviewed_at,
                         dc.created_at,
                         dc.updated_at,
                         sp.first_name  AS source_first_name,
                         sp.last_name   AS source_last_name,
                         sp.date_of_birth AS source_date_of_birth,
                         sp.phone       AS source_phone,
                         mp.first_name  AS matched_first_name,
                         mp.last_name   AS matched_last_name,
                         mp.date_of_birth AS matched_date_of_birth,
                         mp.phone       AS matched_phone
                       FROM patient_duplicate_candidates dc
                       JOIN patients sp ON sp.id = dc.source_patient_id
                       JOIN patients mp ON mp.id = dc.matched_patient_id
                       WHERE
                         ($1::duplicate_candidate_status IS NULL OR dc.status = $1)
                         AND ($2::uuid IS NULL OR dc.source_patient_id = $2 OR dc.matched_patient_id = $2)
                         AND ($5::FLOAT8 IS NULL OR dc.confidence_score >= $5)
                       ORDER BY dc.created_at DESC
                       LIMIT $3 OFFSET $4"#,
                    f.status as Option<DuplicateCandidateStatus>,
                    f.patient_id,
                    page_size as i64,
                    offset,
                    f.min_confidence,
                )
                .fetch_all(pool)
                .await
            }
        }
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM patient_duplicate_candidates dc
               WHERE
                 ($1::duplicate_candidate_status IS NULL OR dc.status = $1::duplicate_candidate_status)
                 AND ($2::uuid IS NULL OR dc.source_patient_id = $2 OR dc.matched_patient_id = $2)
                 AND ($3::FLOAT8 IS NULL OR dc.confidence_score >= $3)"#,
            f.status.map(|s| s as DuplicateCandidateStatus) as Option<DuplicateCandidateStatus>,
            f.patient_id,
            f.min_confidence,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        // Audit — non-fatal
        let detail = format!("Listed duplicate candidates (page {}, {} results)", page, rows.len());
        let _ = audit(
            pool,
            Uuid::parse_str(&claims.sub).ok(),
            Some(claims.name.as_str()),
            "accessed", "patient_duplicate_candidate",
            None, None,
            Some(&detail),
        ).await;

        Ok(DuplicateCandidatePage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page,
            page_size,
        })
    }

    /// Get duplicate candidates for a specific patient.
    async fn patient_duplicate_candidates_for_patient(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Vec<DuplicateCandidateEntry>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as_unchecked!(
            DuplicateCandidateRow,
            r#"SELECT
                 dc.id,
                 dc.source_patient_id,
                 dc.matched_patient_id,
                 dc.confidence_score::FLOAT8 AS confidence_score,
                 dc.match_reason,
                 dc.status AS "status: DuplicateCandidateStatus",
                 dc.reviewed_by,
                 dc.reviewed_at,
                 dc.created_at,
                 dc.updated_at,
                 sp.first_name  AS source_first_name,
                 sp.last_name   AS source_last_name,
                 sp.date_of_birth AS source_date_of_birth,
                 sp.phone       AS source_phone,
                 mp.first_name  AS matched_first_name,
                 mp.last_name   AS matched_last_name,
                 mp.date_of_birth AS matched_date_of_birth,
                 mp.phone       AS matched_phone
               FROM patient_duplicate_candidates dc
               JOIN patients sp ON sp.id = dc.source_patient_id
               JOIN patients mp ON mp.id = dc.matched_patient_id
               WHERE dc.source_patient_id = $1 OR dc.matched_patient_id = $1
               ORDER BY dc.confidence_score DESC, dc.created_at DESC"#,
            patient_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Get merge history for a specific patient.
    async fn patient_merge_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Vec<MergeHistoryEntry>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as_unchecked!(
            MergeHistoryRow,
            r#"SELECT id, source_patient_id, target_patient_id, merged_by,
                      merged_at, merge_reason, snapshot_before_merge, created_at
               FROM patient_merge_history
               WHERE source_patient_id = $1 OR target_patient_id = $1
               ORDER BY merged_at DESC"#,
            patient_id,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }
}
