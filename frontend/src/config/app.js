/**
 * Centralized application name configuration.
 *
 * All display-name references should import from here instead of
 * hardcoding strings or reading `import.meta.env` directly.
 *
 * Environment variables (set in .env files):
 *   VITE_APP_NAME       — full application name  (default: "GC Dental System")
 *   VITE_APP_SHORT_NAME — compact name for sidebar / tabs (defaults to VITE_APP_NAME)
 */

export const APP_NAME = import.meta.env.VITE_APP_NAME || 'GC Dental System'
export const APP_SHORT_NAME = import.meta.env.VITE_APP_SHORT_NAME || APP_NAME
