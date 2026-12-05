import { describe, expect, test } from 'bun:test';
import { diagnoseError } from '../src/lib/errorHelper';

describe('error diagnosis fallback', () => {
  test('accepts missing and circular error details', () => {
    const circular: { self?: unknown } = {};
    circular.self = circular;
    expect(diagnoseError(undefined).category).toBe('General');
    expect(diagnoseError(circular).category).toBe('General');
  });

  test('uses the actual error rather than a path substring', () => {
    expect(diagnoseError('Could not read Blacklock/photo.jpg').category).toBe('General');
    expect(diagnoseError('FFmpeg not found').category).toBe('FFmpeg');
    expect(diagnoseError('The file is locked (os error 32)').category).toBe('LockedFile');
    expect(diagnoseError('Access is denied (os error 5)').category).toBe('Permission');
  });
});
