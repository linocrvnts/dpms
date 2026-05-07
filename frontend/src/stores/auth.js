import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import {
  saveToken, clearToken,
  saveUser, loadUser, clearUser,
  isCookieMode,
} from '@/lib/authStorage'
import { gql } from '@/lib/gqlClient'

// ── GraphQL operations ────────────────────────────────────────────────────────

const LOGIN_MUTATION = `
  mutation Login($input: LoginInput!) {
    login(input: $input) {
      token
      user {
        id
        firstName
        lastName
        email
        role
        isActive
        avatarUrl
        avatarThumbnailUrl
        createdAt
      }
    }
  }
`

const ME_QUERY = `
  query {
    me {
      id
      firstName
      lastName
      email
      role
      isActive
      avatarUrl
      avatarThumbnailUrl
      createdAt
    }
  }
`

const UPDATE_PROFILE_MUTATION = `
  mutation UpdateProfile($input: UpdateProfileInput!) {
    updateProfile(input: $input) {
      id
      firstName
      lastName
      email
      role
      avatarUrl
      avatarThumbnailUrl
    }
  }
`

const SET_AVATAR_MUTATION = `
  mutation SetAvatar($input: SetAvatarInput!) {
    setAvatar(input: $input) {
      id
      avatarUrl
      avatarThumbnailUrl
    }
  }
`

const ACCEPT_INVITE_MUTATION = `
  mutation AcceptInvite($token: String!, $newPassword: String!) {
    acceptInvite(token: $token, newPassword: $newPassword) {
      token
      user {
        id firstName lastName email role isActive avatarUrl avatarThumbnailUrl createdAt
      }
    }
  }
`

const FORGOT_PASSWORD_MUTATION = `
  mutation ForgotPassword($input: ForgotPasswordInput!) {
    forgotPassword(input: $input)
  }
`

const RESET_PASSWORD_MUTATION = `
  mutation ResetPassword($input: ResetPasswordInput!) {
    resetPassword(input: $input)
  }
`

const VERIFY_INVITE_TOKEN_QUERY = `
  query VerifyInviteToken($token: String!) {
    verifyInviteToken(token: $token)
  }
`

const VERIFY_RESET_TOKEN_QUERY = `
  query VerifyResetToken($token: String!) {
    verifyResetToken(token: $token)
  }
`

// ── Store ─────────────────────────────────────────────────────────────────────

export const useAuthStore = defineStore('auth', () => {
  // Rehydrate from storage on page load.
  // In cookie mode the token is HttpOnly — only the user profile is restored.
  const user    = ref(loadUser())
  const loading = ref(false)
  const isLoggedIn = computed(() => !!user.value)

  /**
   * Map the raw GraphQL user object to the shape the UI expects.
   */
  function mapUser(raw) {
    const first = raw.firstName ?? ''
    const last  = raw.lastName  ?? ''
    return {
      id:        raw.id,
      firstName: first,
      lastName:  last,
      name:      `${first} ${last}`.trim(),
      email:     raw.email,
      role:      raw.role,
      isActive:  raw.isActive,
      initials:  `${first[0] ?? ''}${last[0] ?? ''}`.toUpperCase(),
      avatarUrl:          raw.avatarUrl ?? null,
      avatarThumbnailUrl: raw.avatarThumbnailUrl ?? null,
      createdAt: raw.createdAt,
    }
  }

  /**
   * Persist token + user after a successful login response.
   */
  function setSession({ token, user: rawUser }) {
    if (!isCookieMode && token) {
      saveToken(token)
    }
    const mapped = mapUser(rawUser)
    user.value = mapped
    saveUser(mapped)
  }

  /**
   * Sign in with email + password.
   * Calls the real GraphQL API. Throws on failure so the caller can
   * display the error message directly.
   */
  async function login(credentials) {
    loading.value = true
    try {
      const data = await gql(LOGIN_MUTATION, {
        input: {
          email:    credentials.email,
          password: credentials.password,
        },
      })
      setSession(data.login)
      return true
    } finally {
      loading.value = false
    }
  }

  /**
   * Refresh the user profile from the API (e.g. after a page reload
   * in cookie mode where we have a valid cookie but no stored profile).
   */
  async function fetchMe() {
    try {
      const data = await gql(ME_QUERY)
      const mapped = mapUser(data.me)
      user.value = mapped
      saveUser(mapped)
    } catch {
      // Token is invalid or expired — clear the session
      logout()
    }
  }

  /**
   * Update the authenticated user's profile fields.
   */
  async function updateProfile(fields) {
    if (!user.value) return

    const input = {}
    if (fields.firstName !== undefined) input.firstName = fields.firstName
    if (fields.lastName  !== undefined) input.lastName  = fields.lastName
    if (fields.email     !== undefined) input.email     = fields.email

    const data = await gql(UPDATE_PROFILE_MUTATION, { input })
    const mapped = mapUser(data.updateProfile)

    // Merge — preserve any local-only fields (initials, etc.)
    // Phone is stored locally until the backend supports it on users
    Object.assign(user.value, mapped)
    if (fields.phone !== undefined) user.value.phone = fields.phone ?? ''
    saveUser(user.value)
  }

  /**
   * Accept an invite by setting a new password.
   * Calls the acceptInvite mutation with the raw token and new password,
   * then stores the JWT and user on success.
   */
  async function acceptInvite(token, newPassword) {
    loading.value = true
    try {
      const data = await gql(ACCEPT_INVITE_MUTATION, { token, newPassword })
      setSession(data.acceptInvite)
      return true
    } finally {
      loading.value = false
    }
  }

  /**
   * Request a password reset email.
   * Always resolves successfully — the backend never reveals whether
   * the email exists (prevents enumeration).
   */
  async function forgotPassword(email) {
    loading.value = true
    try {
      await gql(FORGOT_PASSWORD_MUTATION, { input: { email } })
      return true
    } finally {
      loading.value = false
    }
  }

  /**
   * Reset password using a token from the reset email.
   * Throws on invalid/expired token so the caller can display the error.
   */
  async function resetPassword(token, newPassword) {
    loading.value = true
    try {
      await gql(RESET_PASSWORD_MUTATION, { input: { token, newPassword } })
      return true
    } finally {
      loading.value = false
    }
  }

  /**
   * Verify an invite token is valid and not expired — without consuming it.
   * Returns true if valid, false otherwise.
   */
  async function verifyInviteToken(token) {
    const data = await gql(VERIFY_INVITE_TOKEN_QUERY, { token })
    return data.verifyInviteToken
  }

  /**
   * Verify a password reset token is valid and not expired — without consuming it.
   * Returns true if valid, false otherwise.
   */
  async function verifyResetToken(token) {
    const data = await gql(VERIFY_RESET_TOKEN_QUERY, { token })
    return data.verifyResetToken
  }

  /**
   * Set the user's avatar after a successful upload.
   * Calls setAvatar mutation then refreshes the user profile.
   */
  async function updateAvatar(key) {
    await gql(SET_AVATAR_MUTATION, { input: { key } })
    await fetchMe()
  }

  /**
   * Sign out. In cookie mode also calls the backend to clear the HttpOnly cookie.
   */
  async function logout() {
    if (isCookieMode) {
      try {
        const logoutUrl = import.meta.env.VITE_API_URL
          ? `${import.meta.env.VITE_API_URL}/auth/logout`
          : '/auth/logout'
        await fetch(logoutUrl, {
          method:      'POST',
          credentials: 'include',
        })
      } catch {
        // Best-effort — clear local state regardless
      }
    }
    user.value = null
    clearToken()
    clearUser()
  }

  return {
    user,
    loading,
    isLoggedIn,
    isCookieMode,
    login,
    logout,
    fetchMe,
    updateProfile,
    updateAvatar,
    acceptInvite,
    forgotPassword,
    resetPassword,
    verifyInviteToken,
    verifyResetToken,
    setSession,
  }
})
