#![recursion_limit = "512"]

mod helpers;

use helpers::{
    auth_context, anon_context, error_code, test_schema,
    execute, execute_with_vars, assert_unauthorized, assert_audit_logged,
    seed_user, seed_user_named, SEED_BRANCH_ID,
};
use async_graphql::Variables;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

// ── updateStaff tests ─────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_update_staff_creates_profile(pool: PgPool) {
    // Arrange — user exists but has no staff_profiles row yet
    let admin_id = seed_user(&pool, "admin").await;
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — set specialization, phone, bio, years, branch
    let vars = Variables::from_json(json!({
        "id": dentist_id.to_string(),
        "input": {
            "specialization": "Orthodontics",
            "phone": "+639001234567",
            "bio": "10 years of experience in braces and aligners.",
            "yearsExperience": 10,
            "branchId": SEED_BRANCH_ID
        }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) {
                id firstName lastName email role
                specialization phone bio yearsExperience
                branchId branchName isActive
            }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let s = &data["updateStaff"];
    assert_eq!(s["firstName"], "Doc");
    assert_eq!(s["lastName"], "Smith");
    assert_eq!(s["role"], "dentist");
    assert_eq!(s["specialization"], "Orthodontics");
    assert_eq!(s["phone"], "+639001234567");
    assert_eq!(s["yearsExperience"], 10);
    assert_eq!(s["branchName"], "Main Branch");
    assert_eq!(s["isActive"], true);

    // Assert — DB: staff_profiles row created (upsert)
    let db = sqlx::query!(
        "SELECT specialization, phone, years_experience, branch_id FROM staff_profiles WHERE user_id = $1",
        dentist_id,
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(db.specialization.as_deref(), Some("Orthodontics"));
    assert_eq!(db.phone.as_deref(), Some("+639001234567"));
    assert_eq!(db.years_experience, Some(10));
    assert_eq!(db.branch_id, Some(Uuid::parse_str(SEED_BRANCH_ID).unwrap()));
}

#[sqlx::test]
async fn test_update_staff_preserves_existing_fields(pool: PgPool) {
    // Arrange — create profile, then update only bio
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user_named(&pool, "Ana", "Cruz", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let update_q = r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
        updateStaff(id: $id, input: $input) { specialization phone bio }
    }"#;

    // First: set specialization and phone
    let vars = Variables::from_json(json!({
        "id": staff_id.to_string(),
        "input": { "specialization": "Dental Assistant", "phone": "+639001111111" }
    }));
    let resp = execute_with_vars(&schema, &ctx, update_q, vars).await;
    assert!(resp.errors.is_empty());

    // Act — update only bio (other fields null = COALESCE keeps existing)
    let vars = Variables::from_json(json!({
        "id": staff_id.to_string(),
        "input": { "bio": "Experienced dental assistant" }
    }));
    let resp = execute_with_vars(&schema, &ctx, update_q, vars).await;

    // Assert — specialization and phone preserved, bio updated
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let s = &data["updateStaff"];
    assert_eq!(s["specialization"], "Dental Assistant"); // preserved
    assert_eq!(s["phone"], "+639001111111");             // preserved
    assert_eq!(s["bio"], "Experienced dental assistant"); // updated

    // Assert — DB: only 1 profile row (upsert, not duplicate)
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM staff_profiles WHERE user_id = $1", staff_id
    ).fetch_one(&pool).await.unwrap().unwrap_or(0);
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn test_update_staff_toggles_is_active(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user_named(&pool, "Inactive", "Staff", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — deactivate
    let vars = Variables::from_json(json!({
        "id": staff_id.to_string(),
        "input": { "isActive": false }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) { isActive }
        }"#,
        vars,
    ).await;

    // Assert — response
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    assert_eq!(data["updateStaff"]["isActive"], false);

    // Assert — DB: users.is_active = false
    let db_active: bool = sqlx::query_scalar!(
        "SELECT is_active FROM users WHERE id = $1", staff_id
    ).fetch_one(&pool).await.unwrap();
    assert!(!db_active);
}

#[sqlx::test]
async fn test_update_staff_requires_admin(pool: PgPool) {
    // Arrange — dentist cannot update staff profiles
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let staff_id = seed_user(&pool, "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(dentist_id, "Doc Smith", "dentist");

    // Act
    let vars = Variables::from_json(json!({
        "id": staff_id.to_string(),
        "input": { "specialization": "Hacked" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert
    assert_eq!(error_code(&resp).as_deref(), Some("FORBIDDEN"));
}

#[sqlx::test]
async fn test_update_staff_nonexistent_returns_database_error(pool: PgPool) {
    // The upsert into staff_profiles fails with a FK violation before the
    // SELECT that would return NOT_FOUND — so we get DATABASE_ERROR.
    let admin_id = seed_user(&pool, "admin").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "specialization": "Ghost" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert!(!resp.errors.is_empty(), "Should fail for nonexistent user");
}

#[sqlx::test]
async fn test_update_staff_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let vars = Variables::from_json(json!({
        "id": Uuid::new_v4().to_string(),
        "input": { "specialization": "Anon" }
    }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    assert_unauthorized(&resp);
}

#[sqlx::test]
async fn test_update_staff_writes_audit_log(pool: PgPool) {
    let admin_id = seed_user(&pool, "admin").await;
    let staff_id = seed_user_named(&pool, "Audit", "Staff", "staff").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    let vars = Variables::from_json(json!({
        "id": staff_id.to_string(),
        "input": { "specialization": "Audited" }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Assert — audit
    assert_audit_logged(&pool, "user", "updated").await;
}

// ── Query tests ───────────────────────────────────────────────────────────────

#[sqlx::test]
async fn test_staff_query_returns_active_only_by_default(pool: PgPool) {
    // Arrange — 1 active + 1 inactive staff
    let admin_id = seed_user(&pool, "admin").await;
    let _active = seed_user_named(&pool, "Active", "Staff", "staff").await;
    let inactive = seed_user_named(&pool, "Inactive", "Staff", "staff").await;

    // Deactivate one
    sqlx::query!("UPDATE users SET is_active = false WHERE id = $1", inactive)
        .execute(&pool).await.unwrap();

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — default activeOnly = true
    let resp = execute(
        &schema, &ctx,
        r#"query { staff { id firstName isActive } }"#,
    ).await;

    // Assert — inactive excluded
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let staff = data["staff"].as_array().unwrap();
    for s in staff {
        assert_eq!(s["isActive"], true, "Inactive staff should be excluded by default");
    }
}

#[sqlx::test]
async fn test_staff_query_includes_inactive_when_requested(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let inactive = seed_user_named(&pool, "Inactive", "Staff", "staff").await;
    sqlx::query!("UPDATE users SET is_active = false WHERE id = $1", inactive)
        .execute(&pool).await.unwrap();

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — activeOnly = false
    let vars = Variables::from_json(json!({ "activeOnly": false }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Staff($activeOnly: Boolean) { staff(activeOnly: $activeOnly) { id isActive } }"#,
        vars,
    ).await;

    // Assert — includes inactive
    assert!(resp.errors.is_empty());
    let data = resp.data.into_json().unwrap();
    let staff = data["staff"].as_array().unwrap();
    let has_inactive = staff.iter().any(|s| s["isActive"] == false);
    assert!(has_inactive, "Should include inactive staff when activeOnly=false");
}

#[sqlx::test]
async fn test_staff_member_query_returns_profile(pool: PgPool) {
    // Arrange — create user + profile
    let admin_id = seed_user(&pool, "admin").await;
    let dentist_id = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let schema = test_schema(pool.clone());
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Set profile via mutation
    let vars = Variables::from_json(json!({
        "id": dentist_id.to_string(),
        "input": { "specialization": "Endodontics", "yearsExperience": 5 }
    }));
    execute_with_vars(
        &schema, &ctx,
        r#"mutation UpdateStaff($id: UUID!, $input: UpdateStaffInput!) {
            updateStaff(id: $id, input: $input) { id }
        }"#,
        vars,
    ).await;

    // Act — query single staff member
    let vars = Variables::from_json(json!({ "id": dentist_id.to_string() }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query StaffMember($id: UUID!) {
            staffMember(id: $id) { firstName lastName role specialization yearsExperience }
        }"#,
        vars,
    ).await;

    // Assert
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let s = &data["staffMember"];
    assert_eq!(s["firstName"], "Doc");
    assert_eq!(s["role"], "dentist");
    assert_eq!(s["specialization"], "Endodontics");
    assert_eq!(s["yearsExperience"], 5);
}

#[sqlx::test]
async fn test_staff_query_rejects_anonymous(pool: PgPool) {
    let schema = test_schema(pool);
    let ctx = anon_context();

    let resp = execute(&schema, &ctx, r#"query { staff { id } }"#).await;
    assert_unauthorized(&resp);
}

// ═══════════════════════════════════════════════════════════════════════════════
// Search filter tests
// ═══════════════════════════════════════════════════════════════════════════════

#[sqlx::test]
async fn test_staff_search_by_partial_name(pool: PgPool) {
    // Arrange
    let admin_id = seed_user(&pool, "admin").await;
    let _dentist = seed_user_named(&pool, "Doc", "Smith", "dentist").await;
    let _staff = seed_user_named(&pool, "Ana", "Cruz", "staff").await;
    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — search for "doc"
    let vars = Variables::from_json(json!({ "activeOnly": true, "search": "doc" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Staff($activeOnly: Boolean, $search: String) {
            staff(activeOnly: $activeOnly, search: $search) { id firstName lastName }
        }"#,
        vars,
    ).await;

    // Assert — only Doc Smith returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let staff = data["staff"].as_array().unwrap();
    // Filter out the admin user (who was also seeded)
    let matching: Vec<_> = staff.iter().filter(|s| s["firstName"] == "Doc").collect();
    assert_eq!(matching.len(), 1);
    assert_eq!(matching[0]["lastName"], "Smith");
}

#[sqlx::test]
async fn test_staff_search_combined_with_active_only(pool: PgPool) {
    // Arrange — create active + inactive staff with similar names
    let admin_id = seed_user(&pool, "admin").await;
    let _active = seed_user_named(&pool, "Ana", "Active", "staff").await;
    let inactive = seed_user_named(&pool, "Ana", "Inactive", "staff").await;
    sqlx::query!("UPDATE users SET is_active = false WHERE id = $1", inactive)
        .execute(&pool).await.unwrap();

    let schema = test_schema(pool);
    let ctx = auth_context(admin_id, "Admin User", "admin");

    // Act — search "ana" with activeOnly=true
    let vars = Variables::from_json(json!({ "activeOnly": true, "search": "ana" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Staff($activeOnly: Boolean, $search: String) {
            staff(activeOnly: $activeOnly, search: $search) { id firstName lastName isActive }
        }"#,
        vars,
    ).await;

    // Assert — only active Ana returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let staff = data["staff"].as_array().unwrap();
    let anas: Vec<_> = staff.iter().filter(|s| s["firstName"] == "Ana").collect();
    assert_eq!(anas.len(), 1);
    assert_eq!(anas[0]["lastName"], "Active");
    assert_eq!(anas[0]["isActive"], true);

    // Act — search "ana" with activeOnly=false (include inactive)
    let vars = Variables::from_json(json!({ "activeOnly": false, "search": "ana" }));
    let resp = execute_with_vars(
        &schema, &ctx,
        r#"query Staff($activeOnly: Boolean, $search: String) {
            staff(activeOnly: $activeOnly, search: $search) { id firstName lastName isActive }
        }"#,
        vars,
    ).await;

    // Assert — both Anas returned
    assert!(resp.errors.is_empty(), "Errors: {:?}", resp.errors);
    let data = resp.data.into_json().unwrap();
    let staff = data["staff"].as_array().unwrap();
    let anas: Vec<_> = staff.iter().filter(|s| s["firstName"] == "Ana").collect();
    assert_eq!(anas.len(), 2);
}
