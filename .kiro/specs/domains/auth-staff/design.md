# Design — Auth & Staff

## Overview

JWT-based authentication, Argon2id password hashing, 4-level role hierarchy, secure token-only invite flow with hashed tokens, login rate limiting, and staff profile management. Backend is Rust (async-graphql + sqlx). Frontend is Vue 3 + Pinia.

## Scope

**In scope:** Login, JWT issuance/validation/revocation, secure invite flow (create/accept/resend/revoke), password change, profile update, role-based access control, staff CRUD, user avatar, audit logging for auth events, frontend auth store + router guards + staff management UI + accept invite page.

**Out of scope:** Patient PHI access, appointments, billing, other domains, file upload infrastructure (see `.kiro/specs/shared/s3-upload/`), email delivery infrastructure (SMTP/SES configuration).

## Architecture

- Backend: two domain modules
  - `auth/` — `AuthQuery`, `AuthMutation`, `jwt.rs` (token create/decode/revoke)
  - `staff/` — `StaffQuery`, `StaffMutation`
- Shared: `context.rs` (`AppContext` with `require_auth`, `require_role`, `require_owner`)
- Frontend: `stores/auth.js` (Pinia), `router/index.js` (guards), `views/auth/` (SignIn, AcceptInvite), `views/StaffView.vue`

## Data Model

### `users` — changes from current schema

| Column | Type | Status | Notes |
|---|---|---|---|
| id | UUID PK | existing | gen_random_uuid() |
| email | TEXT UNIQUE | existing | stored lowercase |
| password_hash | TEXT | existing | Argon2id PHC string; placeholder random bytes for invited users |
| role | TEXT | existing | staff / dentist / admin / owner |
| is_active | BOOLEAN | existing | soft delete only |
| password_changed_at | TIMESTAMPTZ? | existing | set on every password change; JWT revocation anchor |
| invite_token | TEXT? | **REMOVE** | replaced by invite_token_hash |
| invite_token_hash | TEXT? | **NEW** | SHA-256 hex digest of the raw token; UNIQUE partial index on non-NULL |
| invite_expires_at | TIMESTAMPTZ? | existing | NOW() + INVITE_EXPIRY_SECS |
| invite_accepted_at | TIMESTAMPTZ? | **NEW** | set when invite is accepted |
| invited_by_user_id | UUID? FK→users | **NEW** | who created the invite |
| must_change_password | BOOLEAN | existing | true until invite accepted |
| avatar_key | TEXT? | existing | opaque key referencing the stored avatar file |

### Token security model

```
Admin creates invite:
  raw_token = hex(OsRng::gen::<[u8; 32]>())     # 64-char hex string, 256-bit entropy
  token_hash = SHA-256(raw_token)                 # stored in DB
  invite_link = {FRONTEND_URL}/accept-invite?token={raw_token}

User accepts invite:
  provided_hash = SHA-256(provided_token)
  compare(provided_hash, stored_hash)             # constant-time
  if match → activate user, clear hash
```

- Raw token appears only in: (1) the mutation response to the admin, (2) the invite email link, (3) the user's browser URL
- Database never stores the raw token — only the hash
- Even if the database is compromised, active invite tokens cannot be recovered

### `staff_profiles`
| Column | Type | Notes |
|---|---|---|
| user_id | UUID PK FK→users | |
| branch_id | UUID FK→branches? | nullable — floats across branches |
| specialization, phone, bio | TEXT? | |
| years_experience | INT? | |

### `login_attempts`
| Column | Type | Notes |
|---|---|---|
| email | TEXT | indexed with created_at for rolling window |
| succeeded | BOOLEAN | |
| created_at | TIMESTAMPTZ | |

## API Design

### Auth
| Operation | Auth | Behavior |
|---|---|---|
| `login(input)` | None | Rate-limited, timing-safe, rejects invited users, returns AuthPayload |
| `inviteUser(input)` | owner (admin/owner roles) or admin (dentist/staff roles) | Creates user with hashed invite token; returns raw token once |
| `acceptInvite(token, newPassword)` | None | Validates hashed token, rate-limited, one-time use, returns AuthPayload |
| `resendInvite(userId)` | admin/owner | Regenerates token, replaces hash, returns new raw token |
| `revokeInvite(userId)` | admin/owner | Clears hash, deactivates user |
| `changePassword(input)` | Any | Invalidates all sessions via password_changed_at |
| `updateProfile(input)` | Any | COALESCE semantics |
| `me` | Any | Returns User for caller |
| `users` | admin | Lists all users |
| `purgeOldAuditLogs` | admin | Deletes old audit_logs, returns count |

### Staff
| Operation | Auth | Behavior |
|---|---|---|
| `staff(activeOnly)` | Any | Defaults true, ordered by last_name |
| `staffMember(id)` | Any | NotFound on miss |
| `updateStaff(id, input)` | admin | Upserts staff_profiles, toggles is_active |

### Avatar
| Operation | Auth | Behavior |
|---|---|---|
| `setAvatar(input)` | Any (own) / admin (other) | Updates avatar_key on users, removes previous file best-effort, audit logged |

### Key Types

```graphql
type User {
  id: UUID!
  firstName: String!
  lastName: String!
  email: String!
  role: String!
  isActive: Boolean!
  createdAt: DateTime!
  mustChangePassword: Boolean!
  avatarUrl: String
  # NEVER exposed: passwordHash, inviteTokenHash, inviteExpiresAt, invitedByUserId
}

type InvitePayload {
  user: User!
  inviteLink: String!    # full URL with raw token — shown once to admin
}

type AuthPayload {
  token: String!
  user: User!
}

input InviteUserInput {
  firstName: String!
  lastName: String!
  email: String!
  role: String!
  # NO tempPassword field
}
```

### Invite flow sequence

```
1. Admin → inviteUser(input) → Backend
   Backend: generate raw_token, store SHA-256(raw_token), create user
   Backend → Admin: InvitePayload { user, inviteLink }
   Backend → Email service: send invite email with link

2. Invited user clicks link → /accept-invite?token={raw_token}
   Frontend: read token from URL, show password form

3. User → acceptInvite(token, newPassword) → Backend
   Backend: SHA-256(token), constant-time compare with stored hash
   Backend: set password, clear hash, activate
   Backend → User: AuthPayload { jwt, user }
   Frontend: store JWT, redirect to dashboard
```

## Validation Rules

- Email normalized to lowercase on all operations
- JWT secret minimum 32 chars enforced at startup
- Invite token rejected if hash is NULL (used), expired, or doesn't match
- Duplicate email returns Conflict on invite
- Role must be one of: owner, admin, dentist, staff
- Inactive users treated as not found on login
- Invited users (invite_token_hash NOT NULL) cannot log in
- Password minimum 12 characters, maximum 128 characters
- Password validation returns user-friendly messages: "Password must be at least 12 characters." / "Password must not exceed 128 characters."
- No DELETE on users table — soft delete only

## Permissions / Authorization

All protected resolvers use `require_auth_checked(pool)` (async, includes password-change revocation check). The synchronous `require_auth()` is deprecated and SHALL NOT be used.

**Public resolvers** (no authentication required):
- `login`
- `acceptInvite`
- `forgotPassword`
- `resetPassword`

**All other resolvers are protected.** Role-specific permissions:

| Role | Can do |
|---|---|
| Any auth | me, changePassword, updateProfile, setAvatar (own), staff queries |
| admin+ | inviteUser (dentist/staff), resendInvite, revokeInvite, updateStaff, setAvatar (other user), users, purgeOldAuditLogs |
| owner | inviteUser (admin/owner) |

## Error Handling

| Error | Trigger |
|---|---|
| Unauthorized | Bad credentials, expired/revoked JWT, expired/used/invalid invite token, invited user trying to login |
| Forbidden | Insufficient role |
| Conflict | Duplicate email on invite |
| BadRequest | Invalid role value, revoking already-accepted invite |
| NotFound | Staff member UUID not found |

Generic error messages for invite operations to prevent user enumeration:
- Invalid token → "Invalid or expired invite link."
- Expired token → "Invalid or expired invite link."
- Already used → "Invalid or expired invite link."
- Resend for non-existent user → generic success (no error)

## Migration Plan

The schema change from `invite_token` (raw) to `invite_token_hash` (hashed) requires a migration:

1. Add new columns: `invite_token_hash`, `invite_accepted_at`, `invited_by_user_id`
2. For any existing rows with `invite_token IS NOT NULL`: compute SHA-256 hash and store in `invite_token_hash`
3. Drop `invite_token` column
4. Create unique partial index on `invite_token_hash WHERE invite_token_hash IS NOT NULL`
5. Drop old unique index on `invite_token`

Since this is a single-migration-file project (`./migrate.sh` drops and recreates), the migration is applied by updating the schema file directly.

## Testing Strategy

- Login success/failure paths, rate limiting threshold
- Login blocked for invited users (pending invite)
- Invite create → token hash stored, raw token returned
- Invite accept → hash cleared, user activated, JWT returned
- Invite accept with wrong token → generic error
- Invite accept with expired token → generic error
- Invite accept reuse (already accepted) → generic error
- Resend invite → new hash replaces old, new raw token returned
- Revoke invite → hash cleared, user deactivated
- Revoke already-accepted invite → BadRequest
- Password change → session invalidation
- Role hierarchy: all (actual, required) combinations
- Sensitive field exclusion from User type (including invite_token_hash)
- Staff activeOnly filter, updateStaff idempotence
- Avatar: setAvatar updates avatarUrl; setAvatar for other user requires admin

### Correctness Properties

- **P1: JWT round-trip** — decode(create(id, name, role, secret, expiry), secret) returns matching claims with exp > iat
- **P2: Claim enforcement** — tokens missing exp or sub → decode error
- **P3: Session invalidation** — iat < password_changed_at → Err; iat >= → Ok; None → Ok
- **P4: Role hierarchy** — check_role(actual, required) = Ok iff rank(actual) >= rank(required)
- **P5: Rate limiting** — N >= max → blocked; N < max → proceeds
- **P6: Invite one-time use** — accepted token (NULL hash) → Unauthorized on retry
- **P7: Token hash security** — raw token never stored; SHA-256(raw) matches stored hash
- **P8: activeOnly filter** — activeOnly:true results ⊆ activeOnly:false; all have isActive=true
- **P9: updateStaff idempotence** — same non-null input twice → same result
- **P10: Invited user login block** — user with non-NULL invite_token_hash cannot login

## Risks / Tradeoffs

- Email delivery depends on external service (SES/SMTP) — invite creation succeeds even if email fails; admin can resend or use manual fallback (audit-logged)
- SHA-256 for token hashing (not Argon2id) — appropriate because tokens have 256-bit entropy; Argon2id's slow hashing is unnecessary and would add latency to accept_invite
- Password max length (128 chars) prevents Argon2id DoS from extremely long inputs while being generous enough for any reasonable password or passphrase
- All resolvers use `require_auth_checked(pool)` (async with DB round-trip) — slight latency increase vs the old synchronous `require_auth()`, but eliminates the risk of stale sessions accessing data after password change
