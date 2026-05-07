# Tasks — Auth & Staff

## Database

- [x] 1. Create `users` table with auth columns (email UNIQUE, password_hash, role, is_active, password_changed_at, must_change_password) — _Req: 1, 16, 47, 54_
- [x] 2. Create `staff_profiles` table with user_id PK/FK, branch_id nullable, specialization, phone, bio, years_experience — _Req: 52_
- [x] 3. Create `login_attempts` table with email, ip_address, succeeded, created_at; index on (email, created_at) — _Req: 6, 8_
- [x] 4. Migrate `invite_token` → `invite_token_hash`: add `invite_token_hash TEXT`, `invite_accepted_at TIMESTAMPTZ`, `invited_by_user_id UUID REFERENCES users(id)`; for existing rows with `invite_token IS NOT NULL` compute SHA-256 and store in `invite_token_hash`; drop `invite_token` column; create unique partial index on `invite_token_hash WHERE invite_token_hash IS NOT NULL`; drop old `idx_users_invite_token` index — _Req: 22, 30, 47_

## JWT & Password Hashing

- [x] 5. Implement `create_token` (HS256, claims: sub/name/role/iat/exp) and `decode_token` (reject missing exp/sub, reject expired) — _Req: 11, 12, 13_
- [x] 6. Enforce JWT_SECRET >= 32 chars at startup; default JWT_EXPIRY_SECS to 86400 — _Req: 14, 15_
- [x] 7. Implement `validate_not_revoked`: reject when iat < password_changed_at; accept when NULL — _Req: 16, 17_
- [x] 8. Implement Argon2id hashing (m=4096, t=3, p=1) with timing-safe dummy hash for missing users — _Req: 5_

## Auth API — Existing (update required)

- [x] 9. Implement `login` mutation: normalize email, verify password, record attempt, audit log, return AuthPayload — _Req: 1, 3, 4, 6, 7_
- [x] 10. Update `login` to reject users with non-NULL `invite_token_hash` (pending invite) — _Req: 2, 81_
- [x] 11. Implement login rate limiting: rolling window count, block at threshold, record blocked attempts — _Req: 8, 9_

## Auth API — Invite Flow (rewrite)

- [x] 12. Rewrite `inviteUser` mutation: remove `temp_password` from `InviteUserInput`; generate 32-byte random token via `OsRng`; store SHA-256 hash in `invite_token_hash`; set placeholder `password_hash` (random bytes); set `invited_by_user_id`; return `InvitePayload { user, inviteLink }` with raw token; send invite email (fallback to manual with audit log on email failure); audit-log with actor and target — _Req: 19, 20, 21, 22, 23, 24, 25, 26, 29a, 29b, 75, 76, 77, 82, 83_
- [x] 13. Rewrite `acceptInvite` mutation: hash provided token with SHA-256; constant-time compare with `invite_token_hash`; validate expiry; validate password (min 12, max 128 chars with user-friendly errors); set Argon2id password hash; clear `invite_token_hash` and `invite_expires_at`; set `invite_accepted_at = NOW()`; set `must_change_password = false`; set `password_changed_at = NOW()`; return `AuthPayload`; audit-log acceptance — _Req: 30, 31, 32, 33, 34, 35, 42, 77, 82_
- [x] 14. Add `resendInvite` mutation: admin/owner only; validate target has pending invite (non-NULL hash); generate new token; store new SHA-256 hash replacing old; update `invite_expires_at`; return new raw token; send invite email (fallback to manual with audit log); audit-log resend — _Req: 36, 37, 38, 82, 83_
- [x] 15. Add `revokeInvite` mutation: admin/owner only; validate target has pending invite; clear `invite_token_hash`; set `is_active = false`; audit-log revocation; return generic success for non-existent users — _Req: 39, 40, 41, 82_
- [x] 16. Add rate limiting for `acceptInvite`: track attempts per token hash in `login_attempts` table; block after 5 failures within 15 minutes — _Req: 10_

## Auth API — Password Validation

- [x] 16a. Add shared `validate_password` function: min 12 chars, max 128 chars; returns user-friendly error messages ("Password must be at least 12 characters." / "Password must not exceed 128 characters."); use in `acceptInvite`, `changePassword`, and `resetPassword` — _Req: 42_
- [x] 16b. Update `changePassword` to use `validate_password` — _Req: 42, 44_

## Auth API — Resolver Authorization Migration

- [x] 16c. Audit all existing resolvers: replace every `require_auth()` call with `require_auth_checked(pool)` across all domain modules — _Req: 49, 50_
- [x] 16d. Add compile-time or review-time check: document the public resolver list (`login`, `acceptInvite`, `forgotPassword`, `resetPassword`) in a constant or comment in `schema.rs` — _Req: 50, 51_

## Auth API — Existing (no changes needed)

- [x] 17. Implement `changePassword` mutation: verify current, update hash, set password_changed_at, audit log — _Req: 41, 42_
- [x] 18. Implement `updateProfile` mutation: COALESCE semantics, normalize email — _Req: 43_
- [x] 19. Implement `me` query (any auth), `users` query (admin), User type excluding sensitive fields — _Req: 46, 47_
- [x] 20. Implement `purgeOldAuditLogs` mutation: admin, read retention from clinic_settings, delete old rows — _Req: 49_
- [x] 21. Implement `require_auth`, `require_auth_checked`, `require_role`, `require_owner` with role hierarchy — _Req: 44, 45, 18_

## Auth Model Updates

- [x] 22. Update `UserRow` in `auth/model.rs`: replace `invite_token: Option<String>` with `invite_token_hash: Option<String>`; add `invite_accepted_at: Option<DateTime<Utc>>` and `invited_by_user_id: Option<Uuid>` — _Req: 22, 47_
- [x] 23. Update `InviteUserInput`: remove `temp_password` field — _Req: 23_
- [x] 24. Add `InvitePayload` type: `user: User`, `invite_link: String` — _Req: 22h_
- [x] 25. Update `User` GraphQL type: ensure `invite_token_hash`, `invite_expires_at`, `invited_by_user_id` are NOT exposed — _Req: 47_
- [x] 26. Update all `SELECT` queries on `users` table across `auth/query.rs`, `auth/mutation.rs`, `staff/query.rs` to use `invite_token_hash` instead of `invite_token` — _Req: 22_

## Staff API

- [x] 27. Implement `staff(activeOnly)` query: default true, LEFT JOIN staff_profiles + branches, order by last_name — _Req: 50, 52_
- [x] 28. Implement `staffMember(id)` query: NotFound on miss — _Req: 51_
- [x] 29. Implement `updateStaff` mutation: admin, upsert staff_profiles with COALESCE, toggle is_active, audit log — _Req: 53, 54_

## Frontend — Auth

- [x] 30. Implement auth store: login/logout/fetchMe/updateProfile, isLoggedIn, localStorage + cookie mode, user mapping — _Req: 62_
- [x] 31. Add `acceptInvite` action to auth store: call `acceptInvite` mutation with token + password; store JWT and user on success — _Req: 62_
- [x] 32. Implement router guard: requiresAuth redirect, minRole redirect, fetchMe once per page load — _Req: 63_

## Frontend — AcceptInviteView (rewrite)

- [x] 33. Rewrite `AcceptInviteView`: read `token` from `route.query.token`; remove hardcoded email; remove first/last name fields (already set by admin); show password + confirm password + strength indicator + terms checkbox; validate password client-side (12–128 chars with user-friendly messages); call `acceptInvite` mutation; on success store JWT via auth store and redirect to dashboard; on error show generic "Invalid or expired invite link" message; show "Request a new invite" link on error — _Req: 42, 72_

## Frontend — StaffView Invite Modal (update)

- [x] 34. Remove temporary password field from invite modal — _Req: 23, 64_
- [x] 35. Update `saveInvite` to use new `InviteUserInput` (no `tempPassword`); on success show "Invitation sent. The user will receive an email to set their password." — _Req: 64, 66_
- [x] 36. Add "Resend Invite" action to staff cards for users with pending invites; calls `resendInvite` mutation — _Req: 65_
- [x] 37. Add "Revoke Invite" action to staff cards for users with pending invites; calls `revokeInvite` mutation with confirmation dialog — _Req: 65_

## Frontend — StaffView (existing, no changes)

- [x] 38. StaffView card grid (9/page), Dr. prefix, edit/deactivate modals, owner-only admin option — _Req: 65_

## Avatar

- [x] 39. Add `avatar_key TEXT` column to `users` table in the migration file — _Req: 56_
- [x] 40. Add `avatar_key` to `UserRow`; add `avatar_url: Option<String>` to `User` type; compute public URL in queries — _Req: 58_
- [x] 41. Update all `SELECT` queries on `users` to include `avatar_key` — _Req: 58_
- [x] 42. Create `AvatarUpload` component — _Req: 68_
- [x] 43. Update auth store: add `avatarUrl` to user mapping, add `updateAvatar(key)` action — _Req: 69_
- [x] 44. Update `AppSidebar.vue` to use `auth.user?.avatarUrl` — _Req: 69_

## Security & Validation

- [x] 45. Verify password_hash and invite fields absent from all GraphQL response types — _Req: 47_
- [x] 46. Verify no DELETE on users table; all deactivation via is_active=false — _Req: 54, 55_
- [x] 47. Verify raw invite tokens are never logged in audit entries or application logs — _Req: 48, 74_
- [x] 48. Verify constant-time comparison is used for token hash validation — _Req: 72_
- [x] 49. Add `FRONTEND_URL` to Config for invite link generation — _Req: 25, 73_

## Email Integration

- [x] 50. Add email sending capability (SES or SMTP) to backend Config — _Req: 25, 26, 83_
- [x] 51. Create invite email template with: inviter name, clinic name, role, expiry notice, invite link, support note — _Req: 26_
- [x] 52. Send invite email on `inviteUser` and `resendInvite`; on failure, fall back to returning raw token to admin and audit-log the manual fallback — _Req: 25, 29a, 29b, 29c, 36f, 83_
- [x] 53. Handle email delivery failure gracefully (invite still created; admin gets manual fallback; fallback is audit-logged) — _Req: 29a, 29b, 83_

## Tests

- [x] 54. Update `test_invite_user_success`: remove `tempPassword` from input; verify `invite_token_hash` is stored (not raw token); verify raw token is returned in response — _Req: 22_
- [x] 55. Update `test_invite_user_requires_admin` and `test_invite_admin_requires_owner`: remove `tempPassword` from input — _Req: 19, 20_
- [x] 56. Update `test_invite_duplicate_email_returns_conflict`: remove `tempPassword` from input — _Req: 21_
- [x] 57. Update `test_accept_invite_success`: use SHA-256 hash lookup instead of raw token; verify `invite_token_hash` is NULL after accept; verify `invite_accepted_at` is set — _Req: 32, 33, 34_
- [x] 58. Add test: `test_accept_invite_expired_token` — create invite, manually expire it, attempt accept → generic Unauthorized — _Req: 31_
- [x] 59. Add test: `test_accept_invite_reused_token` — accept once, attempt again → generic Unauthorized — _Req: 34_
- [x] 60. Add test: `test_accept_invite_invalid_token` — random token → generic Unauthorized — _Req: 31_
- [x] 61. Add test: `test_accept_invite_disabled_user` — deactivate invited user, attempt accept → generic Unauthorized — _Req: 31_
- [x] 62. Add test: `test_login_blocked_for_invited_user` — create invite, attempt login with placeholder password → Unauthorized with "accept invitation" message — _Req: 2_
- [x] 63. Add test: `test_resend_invite_success` — resend for pending invite → new hash stored, old hash gone — _Req: 35_
- [x] 64. Add test: `test_resend_invite_requires_admin` — staff cannot resend — _Req: 35_
- [x] 65. Add test: `test_revoke_invite_success` — revoke pending invite → hash cleared, user deactivated — _Req: 38_
- [x] 66. Add test: `test_revoke_accepted_invite_fails` — revoke already-accepted → BadRequest — _Req: 39_
- [x] 67. Add test: `test_invite_token_not_in_user_type` — verify GraphQL User type does not contain invite_token_hash — _Req: 47_

## Property-Based Tests

- [x] 68. Write PBT: JWT round-trip (P1), claim enforcement (P2), session invalidation (P3), role hierarchy (P4), rate limiting (P5), invite one-time use (P6), token hash security (P7), activeOnly filter (P8), updateStaff idempotence (P9), invited user login block (P10)

## Notes

- Tasks 1–3, 5–9, 11, 17–21, 27–30, 32, 38, 45–46 are complete (retrospective)
- Tasks 4, 10, 12–16d, 22–26, 31, 33–37, 39–44, 47–68 are pending
- Task 4 (migration) should be done first as all backend changes depend on the new schema
- Tasks 12–16 (backend invite mutations) should be done before frontend tasks 31, 33–37
- Task 16a (password validation) should be done before tasks 13 and 16b
- Task 16c (resolver authorization migration) is a cross-cutting change — do after invite flow is stable
- Tasks 50–53 (email integration) should be done early — email is the primary delivery mechanism in production

### Resolved Decisions

1. **Email delivery**: Production must send actual invitation emails. Manual link sharing is a dev/staging convenience and a production fallback for email failure. Manual fallback is audit-logged.
2. **Password length**: 12–128 characters. User-friendly error messages. Applied to acceptInvite, changePassword, and resetPassword.
3. **Resolver authorization**: All protected resolvers use `require_auth_checked(pool)`. Public resolvers are explicitly listed: `login`, `acceptInvite`, `forgotPassword`, `resetPassword`.
