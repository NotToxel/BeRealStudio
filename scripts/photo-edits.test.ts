import { afterEach, beforeEach, describe, expect, test } from 'bun:test';
import { get } from 'svelte/store';
import { activePhotoArchive, applyBatchPhotoEdits, defaultPhotoEdits, getPhotoEdits, getSavedPhotoEdit, savePhotoEdit, savedPhotoEdits, undoBatchPhotoEdits } from '../src/lib/photoEdits';

const turn = { ...defaultPhotoEdits, primaryRotation: 90 };
beforeEach(() => { savedPhotoEdits.set({}); activePhotoArchive.set('archive-a.zip'); });
afterEach(() => { savedPhotoEdits.set({}); activePhotoArchive.set(''); });

describe('batch photo adjustments', () => {
  test('existing manual and Keep as-is decisions survive stale batch input', () => {
    savePhotoEdit('manual.jpg', { ...turn, primaryRotation: 180 });
    savePhotoEdit('keep.jpg', defaultPhotoEdits, 'keep');
    const undo = applyBatchPhotoEdits(['manual.jpg', 'keep.jpg', 'new.jpg'].map(path => ({ path, edits: turn })));
    expect(undo.changes).toHaveLength(1);
    expect(getPhotoEdits('manual.jpg').primaryRotation).toBe(180);
    expect(getSavedPhotoEdit('keep.jpg')?.status).toBe('keep');
    expect(getPhotoEdits('new.jpg').primaryRotation).toBe(90);
  });

  test('undo removes only its own records and preserves later edits and other archives', () => {
    const undo = applyBatchPhotoEdits(['first.jpg', 'second.jpg'].map(path => ({ path, edits: turn })));
    savePhotoEdit('second.jpg', { ...turn, secondaryRotation: 270 });
    savePhotoEdit('third.jpg', { ...turn, primaryRotation: 180 });
    savePhotoEdit('first.jpg', { ...turn, secondaryRotation: 180 }, 'adjusted', 'archive-b.zip');
    expect(undoBatchPhotoEdits(undo)).toBe(1);
    expect(getSavedPhotoEdit('first.jpg')).toBeUndefined();
    expect(getPhotoEdits('second.jpg').secondaryRotation).toBe(270);
    expect(getPhotoEdits('third.jpg').primaryRotation).toBe(180);
    expect(getPhotoEdits('first.jpg', 'archive-b.zip').secondaryRotation).toBe(180);
    expect(undoBatchPhotoEdits(undo)).toBe(0);
  });

  test('an identical later manual Save remains authoritative', () => {
    const undo = applyBatchPhotoEdits([{ path: 'photo.jpg', edits: turn }]);
    savePhotoEdit('photo.jpg', turn);
    expect(undoBatchPhotoEdits(undo)).toBe(0);
    expect(getSavedPhotoEdit('photo.jpg')).toBeDefined();
  });

  test('batch persistence uses one store update, deduplicates media, and snapshots input', () => {
    let notifications = 0;
    const unsubscribe = savedPhotoEdits.subscribe(() => notifications++);
    const mutable = { ...turn };
    const undo = applyBatchPhotoEdits([{ path: 'folder/photo.jpg', edits: mutable }, { path: 'folder/photo.jpg', edits: mutable }, { path: 'another.jpg', edits: mutable }]);
    expect(notifications).toBe(2); // initial subscription + one atomic batch
    expect(undo.changes).toHaveLength(2);
    mutable.primaryRotation = 270;
    expect(getPhotoEdits('photo.jpg').primaryRotation).toBe(90);
    unsubscribe();
  });

  test('undo still targets the original archive after switching archives', () => {
    const undo = applyBatchPhotoEdits([{ path: 'photo.jpg', edits: turn }]);
    activePhotoArchive.set('archive-b.zip');
    savePhotoEdit('photo.jpg', defaultPhotoEdits, 'keep');
    expect(undoBatchPhotoEdits(undo)).toBe(1);
    expect(getSavedPhotoEdit('photo.jpg')?.status).toBe('keep');
    expect(getSavedPhotoEdit('photo.jpg', 'archive-a.zip')).toBeUndefined();
    expect(Object.keys(get(savedPhotoEdits))).toHaveLength(1);
  });
});
