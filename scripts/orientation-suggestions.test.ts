import { describe, expect, test } from 'bun:test';
import { buildOrientationSuggestion, buildOrientationReviewSuggestion, matchesOrientationConfidence, isOrientationCandidate } from '../src/lib/orientationSuggestions';
import type { PhotoInspection } from '../src/lib/types';

const photo = (rotation = 0, confident = true, width = 300, height = 400): PhotoInspection => ({
  path: 'camera.jpg', width, height, exifOrientation: 1,
  content: { rotation, confident, score: confident ? 0.99 : 0.70, candidate: rotation !== 0, modelVersion: 'test' },
});

describe('content-based orientation suggestions', () => {
  test('finds upside-down content inside a portrait-shaped file', () => {
    const upsideDown = photo(180);
    expect(isOrientationCandidate(upsideDown)).toBe(true);
    expect(buildOrientationSuggestion(upsideDown)?.primaryRotation).toBe(180);
  });

  test('reserves paired half turns for visual review even at high scores', () => {
    expect(buildOrientationSuggestion(photo(180), photo(180))).toBeNull();
    expect(buildOrientationReviewSuggestion(photo(180), photo(180))?.secondaryRotation).toBe(180);
  });

  test('keeps primary and secondary recommendations independent', () => {
    expect(buildOrientationSuggestion(photo(0), photo(270))).toEqual({ primaryRotation: 0, secondaryRotation: 270, frame: 'auto' });
    expect(buildOrientationSuggestion(photo(90), photo(180))).toEqual({ primaryRotation: 90, secondaryRotation: 180, frame: 'landscape' });
  });

  test('chooses the frame after the suggested primary rotation', () => {
    expect(buildOrientationSuggestion(photo(90, true, 400, 300))?.frame).toBe('auto');
    expect(buildOrientationSuggestion(photo(90, true, 300, 400))?.frame).toBe('landscape');
  });

  test('uncertain rotations are review candidates but never bulk suggestions', () => {
    const uncertain = photo(90, false);
    expect(isOrientationCandidate(uncertain)).toBe(true);
    expect(buildOrientationSuggestion(uncertain)).toBeNull();
    expect(buildOrientationSuggestion(photo(180), uncertain)).toBeNull();
  });

  test('does not turn upright content or add the EXIF correction again', () => {
    expect(isOrientationCandidate(photo())).toBe(false);
    expect(buildOrientationSuggestion(photo())).toBeNull();
    expect(buildOrientationSuggestion({ ...photo(), exifOrientation: 3 })).toEqual({ primaryRotation: 0, secondaryRotation: 0, frame: 'auto' });
  });

  test('wide upright photos get a layout suggestion without a rotation', () => {
    expect(buildOrientationSuggestion(photo(0, true, 400, 300))).toEqual({ primaryRotation: 0, secondaryRotation: 0, frame: 'landscape' });
  });

  test('failed content inference cannot silently become a rotation suggestion', () => {
    expect(buildOrientationSuggestion({ ...photo(180), contentError: 'Model failed' })).toBeNull();
    expect(buildOrientationSuggestion(photo(), { ...photo(90), error: 'Missing image' })).toBeNull();
  });
});

describe('confidence filtering and manual review', () => {
  test('a high score cannot override failed rotation verification', () => {
    const unverified = photo(90, false); unverified.content!.score = 0.999;
    expect(matchesOrientationConfidence(unverified, '99')).toBe(false);
    expect(matchesOrientationConfidence(unverified, 'verified')).toBe(false);
    expect(matchesOrientationConfidence(unverified, 'uncertain')).toBe(true);
  });
  test('score thresholds apply only to verified rotation predictions', () => {
    const verified = photo(90); verified.content!.score = 0.96;
    expect(matchesOrientationConfidence(verified, '95')).toBe(true);
    expect(matchesOrientationConfidence(verified, '99')).toBe(false);
    expect(matchesOrientationConfidence(photo(0), 'verified')).toBe(false);
    expect(matchesOrientationConfidence(photo(0, true, 400, 300), 'layout')).toBe(true);
    expect(matchesOrientationConfidence(undefined, 'verified')).toBe(false);
  });
  test('manual review can preview an uncertain turn without enabling batch apply', () => {
    const uncertain = photo(90, false);
    expect(buildOrientationReviewSuggestion(uncertain)?.primaryRotation).toBe(90);
    expect(buildOrientationSuggestion(uncertain)).toBeNull();
    expect(buildOrientationReviewSuggestion(photo(0), uncertain)?.secondaryRotation).toBe(90);
    expect(buildOrientationReviewSuggestion({ ...uncertain, contentError: 'failed' })).toBeNull();
  });
});
