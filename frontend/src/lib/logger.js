/**
 * logger.js
 *
 * Lightweight structured logging for the frontend.
 * Outputs JSON-style entries to the console with level filtering.
 *
 * In development: all levels (debug+) are emitted.
 * In production: only info+ are emitted.
 *
 * Usage:
 *   import { log } from '@/lib/logger'
 *   log('info', 'patient.created', { patientId: '...', sections: ['MH', 'DH'] })
 *
 * Design decisions:
 * - No external dependencies — uses console methods only.
 * - Structured data is passed as a plain object, not interpolated into strings.
 *   This keeps entries machine-parseable for future log shipping.
 * - Sensitive PHI (names, DOB, phone) should NOT be passed in data.
 *   Use resource IDs only.
 * - The module is stateless — no singletons, no configuration objects.
 */

const LOG_LEVELS = { debug: 0, info: 1, warn: 2, error: 3 }
const MIN_LEVEL  = import.meta.env.PROD ? 'info' : 'debug'

/**
 * Emit a structured log entry.
 *
 * @param {'debug'|'info'|'warn'|'error'} level
 * @param {string} event - Dot-separated event name, e.g. 'patient.save.complete'
 * @param {Object} [data] - Contextual data (no PHI)
 */
export function log(level, event, data = {}) {
  if (LOG_LEVELS[level] < LOG_LEVELS[MIN_LEVEL]) return

  const entry = {
    ts: new Date().toISOString(),
    level,
    event,
    ...data,
  }

  const method = level === 'debug' ? 'log' : level
  console[method](`[${level.toUpperCase()}] ${event}`, entry)
}
