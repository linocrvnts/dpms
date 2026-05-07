# Requirements — Auth & Staff

## Goal

Authentication, session management, role-based access control, secure user invitation, and staff profile management for GC Dental System. This is the foundation all other domains depend on.

## Actors / Roles

- **Unauthenticated user** — can call `login`, `acceptInvite`, `forgotPassword`, `resetPassword` (public resolvers)
- **Any authenticated user** — can call `me`, `changePassword`, `updateProfile`, query staff
- **Admin / Owner** — can invite users, resend invites, revoke invites, update staff profiles, list all users, purge audit logs
- **Owner only** — can invite admin/owner-level users

### Public Resolvers (no authentication required)

The following resolvers are explicitly public. All other resolvers require `require_auth_checked(pool)`:

- `login`
- `acceptInvite`
- `forgotPassword`
- `resetPassword`

## User Stories

- As a staff member, I want to log in with email and password so I can access the system
- As an admin, I want to invite new staff by email so they can onboard themselves securely
- As a newly invited user, I want to receive an email with a secure link so I can set my own password
- As a newly invited user, I want to accept my invite and set a password so I can start working
- As an admin, I want to resend an invitation if the original expired or was lost
- As an admin, I want to revoke a pending invitation if it was sent in error
- As any user, I want to change my password and have all other sessions invalidated
- As any user, I want to update my profile (name, email)
- As any user, I want to upload a profile photo so my avatar appears in the sidebar and staff cards
- As an admin, I want to manage staff profiles (specialization, branch, active status)
- As an admin, I want to view all users and purge old audit logs

## Functional Requirements

### Login

1. WHEN `login` is called with valid email + password for an active user whose `invite_token_hash` is NULL (invite accepted or non-invited user), THE SYSTEM SHALL return `AuthPayload { token, user }`
2. WHEN `login` is called with valid credentials but `invite_token_hash` is NOT NULL (invite not yet accepted), THE SYSTEM SHALL return Unauthorized ("Please accept your invitation first.")
3. WHEN `login` is called with invalid credentials, THE SYSTEM SHALL return Unauthorized ("Invalid email or password")
4. WHEN `login` is called, THE SYSTEM SHALL normalize email to lowercase
5. WHEN no user is found, THE SYSTEM SHALL verify against a dummy Argon2id hash (timing-safe)
6. WHEN login succeeds/fails, THE SYSTEM SHALL insert a `login_attempts` row
7. WHEN login succeeds, THE SYSTEM SHALL write an audit log entry (action: "login")

### Rate Limiting

8. WHEN failed attempts for an email within `LOGIN_WINDOW_SECS` (default 900) reach `LOGIN_MAX_ATTEMPTS` (default 5), THE SYSTEM SHALL block login before password verification
9. WHEN a login is blocked by rate limiting, THE SYSTEM SHALL still record the attempt
10. WHEN `acceptInvite` attempts for a token hash exceed 5 within 15 minutes, THE SYSTEM SHALL reject with a generic error

### JWT

11. THE SYSTEM SHALL sign JWTs with HS256; claims: sub (UUID), name, role, iat, exp
12. THE SYSTEM SHALL reject tokens missing `exp` or `sub` (CVE-2026-25537 mitigation)
13. THE SYSTEM SHALL reject expired tokens
14. THE SYSTEM SHALL refuse to start if `JWT_SECRET` < 32 characters
15. THE SYSTEM SHALL default `JWT_EXPIRY_SECS` to 86400

### Session Invalidation

16. WHEN `password_changed_at` is set and `iat < password_changed_at`, THE SYSTEM SHALL reject the token
17. WHEN `password_changed_at` is NULL, THE SYSTEM SHALL accept any valid token
18. ALL protected resolvers SHALL use `require_auth_checked(pool)` which performs async JWT validation including password-change revocation check. Public resolvers (`login`, `acceptInvite`, `forgotPassword`, `resetPassword`) are exempt.

### Invite Flow — Creation

19. WHEN `inviteUser` is called for owner/admin role, THE SYSTEM SHALL require owner
20. WHEN `inviteUser` is called for dentist/staff role, THE SYSTEM SHALL require admin
21. WHEN email already exists, THE SYSTEM SHALL return Conflict
22. WHEN invite succeeds, THE SYSTEM SHALL:
    a. Generate a cryptographically secure random token (32 bytes via `OsRng`, hex-encoded = 64 chars)
    b. Store only the SHA-256 hash of the token in `invite_token_hash`
    c. Set `invite_expires_at = NOW() + INVITE_EXPIRY_SECS` (default 172800 = 48h)
    d. Set `invited_by_user_id` to the invoking admin/owner's UUID
    e. Set `must_change_password = true`
    f. Set a placeholder `password_hash` (random bytes, not a real password — user cannot log in with it)
    g. Create the user in `invited` status (is_active = true, invite_token_hash NOT NULL)
    h. Return the raw token ONCE in the mutation response (for link generation) — never again
23. THE SYSTEM SHALL NOT accept, generate, store, log, or transmit temporary passwords
24. WHEN invite succeeds, THE SYSTEM SHALL audit-log the creation with actor, target user, role, and expiry

### Invite Flow — Email Delivery

25. WHEN invite is created in production, THE SYSTEM SHALL send an invitation email as the primary delivery mechanism. The invite link format: `{FRONTEND_URL}/accept-invite?token={raw_token}`
26. THE SYSTEM SHALL send an invitation email containing:
    a. Inviter's name
    b. Clinic/organization name (from `clinic_settings`)
    c. Role being assigned
    d. Expiration notice (e.g. "This link expires in 48 hours")
    e. The invite link
    f. Support/contact note
27. THE SYSTEM SHALL NOT include any password in the invitation email
28. THE SYSTEM SHALL NOT reveal whether an email address exists when resending invites (generic success response)
29a. WHEN email delivery fails, THE SYSTEM SHALL still create the invite and return the raw token to the admin as a manual fallback
29b. WHEN the admin uses the manual fallback (raw token returned in response), THE SYSTEM SHALL audit-log the event with details indicating manual link sharing was used
29c. Manual invite link sharing (without email) is permitted in development and staging environments. In production, it is only a fallback for email delivery failure.

### Invite Flow — Acceptance

30. WHEN `acceptInvite` is called, THE SYSTEM SHALL require: raw invite token, new password
31. THE SYSTEM SHALL hash the provided raw token with SHA-256 and compare to `invite_token_hash` using constant-time comparison
32. WHEN token is missing, invalid, expired, already used (NULL hash), or user is disabled, THE SYSTEM SHALL return a generic Unauthorized error ("Invalid or expired invite link.")
33. WHEN token is valid, THE SYSTEM SHALL:
    a. Validate password strength: minimum 12 characters, maximum 128 characters. Return user-friendly error messages: "Password must be at least 12 characters." or "Password must not exceed 128 characters."
    b. Hash the new password with Argon2id
    c. Set `password_hash` to the new hash
    d. Clear `invite_token_hash` to NULL (single-use)
    e. Clear `invite_expires_at` to NULL
    f. Set `invite_accepted_at = NOW()`
    g. Set `must_change_password = false`
    h. Set `password_changed_at = NOW()`
    i. Return `AuthPayload { token, user }` (JWT)
34. WHEN invite is accepted, THE SYSTEM SHALL audit-log the acceptance
35. THE SYSTEM SHALL prevent reuse — cleared `invite_token_hash` (NULL) means the token cannot match again

### Invite Flow — Resend

36. WHEN `resendInvite` is called (admin/owner), THE SYSTEM SHALL:
    a. Validate the target user exists and has a non-NULL `invite_token_hash` (pending invite)
    b. Generate a new cryptographically secure random token
    c. Store only the new SHA-256 hash, replacing the old one
    d. Update `invite_expires_at` to a new expiry window
    e. Return the new raw token ONCE for link generation
    f. Send a new invitation email (with manual fallback on email failure)
37. THE SYSTEM SHALL audit-log the resend event
38. THE SYSTEM SHALL NOT reveal whether the user exists or has a pending invite through error messages (generic response)

### Invite Flow — Revocation

39. WHEN `revokeInvite` is called (admin/owner) for a user with a pending invite, THE SYSTEM SHALL:
    a. Clear `invite_token_hash` to NULL
    b. Set `is_active = false`
    c. Audit-log the revocation
40. WHEN `revokeInvite` is called for a user who has already accepted, THE SYSTEM SHALL return BadRequest
41. THE SYSTEM SHALL NOT reveal user existence through error messages

### Password Rules

42. ALL password fields (acceptInvite, changePassword, resetPassword) SHALL enforce:
    a. Minimum length: 12 characters
    b. Maximum length: 128 characters
    c. Error messages must be user-friendly and safe (no internal details):
       - Too short: "Password must be at least 12 characters."
       - Too long: "Password must not exceed 128 characters."

### Password & Profile

43. WHEN `changePassword` is called with incorrect current password, THE SYSTEM SHALL return Unauthorized
44. WHEN `changePassword` succeeds, THE SYSTEM SHALL update hash, set `password_changed_at = NOW()`, audit log it
45. WHEN `updateProfile` is called, THE SYSTEM SHALL use COALESCE semantics; normalize email to lowercase

### Role-Based Access Control

46. THE SYSTEM SHALL enforce hierarchy: staff(0) < dentist(1) < admin(2) < owner(3)
47. `require_role(R)` SHALL permit callers with rank >= rank(R) and reject others with Forbidden
48. `me` query requires any auth; `users` query requires admin

### Resolver Authorization

49. ALL protected GraphQL resolvers SHALL use `require_auth_checked(pool)` (async, includes password-change revocation check). The synchronous `require_auth()` variant SHALL NOT be used for any resolver.
50. Public resolvers (no authentication required) are explicitly: `login`, `acceptInvite`, `forgotPassword`, `resetPassword`. All other resolvers are protected.
51. Any new resolver added to the system SHALL default to protected unless explicitly added to the public list with justification.

### Sensitive Field Exclusion

52. THE SYSTEM SHALL never include `password_hash`, `invite_token_hash`, `invite_expires_at`, or `invited_by_user_id` in GraphQL User type
53. THE SYSTEM SHALL never log raw invite tokens or passwords

### Audit Log Purge

54. WHEN `purgeOldAuditLogs` is called (admin), THE SYSTEM SHALL delete audit_logs older than `audit_retention_days` from clinic_settings and return count

### Staff Queries

55. WHEN `staff(activeOnly)` is queried, THE SYSTEM SHALL default activeOnly=true, order by last_name/first_name
56. WHEN `staffMember(id)` is queried with unknown UUID, THE SYSTEM SHALL return NotFound
57. StaffMember type joins users + staff_profiles + branches (LEFT JOIN); profile fields nullable

### Staff Updates

58. WHEN `updateStaff` is called (admin), THE SYSTEM SHALL upsert staff_profiles with COALESCE, optionally toggle is_active on users, audit log it
59. THE SYSTEM SHALL never hard-delete users; deactivation sets is_active=false
60. Inactive users are treated as not found on login

### User Avatar

> File upload mechanics (presigned URLs, multipart, progress tracking) are handled by the shared upload infrastructure. See `.kiro/specs/shared/s3-upload/`. This section covers the domain rules for avatar management.

61. WHEN `setAvatar` is called with a completed upload key, THE SYSTEM SHALL update the user's avatar reference
62. WHEN `setAvatar` is called for a different user, THE SYSTEM SHALL require admin role
63. WHEN the `me` query, `users` query, or `login` response includes a user, THE SYSTEM SHALL return a public URL for the avatar. Return `null` if no avatar is set.
64. WHEN a user uploads a new avatar, THE SYSTEM SHALL remove the previous avatar file (best-effort)
65. THE SYSTEM SHALL write an audit log entry for avatar changes
66. Allowed file types for avatars: JPEG, PNG, WebP. Maximum file size: 10 MB.

### Frontend

67. Auth store SHALL expose isLoggedIn, login, logout, fetchMe, acceptInvite, updateProfile, updateAvatar; support localStorage + cookie mode
68. Router guard SHALL redirect unauthenticated to sign-in, insufficient role to dashboard; fetchMe once per page load
69. StaffView invite modal SHALL include: first name, last name, email, role, specialization, branch — NO temporary password field
70. StaffView SHALL display card grid (9/page), "Dr." prefix for dentist/owner, invite/edit/deactivate/resend/revoke actions; owner-only admin role option
71. After successful invite, StaffView SHALL show: "Invitation sent. The user will receive an email to set their password."
72. AcceptInviteView SHALL:
    a. Read token from URL query parameter
    b. Show new password + confirm password fields with strength indicator
    c. Validate password requirements client-side (12–128 characters, strength meter)
    d. Call `acceptInvite` mutation
    e. On success: store JWT, redirect to dashboard
    f. Show safe generic error messages for invalid/expired tokens
    g. Show user-friendly password validation errors matching backend rules
73. THE SYSTEM SHALL provide an `AvatarUpload` component with circular preview, click-to-upload, client-side type/size validation, progress overlay, and an `uploaded` event
74. Auth store SHALL include `avatarUrl` in the user object; sidebar SHALL display the avatar image when available, falling back to initials

## Security Requirements

75. THE SYSTEM SHALL use `OsRng` (via `rand` crate) for all cryptographic random generation
76. THE SYSTEM SHALL use SHA-256 for invite token hashing (fast, one-way, sufficient for high-entropy tokens)
77. THE SYSTEM SHALL use constant-time comparison for token hash validation (prevent timing attacks)
78. THE SYSTEM SHALL enforce TLS-only invite links in production (HTTPS URLs)
79. THE SYSTEM SHALL NOT log raw invite tokens in audit logs or application logs
80. THE SYSTEM SHALL NOT expose invite token hashes in any API response
81. THE SYSTEM SHALL ensure invited users cannot access any protected route or data before accepting their invite
82. THE SYSTEM SHALL use database transactions for invite creation, acceptance, resend, and revocation
83. THE SYSTEM SHALL send invitation emails in production as the primary delivery mechanism. Manual link sharing is a fallback only for development/staging or email delivery failure, and must be audit-logged.

## Edge Cases

- Timing-safe login: response time indistinguishable whether user exists or not
- Invite token is one-time use — hash cleared to NULL after acceptance
- Rate limit uses rolling window, not fixed intervals
- Deactivated users retain their data for audit trail integrity
- Invited users (invite_token_hash NOT NULL) cannot log in — must accept invite first
- Resending an invite invalidates the previous token (new hash replaces old)
- Revoking an invite deactivates the user — admin can reactivate and re-invite if needed
- Concurrent accept attempts: first succeeds, subsequent fail (token hash already NULL)
- Password too short (< 12 chars) or too long (> 128 chars) returns user-friendly error, not a generic 400
- Email delivery failure does not block invite creation — admin gets manual fallback with audit trail
