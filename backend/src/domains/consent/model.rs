use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── Consent template ──────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct ConsentTemplateRow {
    pub id:         Uuid,
    pub branch_id:  Option<Uuid>,
    pub version:    String,
    pub title:      String,
    pub is_active:  bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(SimpleObject, Debug)]
pub struct ConsentTemplate {
    pub id:         Uuid,
    pub branch_id:  Option<Uuid>,
    pub version:    String,
    pub title:      String,
    pub is_active:  bool,
    pub statements: Vec<ConsentStatement>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ── Consent statement ─────────────────────────────────────────────────────────

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct ConsentStatementRow {
    pub id:                Uuid,
    pub template_id:       Uuid,
    pub sort_order:        i32,
    pub title:             Option<String>,
    pub body:              String,
    pub requires_initials: bool,
    pub is_closing:        bool,
    pub created_at:        DateTime<Utc>,
}

#[derive(SimpleObject, Debug, Clone)]
pub struct ConsentStatement {
    pub id:                Uuid,
    pub template_id:       Uuid,
    pub sort_order:        i32,
    /// Section heading, e.g. "Treatment to be done". Null for closing paragraph.
    pub title:             Option<String>,
    pub body:              String,
    /// True = patient initials required. False = closing paragraph (full signatures).
    pub requires_initials: bool,
    /// True = this is the closing paragraph with full drawn signatures.
    pub is_closing:        bool,
    pub created_at:        DateTime<Utc>,
}

impl From<ConsentStatementRow> for ConsentStatement {
    fn from(r: ConsentStatementRow) -> Self {
        ConsentStatement {
            id:                r.id,
            template_id:       r.template_id,
            sort_order:        r.sort_order,
            title:             r.title,
            body:              r.body,
            requires_initials: r.requires_initials,
            is_closing:        r.is_closing,
            created_at:        r.created_at,
        }
    }
}

// ── Patient consent signature ─────────────────────────────────────────────────
// Immutable — never updated after creation.

#[derive(Debug, FromRow, Serialize, Deserialize)]
pub struct ConsentSignatureRow {
    pub id:                Uuid,
    pub patient_id:        Uuid,
    pub statement_id:      Uuid,
    pub template_id:       Uuid,
    pub template_version:  String,
    pub statement_body:    String,
    /// Short initials text for requires_initials=TRUE statements.
    pub initials_text:     Option<String>,
    /// Base64 data URL for drawn signatures (closing paragraph).
    pub signature_data:    Option<String>,
    /// 'patient' | 'dentist'
    pub signer_role:       String,
    pub signed_at:         DateTime<Utc>,
    pub signed_by_user_id: Option<Uuid>,
}

#[derive(SimpleObject, Debug)]
pub struct ConsentSignature {
    pub id:                Uuid,
    pub patient_id:        Uuid,
    pub statement_id:      Uuid,
    pub template_id:       Uuid,
    pub template_version:  String,
    pub statement_body:    String,
    pub initials_text:     Option<String>,
    pub signature_data:    Option<String>,
    pub signer_role:       String,
    pub signed_at:         DateTime<Utc>,
    pub signed_by_user_id: Option<Uuid>,
}

impl From<ConsentSignatureRow> for ConsentSignature {
    fn from(r: ConsentSignatureRow) -> Self {
        ConsentSignature {
            id:                r.id,
            patient_id:        r.patient_id,
            statement_id:      r.statement_id,
            template_id:       r.template_id,
            template_version:  r.template_version,
            statement_body:    r.statement_body,
            initials_text:     r.initials_text,
            signature_data:    r.signature_data,
            signer_role:       r.signer_role,
            signed_at:         r.signed_at,
            signed_by_user_id: r.signed_by_user_id,
        }
    }
}

// ── Input types ───────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateConsentTemplateStatementInput {
    pub title:             Option<String>,
    pub body:              String,
    pub requires_initials: Option<bool>,
    pub is_closing:        Option<bool>,
}

#[derive(InputObject)]
pub struct CreateConsentTemplateInput {
    pub branch_id:  Option<Uuid>,
    pub version:    String,
    pub title:      Option<String>,
    pub statements: Vec<CreateConsentTemplateStatementInput>,
}

/// One entry per statement — either initials text or a drawn signature.
#[derive(InputObject)]
pub struct SignConsentStatementInput {
    pub statement_id:   Uuid,
    /// Short initials text (for requires_initials=TRUE statements).
    pub initials_text:  Option<String>,
    /// Base64 data URL of drawn signature (for is_closing=TRUE statements).
    pub signature_data: Option<String>,
    /// 'patient' (default) or 'dentist'
    pub signer_role:    Option<String>,
}

#[derive(InputObject)]
pub struct SignConsentInput {
    pub patient_id:  Uuid,
    pub template_id: Uuid,
    pub signatures:  Vec<SignConsentStatementInput>,
}
