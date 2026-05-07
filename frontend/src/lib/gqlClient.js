/**
 * gqlClient.js
 *
 * Minimal GraphQL client built on fetch.
 * No extra dependencies — uses VITE_API_URL and authStorage for headers.
 *
 * Usage:
 *   import { gql } from '@/lib/gqlClient'
 *
 *   const { data, error } = await gql(LOGIN_MUTATION, { input: { email, password } })
 */

import { authHeaders, isCookieMode } from '@/lib/authStorage'
import { log } from '@/lib/logger'

const API_URL = import.meta.env.VITE_API_URL
  ? `${import.meta.env.VITE_API_URL}/graphql`
  : '/graphql'   // relative — proxied by Vite in dev, same-origin in prod

/**
 * Execute a GraphQL operation.
 *
 * @param {string} query      - GraphQL query or mutation string
 * @param {object} variables  - Variables object (optional)
 * @returns {{ data: object|null, errors: array|null }}
 */
export async function gql(query, variables = {}) {
  const res = await fetch(API_URL, {
    method:      'POST',
    credentials: isCookieMode ? 'include' : 'same-origin', // send cookies in cookie mode
    headers: {
      'Content-Type': 'application/json',
      ...authHeaders(),   // Authorization: Bearer <token> in local mode; empty in cookie mode
    },
    body: JSON.stringify({ query, variables }),
  })

  if (!res.ok) {
    throw new Error(`HTTP ${res.status}: ${res.statusText}`)
  }

  const json = await res.json()

  // GraphQL errors are in json.errors — surface them as a thrown Error
  // so callers can catch them the same way as network errors.
  if (json.errors?.length) {
    const first = json.errors[0]
    const code  = first.extensions?.code ?? 'GRAPHQL_ERROR'
    const err   = new Error(first.message)
    err.code    = code
    err.errors  = json.errors

    // Extract operation name for structured logging
    const opMatch = query.match(/(?:query|mutation)\s+(\w+)/)
    const opName  = opMatch?.[1] ?? 'anonymous'
    log('error', 'gql.error', { operation: opName, code, message: first.message })

    throw err
  }

  return json.data
}
