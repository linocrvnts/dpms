/**
 * patient-assets-cookie-signer
 *
 * Standalone Lambda that issues CloudFront signed cookies for patient assets.
 * Invoked via API Gateway: POST /auth/patient-assets-cookies
 *
 * Flow:
 *   1. Validate JWT from Authorization header or cookie
 *   2. Load CloudFront private key from SSM Parameter Store (cached)
 *   3. Generate CloudFront custom policy scoped to patient assets
 *   4. Sign policy with RSA-SHA1
 *   5. Return Set-Cookie headers for CloudFront-Policy, CloudFront-Signature,
 *      CloudFront-Key-Pair-Id
 *
 * No VPC, no database, no GraphQL — just JWT + SSM + RSA.
 *
 * Environment variables:
 *   JWT_SECRET                        — HMAC secret for JWT validation (required)
 *   PATIENT_ASSETS_DOMAIN             — CloudFront domain (required)
 *   PATIENT_ASSETS_KEY_PAIR_ID        — CloudFront public key ID (required)
 *   PATIENT_ASSETS_PRIVATE_KEY_PARAM  — SSM parameter path for private key PEM (required)
 *   PATIENT_ASSETS_COOKIE_TTL_SECONDS — Cookie TTL in seconds (default: 900)
 *   PATIENT_ASSETS_COOKIE_DOMAIN      — Cookie Domain attribute (e.g. .gcdentalcare.ph)
 *   CORS_ORIGIN                       — Access-Control-Allow-Origin (default: *)
 *   AUTH_COOKIE_MODE                  — "true" to read JWT from cookie instead of header
 *   AWS_REGION / S3_REGION            — AWS region for SSM client
 *
 * HIPAA:
 *   - Private key is never logged or exposed to the frontend
 *   - Cookie TTL is short (default 15 minutes)
 *   - Policy is scoped to the patient assets domain only
 */

import { SSMClient, GetParameterCommand } from '@aws-sdk/client-ssm';
import { createHmac, createSign } from 'node:crypto';

// ── Configuration ────────────────────────────────────────────────────────────

const {
  JWT_SECRET,
  PATIENT_ASSETS_DOMAIN,
  PATIENT_ASSETS_KEY_PAIR_ID,
  PATIENT_ASSETS_PRIVATE_KEY_PARAM,
  PATIENT_ASSETS_COOKIE_TTL_SECONDS = '900',
  PATIENT_ASSETS_COOKIE_DOMAIN = '',
  CORS_ORIGIN = '*',
  AUTH_COOKIE_MODE = 'false',
  S3_REGION,
  AWS_REGION = 'us-west-2',
} = process.env;

const COOKIE_TTL = parseInt(PATIENT_ASSETS_COOKIE_TTL_SECONDS, 10);
const IS_COOKIE_MODE = AUTH_COOKIE_MODE.toLowerCase() === 'true';
const REGION = S3_REGION || AWS_REGION;

// ── SSM client + private key cache ───────────────────────────────────────────

const ssm = new SSMClient({ region: REGION });
let cachedPrivateKey = null;

async function getPrivateKey() {
  if (cachedPrivateKey) return cachedPrivateKey;

  const resp = await ssm.send(new GetParameterCommand({
    Name: PATIENT_ASSETS_PRIVATE_KEY_PARAM,
    WithDecryption: true,
  }));

  const pem = resp.Parameter?.Value;
  if (!pem) throw new Error('SSM parameter has no value');

  cachedPrivateKey = pem;
  return pem;
}

// ── JWT validation ───────────────────────────────────────────────────────────
// Minimal HS256 JWT validation — no library needed.

function validateJwt(token) {
  const parts = token.split('.');
  if (parts.length !== 3) throw new Error('Invalid JWT format');

  const [headerB64, payloadB64, signatureB64] = parts;

  // Verify signature (HS256)
  const expected = createHmac('sha256', JWT_SECRET)
    .update(`${headerB64}.${payloadB64}`)
    .digest('base64url');

  if (expected !== signatureB64) throw new Error('Invalid JWT signature');

  // Decode and check expiry
  const payload = JSON.parse(Buffer.from(payloadB64, 'base64url').toString());
  const now = Math.floor(Date.now() / 1000);

  if (payload.exp && payload.exp < now) throw new Error('JWT expired');

  return payload;
}

// ── CloudFront cookie signing ────────────────────────────────────────────────

/**
 * CloudFront-safe Base64: + → -, = → _, / → ~
 */
function cfBase64(buffer) {
  return buffer.toString('base64')
    .replace(/\+/g, '-')
    .replace(/=/g, '_')
    .replace(/\//g, '~');
}

function generateSignedCookies(privateKeyPem) {
  const expires = Math.floor(Date.now() / 1000) + COOKIE_TTL;
  const resource = `https://${PATIENT_ASSETS_DOMAIN}/*`;

  const policy = JSON.stringify({
    Statement: [{
      Resource: resource,
      Condition: {
        DateLessThan: { 'AWS:EpochTime': expires },
      },
    }],
  });

  const policyB64 = cfBase64(Buffer.from(policy));

  // RSA-SHA1 signature (CloudFront requirement)
  const signer = createSign('RSA-SHA1');
  signer.update(policy);
  const signatureB64 = cfBase64(signer.sign(privateKeyPem));

  return { policy: policyB64, signature: signatureB64, keyPairId: PATIENT_ASSETS_KEY_PAIR_ID };
}

function formatSetCookieHeaders(cookies) {
  const domainAttr = PATIENT_ASSETS_COOKIE_DOMAIN
    ? `; Domain=${PATIENT_ASSETS_COOKIE_DOMAIN}`
    : '';
  const attrs = `; Path=/${domainAttr}; Max-Age=${COOKIE_TTL}; Secure; HttpOnly; SameSite=None`;

  return [
    `CloudFront-Policy=${cookies.policy}${attrs}`,
    `CloudFront-Signature=${cookies.signature}${attrs}`,
    `CloudFront-Key-Pair-Id=${cookies.keyPairId}${attrs}`,
  ];
}

// ── CORS headers ─────────────────────────────────────────────────────────────

const corsHeaders = {
  'content-type': 'application/json',
  'access-control-allow-origin': CORS_ORIGIN,
  'access-control-allow-headers': 'content-type,authorization',
  'access-control-allow-credentials': 'true',
};

function respond(statusCode, body, extraHeaders = {}) {
  return {
    statusCode,
    headers: { ...corsHeaders, ...extraHeaders },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  };
}

// ── Token extraction ─────────────────────────────────────────────────────────

function extractToken(event) {
  if (IS_COOKIE_MODE) {
    // API Gateway v2: cookies array
    const cookies = event.cookies || [];
    for (const c of cookies) {
      if (c.startsWith('token=')) return c.slice(6);
    }
    // v1 fallback: Cookie header
    const cookieHeader = event.headers?.cookie || event.headers?.Cookie || '';
    for (const part of cookieHeader.split(';')) {
      const trimmed = part.trim();
      if (trimmed.startsWith('token=')) return trimmed.slice(6);
    }
    return null;
  }

  // Header mode: Authorization: Bearer <token>
  const auth = event.headers?.authorization || event.headers?.Authorization || '';
  if (auth.startsWith('Bearer ')) return auth.slice(7);
  return null;
}

// ── Lambda handler ───────────────────────────────────────────────────────────

export async function handler(event) {
  const method = event.requestContext?.http?.method || event.httpMethod || 'POST';
  const path = event.requestContext?.http?.path || event.path || '';

  // Preflight
  if (method === 'OPTIONS') {
    return { statusCode: 204, headers: corsHeaders };
  }

  // Health check
  if (path === '/health') {
    return respond(200, { status: 'ok', mode: 'patient-assets' });
  }

  // Only handle POST /auth/patient-assets-cookies
  if (method !== 'POST' || path !== '/auth/patient-assets-cookies') {
    return respond(404, { message: 'Not found' });
  }

  // 1. Validate JWT
  const token = extractToken(event);
  if (!token) {
    return respond(401, { error: 'Unauthorized' });
  }

  try {
    validateJwt(token);
  } catch (e) {
    console.warn('JWT validation failed:', e.message);
    return respond(401, { error: 'Unauthorized' });
  }

  // 2. Load private key from SSM (cached after first call)
  let privateKey;
  try {
    privateKey = await getPrivateKey();
  } catch (e) {
    console.error('Failed to load signing key from SSM:', e.message);
    return respond(500, { error: 'Failed to generate access cookies' });
  }

  // 3. Generate signed cookies
  try {
    const cookies = generateSignedCookies(privateKey);
    const setCookieHeaders = formatSetCookieHeaders(cookies);

    return {
      statusCode: 200,
      headers: { ...corsHeaders, 'content-type': 'application/json' },
      cookies: setCookieHeaders,
      body: JSON.stringify({
        ok: true,
        domain: PATIENT_ASSETS_DOMAIN,
        expiresIn: COOKIE_TTL,
      }),
    };
  } catch (e) {
    console.error('Failed to generate signed cookies:', e.message);
    return respond(500, { error: 'Failed to generate access cookies' });
  }
}
