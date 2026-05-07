/**
 * avatar-thumbnail-generator
 *
 * Single Lambda handling thumbnail generation for both:
 *   - Staff avatars   (PublicAssets bucket, avatars/ prefix)
 *   - Patient avatars  (PatientFiles bucket, patient-avatars/ prefix)
 *
 * Triggered by S3 ObjectCreated events. Generates a center-cropped square
 * thumbnail and writes it alongside the original.
 *
 * Path convention:
 *   Original:   {prefix}/{id}/original/{uuid}.{ext}
 *   Thumbnail:  {prefix}/{id}/thumbnails/{uuid}_128.{ext}
 *
 * Recursive trigger prevention:
 *   1. S3 filter_prefix limits events to avatar prefixes only
 *   2. This code skips any key containing /thumbnails/
 *   3. This code only processes keys containing /original/
 *   4. Thumbnails are written to /thumbnails/ (never triggers /original/ filter)
 *
 * Security:
 *   - Logs bucket name and prefix only, never full key paths (PHI in patient IDs)
 *   - No secrets or credentials in environment variables
 *   - IAM role is scoped to specific prefixes per bucket
 */

import { S3Client, GetObjectCommand, PutObjectCommand } from '@aws-sdk/client-s3';
import sharp from 'sharp';

const s3 = new S3Client({});
const THUMBNAIL_SIZE = parseInt(process.env.THUMBNAIL_SIZE || '128', 10);
const LOG_LEVEL = process.env.LOG_LEVEL || 'info';

function log(level, msg, data = {}) {
  if (level === 'debug' && LOG_LEVEL !== 'debug') return;
  console.log(JSON.stringify({ level, msg, ...data }));
}

/**
 * Derive the thumbnail key from an original key.
 *
 * Input:  avatars/{user_id}/original/{uuid}.jpg
 * Output: avatars/{user_id}/thumbnails/{uuid}_128.jpg
 */
function thumbnailKey(originalKey, size) {
  // Replace /original/ with /thumbnails/
  const thumbPath = originalKey.replace('/original/', '/thumbnails/');

  // Insert size suffix before the extension
  const dotIdx = thumbPath.lastIndexOf('.');
  if (dotIdx === -1) return `${thumbPath}_${size}`;
  return `${thumbPath.slice(0, dotIdx)}_${size}${thumbPath.slice(dotIdx)}`;
}

/**
 * Map file extension to MIME type for the PutObject call.
 */
function contentTypeFromKey(key) {
  const ext = key.split('.').pop()?.toLowerCase();
  switch (ext) {
    case 'jpg':
    case 'jpeg': return 'image/jpeg';
    case 'png':  return 'image/png';
    case 'webp': return 'image/webp';
    default:     return 'application/octet-stream';
  }
}

export async function handler(event) {
  const records = event.Records || [];
  log('info', 'Invoked', { recordCount: records.length });

  for (const record of records) {
    const bucket = record.s3?.bucket?.name;
    const key = decodeURIComponent(record.s3?.object?.key?.replace(/\+/g, ' ') || '');

    if (!bucket || !key) {
      log('warn', 'Skipping record with missing bucket or key');
      continue;
    }

    // ── Guard: skip thumbnails (prevent recursion) ────────────────────────
    if (key.includes('/thumbnails/')) {
      log('debug', 'Skipping thumbnail key');
      continue;
    }

    // ── Guard: only process originals ─────────────────────────────────────
    if (!key.includes('/original/')) {
      log('debug', 'Skipping non-original key');
      continue;
    }

    // Determine prefix for logging (avoid logging full key with patient IDs)
    const prefix = key.startsWith('patient-avatars/') ? 'patient-avatars' : 'avatars';
    log('info', 'Processing', { bucket, prefix });

    try {
      // 1. Download original
      const getResp = await s3.send(new GetObjectCommand({ Bucket: bucket, Key: key }));
      const bodyBytes = await getResp.Body.transformToByteArray();

      // 2. Generate thumbnail — center-cropped square
      const thumbBuffer = await sharp(bodyBytes)
        .resize(THUMBNAIL_SIZE, THUMBNAIL_SIZE, {
          fit: 'cover',
          position: 'centre',
        })
        .toBuffer();

      // 3. Determine output key and content type
      const outKey = thumbnailKey(key, THUMBNAIL_SIZE);
      const contentType = contentTypeFromKey(outKey);

      // 4. Upload thumbnail to the SAME bucket
      await s3.send(new PutObjectCommand({
        Bucket: bucket,
        Key: outKey,
        Body: thumbBuffer,
        ContentType: contentType,
        CacheControl: 'public, max-age=31536000, immutable',
      }));

      log('info', 'Thumbnail created', { prefix, size: THUMBNAIL_SIZE });
    } catch (err) {
      // Log error but don't throw — process remaining records
      log('error', 'Thumbnail generation failed', {
        prefix,
        error: err.message,
      });
    }
  }

  return { statusCode: 200, body: 'OK' };
}
