//! Property-based tests for the auth & staff domain.
//!
//! These tests verify correctness properties P1–P10 from the Auth & Staff
//! design document using proptest. Where possible, actual production functions
//! are called; otherwise pure models mirror the production logic.

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use sha2::{Sha256, Digest};
    use uuid::Uuid;

    // Import actual production functions
    use crate::context::check_role;
    use crate::domains::auth::jwt::{create_token, decode_token, validate_not_revoked, Claims};

    // ── Proptest strategies ──────────────────────────────────────────────

    /// Random UUID v4.
    fn arb_uuid() -> impl Strategy<Value = Uuid> {
        any::<[u8; 16]>().prop_map(|bytes| {
            let mut b = bytes;
            // Set version 4 and variant bits
            b[6] = (b[6] & 0x0f) | 0x40;
            b[8] = (b[8] & 0x3f) | 0x80;
            Uuid::from_bytes(b)
        })
    }

    /// Random name string (1–30 alphanumeric chars).
    fn arb_name() -> impl Strategy<Value = String> {
        "[a-zA-Z][a-zA-Z0-9 ]{0,29}"
    }

    /// Random role from the valid set.
    fn arb_role() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("owner".to_string()),
            Just("admin".to_string()),
            Just("dentist".to_string()),
            Just("staff".to_string()),
        ]
    }

    /// JWT secret — at least 32 chars.
    fn arb_secret() -> impl Strategy<Value = String> {
        "[a-zA-Z0-9]{32,64}"
    }

    /// Expiry in seconds (1 second to 24 hours).
    fn arb_expiry() -> impl Strategy<Value = u64> {
        1u64..86400
    }

    /// Random 32-byte token (like invite tokens).
    fn arb_token_bytes() -> impl Strategy<Value = [u8; 32]> {
        any::<[u8; 32]>()
    }

    // ── Helpers ──────────────────────────────────────────────────────────

    /// Role rank matching production logic in context.rs.
    fn role_rank(role: &str) -> i32 {
        match role {
            "staff" => 0,
            "dentist" => 1,
            "admin" => 2,
            "owner" => 3,
            _ => -1,
        }
    }

    /// Pure model of rate limiting: blocked if attempts >= max.
    fn is_rate_limited(failed_attempts: u32, max_attempts: u32) -> bool {
        failed_attempts >= max_attempts
    }

    /// Pure model of invite token lookup.
    /// Returns Ok if stored_hash is Some and matches provided_hash.
    fn invite_lookup(stored_hash: Option<&str>, provided_hash: &str) -> Result<(), &'static str> {
        match stored_hash {
            None => Err("Invalid or expired invite link."),
            Some(h) if h == provided_hash => Ok(()),
            Some(_) => Err("Invalid or expired invite link."),
        }
    }

    /// Pure model of COALESCE(new_value, existing_value).
    fn coalesce<T: Clone>(new_value: Option<T>, existing_value: T) -> T {
        new_value.unwrap_or(existing_value)
    }

    /// Pure model of activeOnly filter.
    fn filter_active_only(users: &[(Uuid, bool)], active_only: bool) -> Vec<Uuid> {
        users
            .iter()
            .filter(|(_, is_active)| !active_only || *is_active)
            .map(|(id, _)| *id)
            .collect()
    }

    /// Pure model of invited user login block.
    /// Returns Ok if invite_token_hash is None (accepted/non-invited), Err otherwise.
    fn can_login(invite_token_hash: Option<&str>, _password_valid: bool) -> Result<(), &'static str> {
        match invite_token_hash {
            Some(_) => Err("Please accept your invitation first."),
            None => Ok(()),
        }
    }

    // ── P1: JWT round-trip ───────────────────────────────────────────────
    // **Validates: Requirements 11, 12, 13**
    //
    // For any valid (user_id, name, role, secret, expiry),
    // decode_token(create_token(...), secret) returns claims matching the input.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p1_jwt_round_trip(
            user_id in arb_uuid(),
            name in arb_name(),
            role in arb_role(),
            secret in arb_secret(),
            expiry in arb_expiry(),
        ) {
            let token = create_token(user_id, &name, &role, &secret, expiry)
                .expect("create_token should succeed");

            let claims = decode_token(&token, &secret)
                .expect("decode_token should succeed for valid token");

            // sub matches user_id
            prop_assert_eq!(&claims.sub, &user_id.to_string(),
                "sub should match user_id");

            // name matches
            prop_assert_eq!(&claims.name, &name,
                "name should match input");

            // role matches
            prop_assert_eq!(&claims.role, &role,
                "role should match input");

            // exp > iat
            prop_assert!(claims.exp > claims.iat,
                "exp ({}) should be greater than iat ({})", claims.exp, claims.iat);

            // exp - iat == expiry
            prop_assert_eq!(claims.exp - claims.iat, expiry as i64,
                "exp - iat should equal expiry_secs");
        }
    }

    // ── P2: Claim enforcement (wrong secret) ────────────────────────────
    // **Validates: Requirements 11, 12**
    //
    // Any token decoded with a different secret fails.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p2_wrong_secret_fails(
            user_id in arb_uuid(),
            name in arb_name(),
            role in arb_role(),
            secret in arb_secret(),
            wrong_secret in arb_secret(),
            expiry in arb_expiry(),
        ) {
            // Ensure secrets are actually different
            prop_assume!(secret != wrong_secret);

            let token = create_token(user_id, &name, &role, &secret, expiry)
                .expect("create_token should succeed");

            let result = decode_token(&token, &wrong_secret);

            prop_assert!(result.is_err(),
                "Decoding with wrong secret should fail");
        }
    }

    // ── P3: Session invalidation ─────────────────────────────────────────
    // **Validates: Requirements 16, 17**
    //
    // validate_not_revoked behavior based on password_changed_at vs iat.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p3_session_invalidation(
            iat in 1_000_000_000i64..2_000_000_000i64,
            changed_offset in -86400i64..86400i64,
            has_changed_at in any::<bool>(),
        ) {
            let claims = Claims {
                sub: Uuid::new_v4().to_string(),
                name: "Test User".to_string(),
                role: "staff".to_string(),
                iat,
                exp: iat + 86400,
            };

            let password_changed_at = if has_changed_at {
                let ts = iat + changed_offset;
                Some(chrono::DateTime::from_timestamp(ts, 0).unwrap())
            } else {
                None
            };

            let result = validate_not_revoked(&claims, password_changed_at);

            match password_changed_at {
                None => {
                    // No password change → always Ok
                    prop_assert!(result.is_ok(),
                        "Should accept token when password_changed_at is None");
                }
                Some(changed_at) => {
                    if iat < changed_at.timestamp() {
                        // Token issued before password change → Err
                        prop_assert!(result.is_err(),
                            "Should reject token issued before password change: iat={}, changed_at={}",
                            iat, changed_at.timestamp());
                    } else {
                        // Token issued at or after password change → Ok
                        prop_assert!(result.is_ok(),
                            "Should accept token issued at/after password change: iat={}, changed_at={}",
                            iat, changed_at.timestamp());
                    }
                }
            }
        }
    }

    // ── P4: Role hierarchy ───────────────────────────────────────────────
    // **Validates: Requirements 46, 47**
    //
    // check_role(actual, required) = Ok iff rank(actual) >= rank(required).

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p4_role_hierarchy(
            actual_role in arb_role(),
            required_role in arb_role(),
        ) {
            let claims = Claims {
                sub: Uuid::new_v4().to_string(),
                name: "Test".to_string(),
                role: actual_role.clone(),
                iat: 1_700_000_000,
                exp: 1_700_086_400,
            };

            let result = check_role(&claims, &required_role);
            let should_pass = role_rank(&actual_role) >= role_rank(&required_role);

            if should_pass {
                prop_assert!(result.is_ok(),
                    "check_role({}, {}) should pass: rank {} >= {}",
                    actual_role, required_role,
                    role_rank(&actual_role), role_rank(&required_role));
            } else {
                prop_assert!(result.is_err(),
                    "check_role({}, {}) should fail: rank {} < {}",
                    actual_role, required_role,
                    role_rank(&actual_role), role_rank(&required_role));
            }
        }
    }

    // ── P5: Rate limiting (pure model) ───────────────────────────────────
    // **Validates: Requirements 8, 9**
    //
    // N >= max → blocked; N < max → proceeds.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p5_rate_limiting(
            failed_attempts in 0u32..100,
            max_attempts in 1u32..20,
        ) {
            let blocked = is_rate_limited(failed_attempts, max_attempts);

            if failed_attempts >= max_attempts {
                prop_assert!(blocked,
                    "Should be blocked: {} attempts >= {} max",
                    failed_attempts, max_attempts);
            } else {
                prop_assert!(!blocked,
                    "Should proceed: {} attempts < {} max",
                    failed_attempts, max_attempts);
            }
        }
    }

    // ── P6: Invite one-time use (pure model) ─────────────────────────────
    // **Validates: Requirements 34, 35**
    //
    // After acceptance, invite_token_hash is NULL → lookup fails.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p6_invite_one_time_use(
            token_bytes in arb_token_bytes(),
        ) {
            let token_hex = hex::encode(token_bytes);
            let hash = format!("{:x}", Sha256::digest(token_hex.as_bytes()));

            // Before acceptance: stored hash matches → Ok
            let result_before = invite_lookup(Some(&hash), &hash);
            prop_assert!(result_before.is_ok(),
                "Valid token should be accepted before use");

            // After acceptance: hash is cleared to NULL → Err
            let result_after = invite_lookup(None, &hash);
            prop_assert!(result_after.is_err(),
                "Token should be rejected after acceptance (NULL hash)");

            // Wrong hash → Err
            let wrong_hash = format!("{:x}", Sha256::digest(b"wrong_token"));
            let result_wrong = invite_lookup(Some(&hash), &wrong_hash);
            prop_assert!(result_wrong.is_err(),
                "Wrong token hash should be rejected");
        }
    }

    // ── P7: Token hash security ──────────────────────────────────────────
    // **Validates: Requirements 75, 76**
    //
    // SHA-256 is deterministic, hash != input, different inputs → different hashes.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p7_token_hash_deterministic(
            token_bytes in arb_token_bytes(),
        ) {
            let token_hex = hex::encode(token_bytes);
            let hash1 = format!("{:x}", Sha256::digest(token_hex.as_bytes()));
            let hash2 = format!("{:x}", Sha256::digest(token_hex.as_bytes()));

            // Deterministic: same input → same output
            prop_assert_eq!(&hash1, &hash2,
                "SHA-256 should be deterministic");

            // Hash differs from input
            prop_assert_ne!(&hash1, &token_hex,
                "SHA-256 hash should differ from input");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p7_token_hash_collision_resistance(
            token_a in arb_token_bytes(),
            token_b in arb_token_bytes(),
        ) {
            prop_assume!(token_a != token_b);

            let hash_a = format!("{:x}", Sha256::digest(hex::encode(token_a).as_bytes()));
            let hash_b = format!("{:x}", Sha256::digest(hex::encode(token_b).as_bytes()));

            // Different tokens → different hashes (with overwhelming probability)
            prop_assert_ne!(hash_a, hash_b,
                "Different tokens should produce different hashes");
        }
    }

    // ── P8: activeOnly filter (pure model) ───────────────────────────────
    // **Validates: Requirements 55**
    //
    // activeOnly=true results ⊆ activeOnly=false; all results have is_active=true.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p8_active_only_filter(
            users in prop::collection::vec(
                (arb_uuid(), any::<bool>()),
                0..50
            ),
        ) {
            let all_results = filter_active_only(&users, false);
            let active_results = filter_active_only(&users, true);

            // activeOnly=true is a subset of activeOnly=false
            for id in &active_results {
                prop_assert!(all_results.contains(id),
                    "Active-only result {:?} should be in all results", id);
            }

            // All active-only results have is_active=true
            for id in &active_results {
                let user = users.iter().find(|(uid, _)| uid == id).unwrap();
                prop_assert!(user.1,
                    "Active-only result {:?} should have is_active=true", id);
            }

            // activeOnly=false returns all users
            prop_assert_eq!(all_results.len(), users.len(),
                "activeOnly=false should return all users");
        }
    }

    // ── P9: updateStaff idempotence (pure model) ─────────────────────────
    // **Validates: Requirements 58**
    //
    // COALESCE(new_value, existing) applied twice with same new_value → same result.

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p9_update_staff_idempotence(
            existing_spec in "[a-zA-Z]{1,20}",
            existing_phone in "[0-9]{10,11}",
            existing_bio in "[a-zA-Z ]{0,50}",
            new_spec in proptest::option::of("[a-zA-Z]{1,20}"),
            new_phone in proptest::option::of("[0-9]{10,11}"),
            new_bio in proptest::option::of("[a-zA-Z ]{0,50}"),
        ) {
            // First application
            let after_first_spec = coalesce(new_spec.clone(), existing_spec.clone());
            let after_first_phone = coalesce(new_phone.clone(), existing_phone.clone());
            let after_first_bio = coalesce(new_bio.clone(), existing_bio.clone());

            // Second application with same input
            let after_second_spec = coalesce(new_spec.clone(), after_first_spec.clone());
            let after_second_phone = coalesce(new_phone.clone(), after_first_phone.clone());
            let after_second_bio = coalesce(new_bio.clone(), after_first_bio.clone());

            // Idempotent: second application produces same result
            prop_assert_eq!(&after_first_spec, &after_second_spec,
                "Specialization should be idempotent");
            prop_assert_eq!(&after_first_phone, &after_second_phone,
                "Phone should be idempotent");
            prop_assert_eq!(&after_first_bio, &after_second_bio,
                "Bio should be idempotent");
        }
    }

    // ── P10: Invited user login block (pure model) ───────────────────────
    // **Validates: Requirements 2, 81**
    //
    // User with non-NULL invite_token_hash cannot login.
    // User with NULL invite_token_hash can login (if password valid).

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn p10_invited_user_login_block(
            has_invite_hash in any::<bool>(),
            token_bytes in arb_token_bytes(),
        ) {
            let hash = format!("{:x}", Sha256::digest(hex::encode(token_bytes).as_bytes()));
            let invite_token_hash = if has_invite_hash { Some(hash.as_str()) } else { None };

            let result = can_login(invite_token_hash, true);

            if has_invite_hash {
                prop_assert!(result.is_err(),
                    "User with pending invite should be blocked from login");
            } else {
                prop_assert!(result.is_ok(),
                    "User without pending invite should be able to login");
            }
        }
    }
}
