use async_graphql::{Context, Object};
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use super::model::*;
use crate::context::AppContext;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PrivacyQuery;

#[Object]
impl PrivacyQuery {
    // ── Public Privacy Notice (no auth) ──────────────────────────────────────

    /// Get the currently active privacy notice — PUBLIC, no authentication required.
    /// Used by the /privacy-policy page which must be accessible to anyone.
    async fn public_privacy_notice(&self, ctx: &Context<'_>) -> AppResult<Option<PrivacyNotice>> {
        let pool = ctx.data_unchecked::<PgPool>();

        let row = sqlx::query_as!(
            PrivacyNoticeRow,
            r#"SELECT id, version, title, body, change_summary, is_active,
                      published_at, created_by, created_at, updated_at
               FROM privacy_notices WHERE is_active = TRUE AND audience = 'patient' LIMIT 1"#
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.map(Into::into))
    }

    /// List active processing purposes — PUBLIC, no authentication required.
    /// Used by the /privacy-policy page to display data processing details.
    async fn public_processing_purposes(&self, ctx: &Context<'_>) -> AppResult<Vec<ProcessingPurpose>> {
        let pool = ctx.data_unchecked::<PgPool>();

        let rows = sqlx::query_as!(
            ProcessingPurposeRow,
            r#"SELECT id, code, name, description, data_categories,
                      lawful_basis AS "lawful_basis: _", consent_required,
                      withdrawal_allowed, retention_days, sharing_recipients,
                      is_active, sort_order, created_at, updated_at
               FROM processing_purposes
               WHERE is_active = TRUE
               ORDER BY sort_order, name"#
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    // ── Privacy Notices ──────────────────────────────────────────────────────

    /// Get the currently active privacy notice.
    async fn active_privacy_notice(&self, ctx: &Context<'_>) -> AppResult<Option<PrivacyNotice>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            PrivacyNoticeRow,
            r#"SELECT id, version, title, body, change_summary, is_active,
                      published_at, created_by, created_at, updated_at
               FROM privacy_notices WHERE is_active = TRUE AND audience = 'patient' LIMIT 1"#
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.map(Into::into))
    }

    /// List all privacy notice versions (admin/DPO only).
    async fn privacy_notices(
        &self,
        ctx: &Context<'_>,
        page: Option<i32>,
        page_size: Option<i32>,
    ) -> AppResult<PrivacyNoticePage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let page = page.unwrap_or(1).max(1);
        let page_size = page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;

        let rows = sqlx::query_as!(
            PrivacyNoticeRow,
            r#"SELECT id, version, title, body, change_summary, is_active,
                      published_at, created_by, created_at, updated_at
               FROM privacy_notices
               ORDER BY created_at DESC
               LIMIT $1 OFFSET $2"#,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM privacy_notices")
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .unwrap_or(0);

        Ok(PrivacyNoticePage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page,
            page_size,
        })
    }

    /// Check if a patient has acknowledged the current active privacy notice.
    async fn patient_privacy_acknowledgement(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Option<PrivacyNoticeAcknowledgement>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            PrivacyNoticeAcknowledgementRow,
            r#"SELECT pna.id, pna.privacy_notice_id, pna.patient_id,
                      pna.acknowledged_by_user_id, pna.ip_address,
                      pna.user_agent, pna.acknowledged_at
               FROM privacy_notice_acknowledgements pna
               JOIN privacy_notices pn ON pn.id = pna.privacy_notice_id
               WHERE pna.patient_id = $1 AND pn.is_active = TRUE AND pn.audience = 'patient'
               LIMIT 1"#,
            patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.map(|r| {
            PrivacyNoticeAcknowledgement {
                id: r.id,
                privacy_notice_id: r.privacy_notice_id,
                privacy_notice_version: None,
                patient_id: r.patient_id,
                acknowledged_by_user_id: r.acknowledged_by_user_id,
                ip_address: r.ip_address,
                acknowledged_at: r.acknowledged_at,
            }
        }))
    }

    /// Check a patient's privacy notice acknowledgement status.
    /// Returns whether they've acknowledged the current active version,
    /// what version they last acknowledged, and what version is required.
    /// Used by the frontend to prompt re-acknowledgement during check-in.
    async fn patient_privacy_status(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<PatientPrivacyStatus> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // Get the current active notice version
        let active_notice = sqlx::query!(
            "SELECT id, version FROM privacy_notices WHERE is_active = TRUE AND audience = 'patient' LIMIT 1"
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Get the patient's name
        let patient = sqlx::query!(
            "SELECT first_name, last_name FROM patients WHERE id = $1",
            patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Patient not found".into()).extend())?;

        let patient_name = format!("{} {}", patient.first_name, patient.last_name);

        // Get the patient's latest acknowledgement (any version)
        let latest_ack = sqlx::query!(
            r#"SELECT pn.version, pna.acknowledged_at
               FROM privacy_notice_acknowledgements pna
               JOIN privacy_notices pn ON pn.id = pna.privacy_notice_id
               WHERE pna.patient_id = $1
               ORDER BY pna.acknowledged_at DESC
               LIMIT 1"#,
            patient_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Check if they've acknowledged the current active version specifically
        let has_current = if let Some(ref notice) = active_notice {
            sqlx::query_scalar!(
                r#"SELECT EXISTS(
                    SELECT 1 FROM privacy_notice_acknowledgements
                    WHERE patient_id = $1 AND privacy_notice_id = $2
                )"#,
                patient_id,
                notice.id,
            )
            .fetch_one(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .unwrap_or(false)
        } else {
            // No active notice — nothing to acknowledge
            true
        };

        Ok(PatientPrivacyStatus {
            patient_id,
            patient_name,
            is_current: has_current,
            last_acknowledged_version: latest_ack.as_ref().map(|a| a.version.clone()),
            last_acknowledged_at: latest_ack.as_ref().map(|a| a.acknowledged_at),
            required_version: active_notice.map(|n| n.version),
        })
    }

    /// List active patients who have NOT acknowledged the current active privacy notice.
    /// Used by the compliance dashboard to identify patients needing re-acknowledgement.
    /// Admin/DPO only.
    async fn patients_pending_reacknowledgement(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        page: Option<i32>,
        page_size: Option<i32>,
    ) -> AppResult<PendingReacknowledgementPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let page = page.unwrap_or(1).max(1);
        let page_size = page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;
        let search_pattern = search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        // Get the active notice
        let active_notice = sqlx::query!(
            "SELECT id, version FROM privacy_notices WHERE is_active = TRUE AND audience = 'patient' LIMIT 1"
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let (active_notice_id, active_version) = match active_notice {
            Some(n) => (n.id, n.version),
            None => {
                // No active notice — no one is pending
                return Ok(PendingReacknowledgementPage {
                    items: vec![],
                    total: 0,
                    page,
                    page_size,
                });
            }
        };

        // Fetch patients who haven't acknowledged the current active version
        let rows = sqlx::query!(
            r#"SELECT p.id AS patient_id,
                      p.first_name || ' ' || p.last_name AS "patient_name!",
                      latest.version AS "last_version?",
                      latest.acknowledged_at AS "last_ack_at?"
               FROM patients p
               LEFT JOIN LATERAL (
                 SELECT pn.version, pna.acknowledged_at
                 FROM privacy_notice_acknowledgements pna
                 JOIN privacy_notices pn ON pn.id = pna.privacy_notice_id
                 WHERE pna.patient_id = p.id
                 ORDER BY pna.acknowledged_at DESC
                 LIMIT 1
               ) latest ON TRUE
               WHERE p.status = 'active'
                 AND NOT EXISTS (
                   SELECT 1 FROM privacy_notice_acknowledgements pna2
                   WHERE pna2.patient_id = p.id AND pna2.privacy_notice_id = $1
                 )
                 AND ($2::text IS NULL OR
                      LOWER(p.first_name || ' ' || p.last_name) LIKE $2)
               ORDER BY p.last_name, p.first_name
               LIMIT $3 OFFSET $4"#,
            active_notice_id,
            search_pattern.clone() as Option<String>,
            page_size as i64,
            offset,
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM patients p
               WHERE p.status = 'active'
                 AND NOT EXISTS (
                   SELECT 1 FROM privacy_notice_acknowledgements pna2
                   WHERE pna2.patient_id = p.id AND pna2.privacy_notice_id = $1
                 )
                 AND ($2::text IS NULL OR
                      LOWER(p.first_name || ' ' || p.last_name) LIKE $2)"#,
            active_notice_id,
            search_pattern as Option<String>,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let items = rows.into_iter().map(|r| PatientPrivacyStatus {
            patient_id: r.patient_id,
            patient_name: r.patient_name,
            is_current: false,
            last_acknowledged_version: r.last_version,
            last_acknowledged_at: r.last_ack_at,
            required_version: Some(active_version.clone()),
        }).collect();

        Ok(PendingReacknowledgementPage {
            items,
            total,
            page,
            page_size,
        })
    }

    // ── Processing Purposes ──────────────────────────────────────────────────

    /// List all active processing purposes (lawful basis framework).
    async fn processing_purposes(&self, ctx: &Context<'_>) -> AppResult<Vec<ProcessingPurpose>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as!(
            ProcessingPurposeRow,
            r#"SELECT id, code, name, description, data_categories,
                      lawful_basis AS "lawful_basis: _", consent_required,
                      withdrawal_allowed, retention_days, sharing_recipients,
                      is_active, sort_order, created_at, updated_at
               FROM processing_purposes
               WHERE is_active = TRUE
               ORDER BY sort_order, name"#
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    // ── Data Processing Consent ──────────────────────────────────────────────

    /// Get the current consent status for all purposes for a patient.
    async fn patient_consent_summary(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Vec<PatientConsentSummary>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        // For each active purpose, get the latest consent event
        let rows = sqlx::query!(
            r#"SELECT
                 pp.id AS purpose_id,
                 pp.code AS purpose_code,
                 pp.name AS purpose_name,
                 pp.consent_required,
                 pp.withdrawal_allowed,
                 dpc.status AS "status?: ConsentStatus",
                 dpc.consented_at AS "consented_at?"
               FROM processing_purposes pp
               LEFT JOIN LATERAL (
                 SELECT status, consented_at
                 FROM data_processing_consents
                 WHERE patient_id = $1 AND purpose_id = pp.id
                 ORDER BY consented_at DESC
                 LIMIT 1
               ) dpc ON TRUE
               WHERE pp.is_active = TRUE
               ORDER BY pp.sort_order, pp.name"#,
            patient_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(|r| {
            PatientConsentSummary {
                purpose_id: r.purpose_id,
                purpose_code: r.purpose_code,
                purpose_name: r.purpose_name,
                consent_required: r.consent_required,
                withdrawal_allowed: r.withdrawal_allowed,
                current_status: r.status.unwrap_or(ConsentStatus::NotApplicable),
                last_updated: r.consented_at,
            }
        }).collect())
    }

    /// Get consent history for a patient (all events, append-only).
    async fn patient_consent_history(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
        purpose_id: Option<Uuid>,
    ) -> AppResult<Vec<DataProcessingConsent>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let rows = sqlx::query_as!(
            DataProcessingConsentRow,
            r#"SELECT dpc.id, dpc.patient_id, dpc.purpose_id,
                      dpc.status AS "status: _", dpc.consent_version,
                      dpc.consent_text, dpc.given_by, dpc.guardian_name,
                      dpc.guardian_relationship, dpc.recorded_by_user_id,
                      dpc.ip_address, dpc.user_agent, dpc.withdrawal_reason,
                      dpc.consented_at
               FROM data_processing_consents dpc
               WHERE dpc.patient_id = $1
                 AND ($2::uuid IS NULL OR dpc.purpose_id = $2)
               ORDER BY dpc.consented_at DESC"#,
            patient_id,
            purpose_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Enrich with purpose info
        let purpose_map: std::collections::HashMap<Uuid, (String, String)> = sqlx::query!(
            "SELECT id, code, name FROM processing_purposes"
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .into_iter()
        .map(|r| (r.id, (r.code, r.name)))
        .collect();

        Ok(rows.into_iter().map(|r| {
            let (code, name) = purpose_map.get(&r.purpose_id)
                .map(|(c, n)| (Some(c.clone()), Some(n.clone())))
                .unwrap_or((None, None));
            let mut consent: DataProcessingConsent = r.into();
            consent.purpose_code = code;
            consent.purpose_name = name;
            consent
        }).collect())
    }

    // ── Data Subject Rights Requests ─────────────────────────────────────────

    /// List data subject rights requests (DPO/admin only).
    async fn data_subject_requests(
        &self,
        ctx: &Context<'_>,
        filter: Option<DataSubjectRequestFilter>,
    ) -> AppResult<DataSubjectRequestPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        // DPO or admin only
        app_ctx.require_role("admin").gql()?;

        let f = filter.unwrap_or(DataSubjectRequestFilter {
            status: None,
            request_type: None,
            patient_id: None,
            assigned_to: None,
            search: None,
            page: None,
            page_size: None,
        });

        let page = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;
        let search = f.search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        let rows = sqlx::query_as!(
            DataSubjectRequestRow,
            r#"SELECT id, request_type AS "request_type: _", patient_id,
                      requester_name, requester_email, requester_phone,
                      requester_relationship, status AS "status: _",
                      assigned_to, due_date, decision_reason, decision_by,
                      decision_at, fulfilled_at, fulfilled_by, description,
                      export_key, created_at, updated_at
               FROM data_subject_requests
               WHERE
                 ($1::dpa_request_status IS NULL OR status = $1)
                 AND ($2::dpa_request_type IS NULL OR request_type = $2)
                 AND ($3::uuid IS NULL OR patient_id = $3)
                 AND ($4::uuid IS NULL OR assigned_to = $4)
                 AND ($5::text IS NULL OR
                      LOWER(requester_name) LIKE $5 OR
                      LOWER(COALESCE(description, '')) LIKE $5)
               ORDER BY created_at DESC
               LIMIT $6 OFFSET $7"#,
            f.status as Option<DsrRequestStatus>,
            f.request_type as Option<DsrRequestType>,
            f.patient_id,
            f.assigned_to,
            search.clone() as Option<String>,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM data_subject_requests
               WHERE
                 ($1::dpa_request_status IS NULL OR status = $1)
                 AND ($2::dpa_request_type IS NULL OR request_type = $2)
                 AND ($3::uuid IS NULL OR patient_id = $3)
                 AND ($4::uuid IS NULL OR assigned_to = $4)
                 AND ($5::text IS NULL OR
                      LOWER(requester_name) LIKE $5 OR
                      LOWER(COALESCE(description, '')) LIKE $5)"#,
            f.status as Option<DsrRequestStatus>,
            f.request_type as Option<DsrRequestType>,
            f.patient_id,
            f.assigned_to,
            search as Option<String>,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        // Enrich with patient names
        let patient_ids: Vec<Uuid> = rows.iter().map(|r| r.patient_id).collect();
        let patient_names: std::collections::HashMap<Uuid, String> = if !patient_ids.is_empty() {
            sqlx::query!(
                "SELECT id, first_name || ' ' || last_name AS name FROM patients WHERE id = ANY($1)",
                &patient_ids
            )
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .into_iter()
            .filter_map(|r| r.name.map(|n| (r.id, n)))
            .collect()
        } else {
            std::collections::HashMap::new()
        };

        let items = rows.into_iter().map(|r| {
            let patient_name = patient_names.get(&r.patient_id).cloned();
            DataSubjectRequest {
                id: r.id,
                request_type: r.request_type,
                patient_id: r.patient_id,
                patient_name,
                requester_name: r.requester_name,
                requester_email: r.requester_email,
                requester_phone: r.requester_phone,
                requester_relationship: r.requester_relationship,
                status: r.status,
                assigned_to: r.assigned_to,
                assigned_to_name: None,
                due_date: r.due_date,
                decision_reason: r.decision_reason,
                decision_at: r.decision_at,
                fulfilled_at: r.fulfilled_at,
                description: r.description,
                created_at: r.created_at,
                updated_at: r.updated_at,
            }
        }).collect();

        Ok(DataSubjectRequestPage { items, total, page, page_size })
    }

    /// Get notes/timeline for a data subject request.
    async fn data_subject_request_notes(
        &self,
        ctx: &Context<'_>,
        request_id: Uuid,
    ) -> AppResult<Vec<DsrNote>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let rows = sqlx::query_as!(
            DsrNoteRow,
            r#"SELECT id, request_id, user_id, user_name, note,
                      old_status AS "old_status: _", new_status AS "new_status: _",
                      created_at
               FROM data_subject_request_notes
               WHERE request_id = $1
               ORDER BY created_at ASC"#,
            request_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    // ── Breach Incidents ─────────────────────────────────────────────────────

    /// List breach incidents (DPO/admin only).
    async fn breach_incidents(
        &self,
        ctx: &Context<'_>,
        filter: Option<BreachIncidentFilter>,
    ) -> AppResult<BreachIncidentPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let f = filter.unwrap_or(BreachIncidentFilter {
            status: None,
            risk_level: None,
            search: None,
            page: None,
            page_size: None,
        });

        let page = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;
        let search = f.search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        let rows = sqlx::query_as!(
            BreachIncidentRow,
            r#"SELECT id, title, description, discovered_at, reported_by,
                      reported_by_name, affected_data_categories,
                      affected_patients_count, risk_level AS "risk_level: _",
                      containment_steps, status AS "status: _",
                      npc_notification_required, npc_notification_deadline,
                      npc_notified_at, npc_reference_number,
                      subject_notification_required, subject_notified_at,
                      resolved_at, resolution_summary, assigned_to,
                      created_at, updated_at
               FROM breach_incidents
               WHERE
                 ($1::dpa_breach_status IS NULL OR status = $1)
                 AND ($2::dpa_breach_risk_level IS NULL OR risk_level = $2)
                 AND ($3::text IS NULL OR
                      LOWER(title) LIKE $3 OR
                      LOWER(COALESCE(description, '')) LIKE $3)
               ORDER BY created_at DESC
               LIMIT $4 OFFSET $5"#,
            f.status as Option<BreachStatus>,
            f.risk_level as Option<BreachRiskLevel>,
            search.clone() as Option<String>,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM breach_incidents
               WHERE
                 ($1::dpa_breach_status IS NULL OR status = $1)
                 AND ($2::dpa_breach_risk_level IS NULL OR risk_level = $2)
                 AND ($3::text IS NULL OR
                      LOWER(title) LIKE $3 OR
                      LOWER(COALESCE(description, '')) LIKE $3)"#,
            f.status as Option<BreachStatus>,
            f.risk_level as Option<BreachRiskLevel>,
            search as Option<String>,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let now = Utc::now();
        let items = rows.into_iter().map(|r| {
            let npc_hours_remaining = if r.npc_notification_required && r.npc_notified_at.is_none() {
                r.npc_notification_deadline.map(|deadline| {
                    let diff = deadline - now;
                    diff.num_minutes() as f64 / 60.0
                })
            } else {
                None
            };
            BreachIncident {
                id: r.id,
                title: r.title,
                description: r.description,
                discovered_at: r.discovered_at,
                reported_by_name: r.reported_by_name,
                affected_data_categories: r.affected_data_categories,
                affected_patients_count: r.affected_patients_count,
                risk_level: r.risk_level,
                containment_steps: r.containment_steps,
                status: r.status,
                npc_notification_required: r.npc_notification_required,
                npc_notification_deadline: r.npc_notification_deadline,
                npc_notified_at: r.npc_notified_at,
                npc_reference_number: r.npc_reference_number,
                subject_notification_required: r.subject_notification_required,
                subject_notified_at: r.subject_notified_at,
                resolved_at: r.resolved_at,
                resolution_summary: r.resolution_summary,
                assigned_to: r.assigned_to,
                assigned_to_name: None,
                npc_hours_remaining,
                created_at: r.created_at,
                updated_at: r.updated_at,
            }
        }).collect();

        Ok(BreachIncidentPage { items, total, page, page_size })
    }

    /// Get timeline entries for a breach incident.
    async fn breach_incident_timeline(
        &self,
        ctx: &Context<'_>,
        incident_id: Uuid,
    ) -> AppResult<Vec<BreachTimelineEntry>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let rows = sqlx::query_as!(
            BreachTimelineRow,
            r#"SELECT id, incident_id, user_id, user_name, action, details,
                      old_status AS "old_status: _", new_status AS "new_status: _",
                      created_at
               FROM breach_incident_timeline
               WHERE incident_id = $1
               ORDER BY created_at ASC"#,
            incident_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    // ── Data Exports ─────────────────────────────────────────────────────────

    /// List data exports for a patient (admin/DPO only).
    async fn data_exports(
        &self,
        ctx: &Context<'_>,
        patient_id: Uuid,
    ) -> AppResult<Vec<DataExport>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let rows = sqlx::query_as!(
            DataExportRow,
            r#"SELECT id, patient_id, requested_by, request_id, format, s3_key, status,
                      included_sections, file_size_bytes, checksum_sha256,
                      generated_by, expires_at, completed_at, created_at
               FROM data_exports
               WHERE patient_id = $1
               ORDER BY created_at DESC"#,
            patient_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(rows.into_iter().map(|r| DataExport {
            id: r.id,
            patient_id: r.patient_id,
            patient_name: None,
            request_id: r.request_id,
            format: r.format,
            status: r.status,
            included_sections: r.included_sections,
            file_size_bytes: r.file_size_bytes,
            checksum_sha256: r.checksum_sha256,
            generated_by: r.generated_by,
            download_url: None,
            expires_at: r.expires_at,
            completed_at: r.completed_at,
            created_at: r.created_at,
        }).collect())
    }

    // ── Compliance Dashboard (Priority 6) ────────────────────────────────────

    /// DPO compliance dashboard — aggregated metrics.
    async fn compliance_dashboard(&self, ctx: &Context<'_>) -> AppResult<ComplianceDashboard> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        // Require admin role (DPO is an admin with is_dpo flag)
        app_ctx.require_role("admin").gql()?;

        let now = Utc::now();
        let sla_warning_date = (now + chrono::Duration::days(3)).date_naive();

        let pending_requests: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM data_subject_requests
               WHERE status NOT IN ('fulfilled', 'cancelled', 'rejected')"#
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let requests_nearing_sla: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM data_subject_requests
               WHERE status NOT IN ('fulfilled', 'cancelled', 'rejected')
                 AND due_date IS NOT NULL AND due_date <= $1"#,
            sla_warning_date
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let withdrawn_consents: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(DISTINCT (patient_id, purpose_id))
               FROM data_processing_consents
               WHERE status = 'withdrawn'"#
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let privacy_acknowledgements_total: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM privacy_notice_acknowledgements"
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let active_breach_incidents: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM breach_incidents
               WHERE status NOT IN ('resolved', 'closed')"#
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let breaches_nearing_npc_deadline: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM breach_incidents
               WHERE npc_notification_required = TRUE
                 AND npc_notified_at IS NULL
                 AND npc_notification_deadline IS NOT NULL
                 AND npc_notification_deadline <= $1"#,
            now + chrono::Duration::hours(24)
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let thirty_days_ago = now - chrono::Duration::days(30);
        let exports_last_30_days: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM data_exports WHERE created_at >= $1",
            thirty_days_ago
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        // High-risk audit events: failed logins, PHI access in last 24h
        let twenty_four_hours_ago = now - chrono::Duration::hours(24);
        let high_risk_audit_events: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM audit_logs
               WHERE created_at >= $1
                 AND (action = 'accessed' OR action = 'deleted')"#,
            twenty_four_hours_ago
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        // Patients pending re-acknowledgement: active patients who have NOT
        // acknowledged the current active privacy notice version.
        let patients_pending_reacknowledgement: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM patients p
               WHERE p.status = 'active'
                 AND EXISTS (SELECT 1 FROM privacy_notices pn WHERE pn.is_active = TRUE AND pn.audience = 'patient')
                 AND NOT EXISTS (
                   SELECT 1 FROM privacy_notice_acknowledgements pna
                   JOIN privacy_notices pn ON pn.id = pna.privacy_notice_id
                   WHERE pna.patient_id = p.id AND pn.is_active = TRUE AND pn.audience = 'patient'
                 )"#
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        Ok(ComplianceDashboard {
            pending_requests,
            requests_nearing_sla,
            withdrawn_consents,
            privacy_acknowledgements_total,
            patients_pending_reacknowledgement,
            active_breach_incidents,
            breaches_nearing_npc_deadline,
            exports_last_30_days,
            high_risk_audit_events,
        })
    }

    // ── Records of Processing Activities (ROPA) ──────────────────────────────

    /// Generate a Records of Processing Activities report (NPC Circular 17-01).
    /// Admin/DPO only.
    async fn ropa_report(&self, ctx: &Context<'_>) -> AppResult<RopaReport> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        // Fetch clinic info (controller details)
        let clinic = sqlx::query!(
            r#"SELECT name, npc_registration_number, dpo_name, dpo_email
               FROM clinic_settings WHERE id = 1"#
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Fetch all active processing purposes
        let purposes = sqlx::query!(
            r#"SELECT id, code, name, description, data_categories,
                      lawful_basis AS "lawful_basis: LawfulBasis",
                      consent_required, retention_days, sharing_recipients
               FROM processing_purposes
               WHERE is_active = TRUE
               ORDER BY sort_order, name"#
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Count active DSAs per purpose
        let dsa_counts = sqlx::query!(
            r#"SELECT unnest(purpose_ids) AS "purpose_id!", COUNT(*) AS "count!"
               FROM data_sharing_agreements
               WHERE status = 'active'
               GROUP BY 1"#
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let dsa_map: std::collections::HashMap<Uuid, i64> = dsa_counts.into_iter()
            .map(|r| (r.purpose_id, r.count))
            .collect();

        // Count data subjects per purpose (patients with granted consent)
        let consent_counts = sqlx::query!(
            r#"SELECT purpose_id, COUNT(DISTINCT patient_id) AS "count!"
               FROM data_processing_consents
               WHERE status = 'granted'
               GROUP BY purpose_id"#
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let consent_map: std::collections::HashMap<Uuid, i64> = consent_counts.into_iter()
            .map(|r| (r.purpose_id, r.count))
            .collect();

        let total_agreements: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM data_sharing_agreements WHERE status = 'active'"
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let total_data_subjects: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM patients WHERE status = 'active'"
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?.unwrap_or(0);

        let entries: Vec<RopaEntry> = purposes.iter().map(|p| {
            RopaEntry {
                purpose_code: p.code.clone(),
                purpose_name: p.name.clone(),
                description: p.description.clone(),
                data_categories: p.data_categories.clone(),
                lawful_basis: p.lawful_basis,
                consent_required: p.consent_required,
                retention_days: p.retention_days,
                sharing_recipients: p.sharing_recipients.clone(),
                active_agreements_count: *dsa_map.get(&p.id).unwrap_or(&0) as i32,
                data_subjects_count: *consent_map.get(&p.id).unwrap_or(&0),
            }
        }).collect();

        Ok(RopaReport {
            controller_name: clinic.name,
            dpo_name: clinic.dpo_name,
            dpo_email: clinic.dpo_email,
            npc_registration_number: clinic.npc_registration_number,
            generated_at: Utc::now(),
            total_purposes: entries.len() as i32,
            entries,
            total_agreements: total_agreements as i32,
            total_data_subjects,
        })
    }

    // ── Data Sharing Agreements ──────────────────────────────────────────────

    /// List data sharing agreements (admin/DPO only).
    async fn data_sharing_agreements(
        &self,
        ctx: &Context<'_>,
        filter: Option<DataSharingAgreementFilter>,
    ) -> AppResult<DataSharingAgreementPage> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_role("admin").gql()?;

        let f = filter.unwrap_or(DataSharingAgreementFilter {
            status: None,
            search: None,
            page: None,
            page_size: None,
        });

        let page = f.page.unwrap_or(1).max(1);
        let page_size = f.page_size.unwrap_or(20).clamp(1, 100);
        let offset = ((page - 1) * page_size) as i64;
        let search = f.search.as_deref().map(|s| format!("%{}%", s.to_lowercase()));

        let rows = sqlx::query_as!(
            DataSharingAgreementRow,
            r#"SELECT id, party_name, party_type, purpose_ids, data_categories,
                      lawful_basis AS "lawful_basis: _", status AS "status: _",
                      signed_date, effective_date, expiry_date,
                      document_reference, notes, created_by, created_at, updated_at
               FROM data_sharing_agreements
               WHERE
                 ($1::dsa_status IS NULL OR status = $1)
                 AND ($2::text IS NULL OR
                      LOWER(party_name) LIKE $2 OR
                      LOWER(COALESCE(notes, '')) LIKE $2)
               ORDER BY party_name
               LIMIT $3 OFFSET $4"#,
            f.status as Option<DsaStatus>,
            search.clone() as Option<String>,
            page_size as i64,
            offset
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        let total: i64 = sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM data_sharing_agreements
               WHERE
                 ($1::dsa_status IS NULL OR status = $1)
                 AND ($2::text IS NULL OR
                      LOWER(party_name) LIKE $2 OR
                      LOWER(COALESCE(notes, '')) LIKE $2)"#,
            f.status as Option<DsaStatus>,
            search as Option<String>,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(0);

        let items: Vec<DataSharingAgreement> = rows.into_iter().map(Into::into).collect();

        Ok(DataSharingAgreementPage { items, total, page, page_size })
    }

    // ── Staff Privacy Notice ─────────────────────────────────────────────────

    /// Get the active staff privacy notice.
    async fn active_staff_privacy_notice(&self, ctx: &Context<'_>) -> AppResult<Option<PrivacyNotice>> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query_as!(
            PrivacyNoticeRow,
            r#"SELECT id, version, title, body, change_summary, is_active,
                      published_at, created_by, created_at, updated_at
               FROM privacy_notices
               WHERE is_active = TRUE AND audience = 'staff'
               LIMIT 1"#
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.map(Into::into))
    }

    /// Check if the current user has acknowledged the active staff privacy notice.
    async fn my_staff_privacy_status(&self, ctx: &Context<'_>) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::Unauthorized("Invalid user ID".into()).extend())?;

        let acknowledged = sqlx::query_scalar!(
            r#"SELECT EXISTS(
                SELECT 1 FROM staff_privacy_acknowledgements spa
                JOIN privacy_notices pn ON pn.id = spa.privacy_notice_id
                WHERE spa.user_id = $1 AND pn.is_active = TRUE AND pn.audience = 'staff'
            )"#,
            user_id
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .unwrap_or(false);

        Ok(acknowledged)
    }
}
