import type { PhotoEdits, PhotoInspection } from './types';

export function isOrientationCandidate(photo?: PhotoInspection): boolean {
  return !!photo && !photo.error && (photo.width > photo.height || photo.exifOrientation !== 1 || !!photo.content?.candidate);
}

export function rotationLabel(rotation: number): string {
  return rotation === 90 ? '90° clockwise' : rotation === 270 ? '90° counter-clockwise' : `${rotation}°`;
}

// Two upside-down predictions merit a separate visual check, even if
// the model passed each individual verification.
export function pairedHalfTurn(a?: PhotoInspection, b?: PhotoInspection) {
  return !!a?.content?.candidate && a.content.rotation === 180 &&
    !!b?.content?.candidate && b.content.rotation === 180;
}

/** All rotations are absolute relative to EXIF-normalized source pixels. Never
 * add the EXIF turn again, or infer a camera's turn from the other camera. */
export function buildOrientationSuggestion(primary?: PhotoInspection, secondary?: PhotoInspection): PhotoEdits | null {
  if (!primary || primary.error || secondary?.error || primary.contentError || secondary?.contentError) return null;
  const uncertainTurn = (photo?: PhotoInspection) => photo?.content?.candidate && !photo.content.confident;
  if (pairedHalfTurn(primary, secondary) || uncertainTurn(primary) || uncertainTurn(secondary)) return null;
  const primaryRotation = primary.content?.confident ? primary.content.rotation : 0;
  const secondaryRotation = secondary?.content?.confident ? secondary.content.rotation : 0;
  const [width, height] = primaryRotation % 180 ? [primary.height, primary.width] : [primary.width, primary.height];
  if (!primaryRotation && !secondaryRotation && width <= height && primary.exifOrientation === 1 && (!secondary || secondary.exifOrientation === 1)) return null;
  return { primaryRotation, secondaryRotation, frame: width > height ? 'landscape' : 'auto' };
}

/** Confidence applies to rotation predictions, never to a photo being wide. */
export function matchesOrientationConfidence(photo: PhotoInspection | undefined, level: string): boolean {
  if (level === 'all') return true;
  if (!photo || photo.error || photo.contentError) return false;
  const prediction = photo.content;
  if (level === 'layout') return !prediction?.candidate && (photo.width > photo.height || photo.exifOrientation !== 1);
  if (level === 'uncertain') return !!prediction?.candidate && !prediction.confident;
  return !!prediction?.candidate && prediction.rotation !== 0 && prediction.confident &&
    prediction.score >= (level === 'verified' ? 0.9 : Number(level) / 100);
}

/** Manual review may preview uncertain candidates. Batch application continues
 * to use buildOrientationSuggestion and requires verified camera predictions. */
export function buildOrientationReviewSuggestion(primary?: PhotoInspection, secondary?: PhotoInspection): PhotoEdits | null {
  const verified = buildOrientationSuggestion(primary, secondary);
  if (verified) return verified;
  if (!primary || primary.error || secondary?.error || primary.contentError || secondary?.contentError) return null;
  if (!primary.content?.candidate && !secondary?.content?.candidate) return null;
  const primaryRotation = primary.content?.candidate ? primary.content.rotation : 0;
  const secondaryRotation = secondary?.content?.candidate ? secondary.content.rotation : 0;
  const [width, height] = primaryRotation % 180 ? [primary.height, primary.width] : [primary.width, primary.height];
  return { primaryRotation, secondaryRotation, frame: width > height ? 'landscape' : 'auto' };
}
