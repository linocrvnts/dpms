use async_graphql::{Context, Object};
use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::model::*;
use crate::context::AppContext;
use crate::domains::audit::log::audit;
use crate::error::{AppError, AppResult, ErrorExtensions, IntoGqlError};

#[derive(Default)]
pub struct PrivacyBreachMutation;

#[Object]
impl PrivacyBreachMutation {
    // ══════════════════════════════════════════════════════════════════════════
    // PRIORITY 7: BREACH INCIDENTS
    // ══════════════════════════════════════════════════════════════════════════

    /// Report a new breach incident (DPO/admin only).
    /// Automatically calculates the 72-hour NPC notification deadline.
    async fn create_breach_incident(
        &self,
        ctx: &Context<'_>,
        input: CreateBreachIncidentInput,
    ) -> AppResult<BreachIncident> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        let npc_required = input.npc_notification_required.unwrap_or(false);
        // 72-hour deadline from discovery (RA 10173 IRR §20(f))
        let npc_deadline = if npc_required {
            Some(input.discovered_at + Duration::hours(72))
        } else {
            None
        };

        let row = sqlx::query_as!(
            BreachIncidentRow,
            r#"INSERT INTO breach_incidents
               (title, description, discovered_at, reported_by, reported_by_name,
                affected_data_categories, affected_patients_count, risk_level,
                containment_steps, npc_notification_required, npc_notification_deadline,
                subject_notification_required)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
               RETURNING id, title, description, discovered_at, reported_by,
                         reported_by_name, affected_data_categories,
                         affected_patients_count, risk_level AS "risk_level: _",
                         containment_steps, status AS "status: _",
                         npc_notification_required, npc_notification_deadline,
                         npc_notified_at, npc_reference_number,
                         subject_notification_required, subject_notified_at,
                         resolved_at, resolution_summary, assigned_to,
                         created_at, updated_at"#,
            input.title,
            input.description,
            input.discovered_at,
            user_id,
            claims.name,
            &input.affected_data_categories,
            input.affected_patients_count,
            input.risk_level as BreachRiskLevel,
            input.containment_steps,
            npc_required,
            npc_deadline,
            input.subject_notification_required.unwrap_or(false),
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Add initial timeline entry
        sqlx::query!(
            r#"INSERT INTO breach_incident_timeline
               (incident_id, user_id, user_name, action, details, new_status)
               VALUES ($1, $2, $3, $4, $5, 'detected')"#,
            row.id,
            user_id,
            claims.name,
            "Incident reported",
            Some(format!("Risk level: {:?}", row.risk_level)),
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // Audit
        let _ = audit(pool, user_id, Some(&claims.name),
            "breach_reported", "breach_incident",
            Some(&row.id.to_string()), Some(&row.title),
            Some(&format!("Risk: {:?}, NPC required: {}", row.risk_level, npc_required)), app_ctx).await;

        let now = Utc::now();
        let npc_hours_remaining = if row.npc_notification_required && row.npc_notified_at.is_none() {
            row.npc_notification_deadline.map(|d| (d - now).num_minutes() as f64 / 60.0)
        } else {
            None
        };

        Ok(BreachIncident {
            id: row.id,
            title: row.title,
            description: row.description,
            discovered_at: row.discovered_at,
            reported_by_name: row.reported_by_name,
            affected_data_categories: row.affected_data_categories,
            affected_patients_count: row.affected_patients_count,
            risk_level: row.risk_level,
            containment_steps: row.containment_steps,
            status: row.status,
            npc_notification_required: row.npc_notification_required,
            npc_notification_deadline: row.npc_notification_deadline,
            npc_notified_at: row.npc_notified_at,
            npc_reference_number: row.npc_reference_number,
            subject_notification_required: row.subject_notification_required,
            subject_notified_at: row.subject_notified_at,
            resolved_at: row.resolved_at,
            resolution_summary: row.resolution_summary,
            assigned_to: row.assigned_to,
            assigned_to_name: None,
            npc_hours_remaining,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    /// Update a breach incident (DPO/admin only).
    async fn update_breach_incident(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateBreachIncidentInput,
    ) -> AppResult<bool> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Get current for timeline
        let current = sqlx::query!(
            r#"SELECT status AS "status: BreachStatus", title FROM breach_incidents WHERE id = $1"#,
            id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Breach incident not found".into()).extend())?;

        let mut tx = pool.begin().await.map_err(AppError::Database).gql()?;

        // Status change
        if let Some(new_status) = input.status {
            let resolved_at = match new_status {
                BreachStatus::Resolved | BreachStatus::Closed => Some(Utc::now()),
                _ => None,
            };

            sqlx::query!(
                r#"UPDATE breach_incidents SET
                     status = $1, resolved_at = COALESCE($2, resolved_at)
                   WHERE id = $3"#,
                new_status as BreachStatus,
                resolved_at,
                id,
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;

            // Timeline entry for status change
            sqlx::query!(
                r#"INSERT INTO breach_incident_timeline
                   (incident_id, user_id, user_name, action, old_status, new_status)
                   VALUES ($1, $2, $3, $4, $5, $6)"#,
                id, user_id, claims.name,
                format!("Status changed to {:?}", new_status),
                current.status as BreachStatus,
                new_status as BreachStatus,
            )
            .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        // Other field updates
        if let Some(ref title) = input.title {
            sqlx::query!("UPDATE breach_incidents SET title = $1 WHERE id = $2", title, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(ref desc) = input.description {
            sqlx::query!("UPDATE breach_incidents SET description = $1 WHERE id = $2", desc, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(ref cats) = input.affected_data_categories {
            sqlx::query!("UPDATE breach_incidents SET affected_data_categories = $1 WHERE id = $2", cats, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(count) = input.affected_patients_count {
            sqlx::query!("UPDATE breach_incidents SET affected_patients_count = $1 WHERE id = $2", count, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(level) = input.risk_level {
            sqlx::query!("UPDATE breach_incidents SET risk_level = $1 WHERE id = $2", level as BreachRiskLevel, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(ref steps) = input.containment_steps {
            sqlx::query!("UPDATE breach_incidents SET containment_steps = $1 WHERE id = $2", steps, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(npc_req) = input.npc_notification_required {
            let deadline = if npc_req {
                // Recalculate from discovered_at
                let discovered: chrono::DateTime<Utc> = sqlx::query_scalar!(
                    "SELECT discovered_at FROM breach_incidents WHERE id = $1", id
                ).fetch_one(&mut *tx).await.map_err(AppError::Database).gql()?;
                Some(discovered + Duration::hours(72))
            } else {
                None
            };
            sqlx::query!(
                "UPDATE breach_incidents SET npc_notification_required = $1, npc_notification_deadline = $2 WHERE id = $3",
                npc_req, deadline, id
            ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(notified_at) = input.npc_notified_at {
            sqlx::query!("UPDATE breach_incidents SET npc_notified_at = $1 WHERE id = $2", notified_at, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;

            sqlx::query!(
                r#"INSERT INTO breach_incident_timeline
                   (incident_id, user_id, user_name, action, details)
                   VALUES ($1, $2, $3, 'NPC notified', $4)"#,
                id, user_id, claims.name,
                Some(format!("Notified at: {}", notified_at)),
            ).execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(ref npc_ref) = input.npc_reference_number {
            sqlx::query!("UPDATE breach_incidents SET npc_reference_number = $1 WHERE id = $2", npc_ref, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(notified_at) = input.subject_notified_at {
            sqlx::query!("UPDATE breach_incidents SET subject_notified_at = $1 WHERE id = $2", notified_at, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(ref summary) = input.resolution_summary {
            sqlx::query!("UPDATE breach_incidents SET resolution_summary = $1 WHERE id = $2", summary, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }
        if let Some(assigned) = input.assigned_to {
            sqlx::query!("UPDATE breach_incidents SET assigned_to = $1 WHERE id = $2", assigned, id)
                .execute(&mut *tx).await.map_err(AppError::Database).gql()?;
        }

        tx.commit().await.map_err(AppError::Database).gql()?;

        let _ = audit(pool, user_id, Some(&claims.name),
            "updated", "breach_incident",
            Some(&id.to_string()), Some(&current.title), None, app_ctx).await;

        Ok(true)
    }

    /// Add a timeline entry to a breach incident (DPO/admin only).
    async fn add_breach_timeline_entry(
        &self,
        ctx: &Context<'_>,
        input: AddBreachTimelineInput,
    ) -> AppResult<BreachTimelineEntry> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // Verify incident exists
        let exists = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM breach_incidents WHERE id = $1)",
            input.incident_id
        )
        .fetch_one(pool).await.map_err(AppError::Database).gql()?
        .unwrap_or(false);

        if !exists {
            return Err(AppError::NotFound("Breach incident not found".into()).extend());
        }

        let row = sqlx::query_as!(
            BreachTimelineRow,
            r#"INSERT INTO breach_incident_timeline
               (incident_id, user_id, user_name, action, details)
               VALUES ($1, $2, $3, $4, $5)
               RETURNING id, incident_id, user_id, user_name, action, details,
                         old_status AS "old_status: _", new_status AS "new_status: _",
                         created_at"#,
            input.incident_id,
            user_id,
            claims.name,
            input.action,
            input.details,
        )
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        Ok(row.into())
    }

    /// Send breach notification emails to affected data subjects.
    ///
    /// Requirements (RA 10173 §20(f)):
    /// - subject_notification_required must be true on the incident
    /// - Incident must be in a reviewed state (not 'detected')
    /// - DPO/admin must explicitly trigger this — never auto-sent
    ///
    /// Sends to patients with email addresses on file. Records the
    /// notification timestamp and adds a timeline entry.
    /// Returns the number of notifications queued.
    async fn send_breach_notification(
        &self,
        ctx: &Context<'_>,
        input: SendBreachNotificationInput,
    ) -> AppResult<i32> {
        let app_ctx = ctx.data_unchecked::<AppContext>();
        app_ctx.require_role("admin").gql()?;
        let pool = ctx.data_unchecked::<PgPool>();
        let claims = app_ctx.require_auth_checked(pool).await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        let user_id = Uuid::parse_str(&claims.sub).ok();

        // 1. Fetch the incident and validate preconditions
        let incident = sqlx::query!(
            r#"SELECT id, title, status::text AS "status!", subject_notification_required,
                      subject_notified_at, discovered_at, npc_reference_number
               FROM breach_incidents WHERE id = $1"#,
            input.incident_id
        )
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .ok_or_else(|| AppError::NotFound("Breach incident not found".into()).extend())?;

        if !incident.subject_notification_required {
            return Err(AppError::BadRequest(
                "Subject notification is not required for this incident.".into()
            ).extend());
        }

        if incident.subject_notified_at.is_some() {
            return Err(AppError::BadRequest(
                "Subjects have already been notified for this incident.".into()
            ).extend());
        }

        // Must not be in initial 'detected' state — requires review
        if incident.status == "detected" {
            return Err(AppError::BadRequest(
                "Incident must be reviewed before sending notifications. \
                 Current status is 'detected' — investigate and contain first.".into()
            ).extend());
        }

        // 2. Get clinic name and config
        let config = ctx.data_unchecked::<std::sync::Arc<crate::config::Config>>();
        let clinic_name = &config.app.name;

        // 3. Build reference number
        let reference_number = incident.npc_reference_number
            .unwrap_or_else(|| format!("BREACH-{}", &incident.id.to_string()[..8].to_uppercase()));

        // 4. Format discovered_at for the email
        let discovered_at_str = incident.discovered_at
            .format("%B %d, %Y at %I:%M %p")
            .to_string();

        // 5. Determine recipients
        let recipients: Vec<(String, String)> = if let Some(ref emails) = input.recipient_emails {
            if emails.is_empty() {
                return Err(AppError::BadRequest("No recipient emails provided.".into()).extend());
            }
            // Fetch names for the provided emails
            sqlx::query!(
                r#"SELECT email, first_name || ' ' || last_name AS "name!"
                   FROM patients
                   WHERE email = ANY($1) AND email IS NOT NULL AND status != 'archived'"#,
                emails
            )
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .into_iter()
            .filter_map(|r| r.email.map(|e| (e, r.name)))
            .collect()
        } else {
            // Notify all patients with email addresses
            sqlx::query!(
                r#"SELECT email, first_name || ' ' || last_name AS "name!"
                   FROM patients
                   WHERE email IS NOT NULL AND email != '' AND status != 'archived'"#
            )
            .fetch_all(pool)
            .await
            .map_err(AppError::Database)
            .gql()?
            .into_iter()
            .filter_map(|r| r.email.map(|e| (e, r.name)))
            .collect()
        };

        if recipients.is_empty() {
            return Err(AppError::BadRequest(
                "No patients with email addresses found to notify.".into()
            ).extend());
        }

        // 6. Audit: notification approved/initiated
        let _ = audit(pool, user_id, Some(&claims.name),
            "breach_reported", "breach_notification",
            Some(&incident.id.to_string()),
            Some(&incident.title),
            Some(&format!("Breach notification approved. Sending to {} recipients.", recipients.len())), app_ctx).await;

        // 7. Get email transport
        let transport_opt = ctx.data_opt::<std::sync::Arc<dyn crate::domains::mailer::EmailTransport>>();
        let transport = transport_opt
            .ok_or_else(|| AppError::Internal(
                "Email transport not configured. Cannot send breach notifications.".into()
            ).extend())?;

        // 8. Send notifications
        let mut sent_count: i32 = 0;
        let mut failed_count: i32 = 0;
        let affected_categories: Vec<String> = input.incident_summary
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();
        // Use the actual affected_categories from the incident
        let actual_categories: Vec<String> = sqlx::query_scalar!(
            "SELECT unnest(affected_data_categories) FROM breach_incidents WHERE id = $1",
            input.incident_id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)
        .gql()?
        .into_iter()
        .filter_map(|c| c)
        .collect();

        let categories_to_use = if actual_categories.is_empty() {
            affected_categories
        } else {
            actual_categories
        };

        for (email, name) in &recipients {
            let job = crate::domains::mailer::EmailJob::breach_notification(
                email.clone(),
                name.clone(),
                clinic_name.clone(),
                input.incident_summary.clone(),
                discovered_at_str.clone(),
                categories_to_use.clone(),
                input.likely_consequences.clone(),
                input.containment_steps.clone(),
                input.recommended_actions.clone(),
                input.dpo_contact.clone(),
                reference_number.clone(),
                incident.id.to_string(),
            );

            match transport.send(&job).await {
                Ok(()) => sent_count += 1,
                Err(err_msg) => {
                    tracing::warn!(
                        incident_id = %incident.id,
                        recipient = %email,
                        error = %err_msg,
                        "Breach notification email failed"
                    );
                    failed_count += 1;
                }
            }
        }

        // 9. Update incident: mark subjects as notified
        let now = Utc::now();
        sqlx::query!(
            "UPDATE breach_incidents SET subject_notified_at = $1 WHERE id = $2",
            now, input.incident_id
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // 10. Add timeline entry
        sqlx::query!(
            r#"INSERT INTO breach_incident_timeline
               (incident_id, user_id, user_name, action, details)
               VALUES ($1, $2, $3, $4, $5)"#,
            input.incident_id,
            user_id,
            claims.name,
            "Subjects notified",
            Some(format!(
                "Breach notification sent to {} recipients ({} failed). Reference: {}",
                sent_count, failed_count, reference_number
            )),
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)
        .gql()?;

        // 11. Audit: notification sent
        let _ = audit(pool, user_id, Some(&claims.name),
            "breach_reported", "breach_notification_sent",
            Some(&incident.id.to_string()),
            Some(&incident.title),
            Some(&format!("Sent: {}, Failed: {}, Reference: {}",
                sent_count, failed_count, reference_number)), app_ctx).await;

        Ok(sent_count)
    }
}
