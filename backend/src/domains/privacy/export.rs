//! Data export generation for DPA portability requests.
//!
//! Collects all patient data across domains, serializes to JSON,
//! computes a SHA-256 checksum, uploads to the patient-files S3 bucket,
//! and updates the data_exports record.

use chrono::{Duration, Utc};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::domains::audit::log::audit;
use crate::error::AppError;

/// The complete patient data export payload.
#[derive(Serialize)]
pub struct PatientExportPayload {
    pub export_metadata: ExportMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub medical_history: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dental_history: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dental_chart: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appointments: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treatment_records: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consent_records: Option<Value>,
}

#[derive(Serialize)]
pub struct ExportMetadata {
    pub export_id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub generated_at: String,
    pub format: String,
    pub included_sections: Vec<String>,
    pub generated_by: String,
}

/// Generate the data export: collect data, serialize, upload to S3, update DB.
///
/// Returns the S3 key of the uploaded file.
pub async fn generate_export(
    pool: &PgPool,
    s3_client: &aws_sdk_s3::Client,
    bucket: &str,
    export_id: Uuid,
    actor_id: Option<Uuid>,
    actor_name: &str,
    app_ctx: &crate::context::AppContext,
) -> Result<String, AppError> {
    // 1. Fetch the export record
    let export = sqlx::query!(
        r#"SELECT id, patient_id, format, included_sections, status, request_id
           FROM data_exports WHERE id = $1"#,
        export_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?
    .ok_or_else(|| AppError::NotFound("Data export not found".into()))?;

    if export.status != "pending" {
        return Err(AppError::BadRequest(format!(
            "Export is already '{}'. Only pending exports can be generated.", export.status
        )));
    }

    let patient_id = export.patient_id;
    let sections = export.included_sections;

    // 2. Fetch patient name
    let patient_name = sqlx::query_scalar!(
        "SELECT first_name || ' ' || last_name FROM patients WHERE id = $1",
        patient_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?
    .flatten()
    .unwrap_or_else(|| "Unknown".into());

    // 3. Collect data per section
    let profile = if sections.contains(&"profile".to_string()) {
        Some(collect_profile(pool, patient_id).await?)
    } else {
        None
    };

    let medical_history = if sections.contains(&"medical_history".to_string()) {
        Some(collect_medical_history(pool, patient_id).await?)
    } else {
        None
    };

    let dental_history = if sections.contains(&"dental_history".to_string()) {
        Some(collect_dental_history(pool, patient_id).await?)
    } else {
        None
    };

    let dental_chart = if sections.contains(&"dental_chart".to_string()) {
        Some(collect_dental_chart(pool, patient_id).await?)
    } else {
        None
    };

    let appointments = if sections.contains(&"appointments".to_string()) {
        Some(collect_appointments(pool, patient_id).await?)
    } else {
        None
    };

    let treatment_records = if sections.contains(&"treatment_records".to_string()) {
        Some(collect_treatment_records(pool, patient_id).await?)
    } else {
        None
    };

    let billing = if sections.contains(&"billing".to_string()) {
        Some(collect_billing(pool, patient_id).await?)
    } else {
        None
    };

    let consent_records = if sections.contains(&"consent_records".to_string()) {
        Some(collect_consent_records(pool, patient_id).await?)
    } else {
        None
    };

    // 4. Build the export payload
    let payload = PatientExportPayload {
        export_metadata: ExportMetadata {
            export_id,
            patient_id,
            patient_name: patient_name.clone(),
            generated_at: Utc::now().to_rfc3339(),
            format: export.format.clone(),
            included_sections: sections.clone(),
            generated_by: actor_name.to_string(),
        },
        profile,
        medical_history,
        dental_history,
        dental_chart,
        appointments,
        treatment_records,
        billing,
        consent_records,
    };

    // 5. Serialize to JSON
    let json_bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|e| AppError::Internal(format!("Failed to serialize export: {}", e)))?;

    // 6. Compute SHA-256 checksum
    let checksum = hex::encode(Sha256::digest(&json_bytes));

    // 7. Upload to S3 (patient-files bucket, under data-exports/ prefix)
    let s3_key = format!(
        "data-exports/{}/{}.json",
        patient_id, export_id
    );

    s3_client
        .put_object()
        .bucket(bucket)
        .key(&s3_key)
        .content_type("application/json")
        .server_side_encryption(aws_sdk_s3::types::ServerSideEncryption::Aes256)
        .body(json_bytes.clone().into())
        .send()
        .await
        .map_err(|e| {
            tracing::error!("S3 upload failed for export {}: {:?}", export_id, e);
            AppError::Internal("Failed to upload export file".into())
        })?;

    let file_size = json_bytes.len() as i64;
    let now = Utc::now();
    let expires_at = now + Duration::days(30); // Exports expire after 30 days

    // 8. Update the data_exports record
    sqlx::query!(
        r#"UPDATE data_exports SET
             s3_key = $1,
             status = 'completed',
             file_size_bytes = $2,
             checksum_sha256 = $3,
             generated_by = $4,
             expires_at = $5,
             completed_at = $6
           WHERE id = $7"#,
        s3_key,
        file_size,
        checksum,
        actor_name,
        expires_at,
        now,
        export_id,
    )
    .execute(pool)
    .await
    .map_err(AppError::Database)?;

    // 9. If linked to a DSR, mark it as fulfilled
    if let Some(request_id) = export.request_id {
        sqlx::query!(
            r#"UPDATE data_subject_requests SET
                 status = 'fulfilled',
                 fulfilled_at = $1,
                 fulfilled_by = $2,
                 export_key = $3
               WHERE id = $4 AND status = 'approved'"#,
            now,
            actor_id,
            s3_key,
            request_id,
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)?;

        // Add timeline note
        sqlx::query!(
            r#"INSERT INTO data_subject_request_notes
               (request_id, user_id, user_name, note, old_status, new_status)
               VALUES ($1, $2, $3, $4, 'approved', 'fulfilled')"#,
            request_id,
            actor_id,
            actor_name,
            format!("Data export generated successfully. File: {}, Size: {} bytes, Checksum: {}",
                s3_key, file_size, checksum),
        )
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    }

    // 10. Audit log
    let _ = audit(
        pool, actor_id, Some(actor_name),
        "data_exported", "data_export",
        Some(&export_id.to_string()),
        Some(&patient_name),
        Some(&format!("Sections: {}, Size: {} bytes, SHA-256: {}",
            sections.join(", "), file_size, checksum)),
        app_ctx).await;

    Ok(s3_key)
}

// ── Section collectors ────────────────────────────────────────────────────────

async fn collect_profile(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let row = sqlx::query!(
        r#"SELECT first_name, middle_name, last_name, suffix, nickname,
                  date_of_birth, gender::text, civil_status::text,
                  religion, nationality, address, phone, email,
                  emergency_contact_name, emergency_contact_relationship, emergency_contact_phone,
                  school, company, occupation, office_phone,
                  referred_by_name, referred_by_phone,
                  status::text, created_at, updated_at
           FROM patients WHERE id = $1"#,
        patient_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    match row {
        None => Ok(Value::Null),
        Some(r) => Ok(serde_json::json!({
            "first_name": r.first_name,
            "middle_name": r.middle_name,
            "last_name": r.last_name,
            "suffix": r.suffix,
            "nickname": r.nickname,
            "date_of_birth": r.date_of_birth,
            "gender": r.gender,
            "civil_status": r.civil_status,
            "religion": r.religion,
            "nationality": r.nationality,
            "address": r.address,
            "phone": r.phone,
            "email": r.email,
            "emergency_contact_name": r.emergency_contact_name,
            "emergency_contact_relationship": r.emergency_contact_relationship,
            "emergency_contact_phone": r.emergency_contact_phone,
            "school": r.school,
            "company": r.company,
            "occupation": r.occupation,
            "office_phone": r.office_phone,
            "referred_by_name": r.referred_by_name,
            "referred_by_phone": r.referred_by_phone,
            "status": r.status,
            "created_at": r.created_at,
            "updated_at": r.updated_at,
        })),
    }
}

async fn collect_medical_history(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let row = sqlx::query!(
        r#"SELECT
             physician_name, physician_specialty, physician_address, physician_contact,
             in_good_health, health_condition,
             under_medical_treatment, treatment_condition,
             has_serious_illness, illness_details,
             has_been_hospitalized, hospitalization_details,
             taking_medications, medications_list,
             uses_tobacco, uses_drugs_alcohol,
             allergic_local_anesthetic, allergic_penicillin, allergic_antibiotics,
             allergic_sulfa_drugs, allergic_aspirin, allergic_latex, allergies_other,
             bleeding_time, blood_type, blood_pressure,
             is_pregnant, is_nursing, on_birth_control,
             conditions, conditions_other,
             updated_at
           FROM patient_medical_history WHERE patient_id = $1"#,
        patient_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    match row {
        None => Ok(Value::Null),
        Some(r) => Ok(serde_json::json!({
            "physician_name": r.physician_name,
            "physician_specialty": r.physician_specialty,
            "physician_address": r.physician_address,
            "physician_contact": r.physician_contact,
            "in_good_health": r.in_good_health,
            "health_condition": r.health_condition,
            "under_medical_treatment": r.under_medical_treatment,
            "treatment_condition": r.treatment_condition,
            "has_serious_illness": r.has_serious_illness,
            "illness_details": r.illness_details,
            "has_been_hospitalized": r.has_been_hospitalized,
            "hospitalization_details": r.hospitalization_details,
            "taking_medications": r.taking_medications,
            "medications_list": r.medications_list,
            "uses_tobacco": r.uses_tobacco,
            "uses_drugs_alcohol": r.uses_drugs_alcohol,
            "allergic_local_anesthetic": r.allergic_local_anesthetic,
            "allergic_penicillin": r.allergic_penicillin,
            "allergic_antibiotics": r.allergic_antibiotics,
            "allergic_sulfa_drugs": r.allergic_sulfa_drugs,
            "allergic_aspirin": r.allergic_aspirin,
            "allergic_latex": r.allergic_latex,
            "allergies_other": r.allergies_other,
            "bleeding_time": r.bleeding_time,
            "blood_type": r.blood_type,
            "blood_pressure": r.blood_pressure,
            "is_pregnant": r.is_pregnant,
            "is_nursing": r.is_nursing,
            "on_birth_control": r.on_birth_control,
            "conditions": r.conditions,
            "conditions_other": r.conditions_other,
            "updated_at": r.updated_at,
        })),
    }
}

async fn collect_dental_history(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let row = sqlx::query!(
        r#"SELECT
             previous_dentist, last_visit, consultation_reason,
             toothpaste_brand, brushing_frequency, received_fluorides,
             first_dental_visit, had_bad_experience,
             difficulty_brushing_child, family_member_tooth_decay,
             dental_visit_frequency::text, snacking_frequency::text,
             meals_snacks_consist_of, habits, remarks, updated_at
           FROM patient_dental_history WHERE patient_id = $1"#,
        patient_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    match row {
        None => Ok(Value::Null),
        Some(r) => Ok(serde_json::json!({
            "previous_dentist": r.previous_dentist,
            "last_visit": r.last_visit,
            "consultation_reason": r.consultation_reason,
            "toothpaste_brand": r.toothpaste_brand,
            "brushing_frequency": r.brushing_frequency,
            "received_fluorides": r.received_fluorides,
            "first_dental_visit": r.first_dental_visit,
            "had_bad_experience": r.had_bad_experience,
            "difficulty_brushing_child": r.difficulty_brushing_child,
            "family_member_tooth_decay": r.family_member_tooth_decay,
            "dental_visit_frequency": r.dental_visit_frequency,
            "snacking_frequency": r.snacking_frequency,
            "meals_snacks_consist_of": r.meals_snacks_consist_of,
            "habits": r.habits,
            "remarks": r.remarks,
            "updated_at": r.updated_at,
        })),
    }
}

async fn collect_dental_chart(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let row = sqlx::query!(
        "SELECT chart_data, notes, updated_at FROM patient_dental_chart WHERE patient_id = $1",
        patient_id
    )
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?;

    match row {
        None => Ok(Value::Null),
        Some(r) => Ok(serde_json::json!({
            "chart_data": r.chart_data,
            "notes": r.notes,
            "updated_at": r.updated_at,
        })),
    }
}

async fn collect_appointments(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let rows = sqlx::query!(
        r#"SELECT a.id, a.date, a.start_time, a.duration_minutes,
                  a.status::text, a.notes, a.created_at,
                  t.name AS treatment_name,
                  CONCAT(d.first_name, ' ', d.last_name) AS dentist_name,
                  b.name AS branch_name
           FROM appointments a
           LEFT JOIN treatments t ON t.id = a.treatment_id
           LEFT JOIN users d ON d.id = a.dentist_id
           LEFT JOIN branches b ON b.id = a.branch_id
           WHERE a.patient_id = $1
           ORDER BY a.date DESC, a.start_time"#,
        patient_id
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    let items: Vec<Value> = rows.iter().map(|r| serde_json::json!({
        "id": r.id,
        "date": r.date,
        "start_time": r.start_time.to_string(),
        "duration_minutes": r.duration_minutes,
        "status": r.status,
        "notes": r.notes,
        "treatment_name": r.treatment_name,
        "dentist_name": r.dentist_name,
        "branch_name": r.branch_name,
        "created_at": r.created_at,
    })).collect();

    Ok(Value::Array(items))
}

async fn collect_treatment_records(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let records = sqlx::query!(
        r#"SELECT tr.id, tr.date, tr.procedure_notes, tr.next_appointment_date, tr.created_at
           FROM treatment_records tr
           WHERE tr.patient_id = $1
           ORDER BY tr.date DESC"#,
        patient_id
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    let mut result = Vec::new();
    for rec in &records {
        let lines = sqlx::query!(
            r#"SELECT tooth_numbers, procedure_name, amount_charged_cents, sort_order
               FROM treatment_record_lines WHERE record_id = $1 ORDER BY sort_order"#,
            rec.id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

        let lines_json: Vec<Value> = lines.iter().map(|l| serde_json::json!({
            "tooth_numbers": l.tooth_numbers,
            "procedure_name": l.procedure_name,
            "amount_charged_cents": l.amount_charged_cents,
            "sort_order": l.sort_order,
        })).collect();

        let dentists = sqlx::query!(
            "SELECT dentist_name, role FROM treatment_record_dentists WHERE record_id = $1",
            rec.id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

        let dentists_json: Vec<Value> = dentists.iter().map(|d| serde_json::json!({
            "dentist_name": d.dentist_name,
            "role": d.role,
        })).collect();

        result.push(serde_json::json!({
            "id": rec.id,
            "date": rec.date,
            "procedure_notes": rec.procedure_notes,
            "next_appointment_date": rec.next_appointment_date,
            "created_at": rec.created_at,
            "lines": lines_json,
            "dentists": dentists_json,
        }));
    }

    Ok(Value::Array(result))
}

async fn collect_billing(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let invoices = sqlx::query!(
        r#"SELECT id, invoice_number, subtotal_cents, discount_cents, tax_cents,
                  total_cents, status::text, due_date, paid_at, notes, created_at
           FROM invoices WHERE patient_id = $1 ORDER BY created_at DESC"#,
        patient_id
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    let mut result = Vec::new();
    for inv in &invoices {
        let lines = sqlx::query!(
            r#"SELECT il.quantity, il.unit_price_cents, il.line_total_cents, t.name AS treatment_name
               FROM invoice_lines il
               LEFT JOIN treatments t ON t.id = il.treatment_id
               WHERE il.invoice_id = $1"#,
            inv.id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

        let lines_json: Vec<Value> = lines.iter().map(|l| serde_json::json!({
            "quantity": l.quantity,
            "unit_price_cents": l.unit_price_cents,
            "line_total_cents": l.line_total_cents,
            "treatment_name": l.treatment_name,
        })).collect();

        let payments = sqlx::query!(
            r#"SELECT amount_cents, payment_date, payment_method, notes, created_at
               FROM invoice_payments WHERE invoice_id = $1 ORDER BY payment_date"#,
            inv.id
        )
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

        let payments_json: Vec<Value> = payments.iter().map(|p| serde_json::json!({
            "amount_cents": p.amount_cents,
            "payment_date": p.payment_date,
            "payment_method": p.payment_method,
            "notes": p.notes,
            "created_at": p.created_at,
        })).collect();

        result.push(serde_json::json!({
            "id": inv.id,
            "invoice_number": inv.invoice_number,
            "subtotal_cents": inv.subtotal_cents,
            "discount_cents": inv.discount_cents,
            "tax_cents": inv.tax_cents,
            "total_cents": inv.total_cents,
            "status": inv.status,
            "due_date": inv.due_date,
            "paid_at": inv.paid_at,
            "notes": inv.notes,
            "created_at": inv.created_at,
            "lines": lines_json,
            "payments": payments_json,
        }));
    }

    Ok(Value::Array(result))
}

async fn collect_consent_records(pool: &PgPool, patient_id: Uuid) -> Result<Value, AppError> {
    let signatures = sqlx::query!(
        r#"SELECT template_version, statement_body, initials_text,
                  signer_role, signed_at
           FROM patient_consent_signatures
           WHERE patient_id = $1
           ORDER BY signed_at"#,
        patient_id
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    let sigs_json: Vec<Value> = signatures.iter().map(|s| serde_json::json!({
        "template_version": s.template_version,
        "statement_body": s.statement_body,
        "initials_text": s.initials_text,
        "signer_role": s.signer_role,
        "signed_at": s.signed_at,
    })).collect();

    // Also include data processing consent history
    let consents = sqlx::query!(
        r#"SELECT dpc.status::text, dpc.consent_version, dpc.given_by,
                  dpc.consented_at, pp.name AS purpose_name, pp.code AS purpose_code
           FROM data_processing_consents dpc
           JOIN processing_purposes pp ON pp.id = dpc.purpose_id
           WHERE dpc.patient_id = $1
           ORDER BY dpc.consented_at"#,
        patient_id
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::Database)?;

    let consents_json: Vec<Value> = consents.iter().map(|c| serde_json::json!({
        "status": c.status,
        "consent_version": c.consent_version,
        "given_by": c.given_by,
        "consented_at": c.consented_at,
        "purpose_name": c.purpose_name,
        "purpose_code": c.purpose_code,
    })).collect();

    Ok(serde_json::json!({
        "informed_consent_signatures": sigs_json,
        "data_processing_consents": consents_json,
    }))
}
