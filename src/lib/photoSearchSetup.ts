import { Channel } from '@tauri-apps/api/core';
import { get, writable } from 'svelte/store';
import { safeInvoke } from './tauri';
import type { ExplorerMemory } from './types';

export type SearchProgress =
  | { stage: 'downloading'; completed: number; total: number }
  | { stage: 'indexing'; completed: number; total: number; indexed: number; device?: 'gpu' | 'cpu' | null };

export interface SetupStatus {
  downloaded: number;
  total: number;
  savedIndex: boolean;
  completedIndex: boolean;
  baseReady: boolean;
}

interface Summary {
  indexed: number;
  skipped: number;
  canceled: boolean;
}

interface Setup {
  archiveKey: string;
  id: string;
  phase: 'starting' | 'running' | 'pausing' | 'paused' | 'done' | 'error';
  progress?: SearchProgress;
  summary?: Summary;
  error?: string;
}

interface RunningSetup {
  id: string;
  paused: boolean;
  started: boolean;
  done: Promise<void>;
}

export const photoSearchSetup = writable<Setup | null>(null);
let active: RunningSetup | undefined;

function update(id: string, patch: Partial<Setup>) {
  photoSearchSetup.update(setup => setup?.id === id ? { ...setup, ...patch } : setup);
}

export function pausePhotoSearch(id: string) {
  const task = active;
  if (!task || task.id !== id) return;
  task.paused = true;
  update(id, { phase: 'pausing' });
  if (task.started) {
    void safeInvoke('cancel_photo_search_index', { id }).catch(error => {
      task.paused = false;
      update(id, { phase: 'running', error: String(error) });
    });
  }
}

export function startPhotoSearch(archiveKey: string, memories: ExplorerMemory[], allowGpuDownload = true) {
  const previous = active;
  if (previous) {
    if (get(photoSearchSetup)?.archiveKey === archiveKey) return;
    pausePhotoSearch(previous.id);
  }

  const id = crypto.randomUUID();
  const task: RunningSetup = { id, paused: false, started: false, done: Promise.resolve() };
  active = task;
  photoSearchSetup.set({ archiveKey, id, phase: 'starting' });
  task.done = (async () => {
    try {
      await previous?.done;
      if (task.paused) {
        update(id, { phase: 'paused' });
        return;
      }
      const onProgress = new Channel<SearchProgress>();
      onProgress.onmessage = progress => update(id, { progress });
      task.started = true;
      update(id, { phase: 'running' });
      const summary = await safeInvoke<Summary>('prepare_photo_search', {
        id, archiveKey, onProgress, allowGpuDownload,
        memories: memories.map(({ id, primaryPath, secondaryPath }) => ({ id, primaryPath, secondaryPath })),
      });
      update(id, { phase: summary.canceled ? 'paused' : 'done', summary, error: undefined });
    } catch (error) {
      update(id, { phase: 'error', error: String(error) });
    } finally {
      if (active === task) active = undefined;
    }
  })();
}

export function getPhotoSearchStatus(archiveKey: string) {
  return safeInvoke<SetupStatus>('photo_search_status', { archiveKey });
}
