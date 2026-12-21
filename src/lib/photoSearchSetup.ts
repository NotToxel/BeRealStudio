import { Channel } from '@tauri-apps/api/core';
import { get, writable } from 'svelte/store';
import { safeInvoke } from './tauri';
import type { ExplorerData } from './types';
import { searchSuggestions, type SuggestionSeed } from './searchSuggestions';

export type SearchProgress =
  | { stage: 'downloading'; completed: number; total: number }
  | { stage: 'indexing'; cached: number; uncachedDone: number; uncachedTotal: number; freshBatches: number; completed: number; total: number; indexed: number; device?: 'gpu' | 'cpu' | null };

export interface SetupStatus {
  downloaded: number;
  total: number;
  savedIndex: boolean;
  completedIndex: boolean;
  baseReady: boolean;
}

interface Summary {
  suggestions: string[];
  indexed: number;
  skipped: number;
  canceled: boolean;
}

interface Setup {
  archiveKey: string;
  id: string;
  phase: 'starting' | 'running' | 'pausing' | 'paused' | 'done' | 'error';
  metadataReady?: boolean;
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

export function startPhotoSearch(archive: ExplorerData, allowGpuDownload = true) {
  if (archive.demo) return;
  const { mediaBasePath: archiveKey, memories } = archive;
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
      const onProgress = new Channel<SearchProgress | { stage: 'metadataReady' }>();
      onProgress.onmessage = progress => update(id,
        progress.stage === 'metadataReady' ? { metadataReady: true } : { progress });
      task.started = true;
      update(id, { phase: 'running' });
      const result = await safeInvoke<Omit<Summary, 'suggestions'> & { suggestions: SuggestionSeed[] }>('prepare_photo_search', {
        id, archiveKey, onProgress, allowGpuDownload,
        memories: memories.map(m => {
          const comments = m.social?.comments ?? [];
          const reactions = m.social?.realmojis ?? [];
          return { id: m.id, primaryPath: m.primaryPath, secondaryPath: m.secondaryPath, metadata: {
            date: m.monthKey + '-' + String(m.day).padStart(2, '0'), year: m.year, month: m.month,
            weekday: new Date(Date.UTC(m.year, m.month - 1, m.day)).getUTCDay(),
            hour: Number(m.timeFormatted.split(':')[0]), main: m.social?.isMain, late: m.isLate, retakes: m.retakeCounter,
            city: m.city?.toLowerCase(), suburb: m.suburb?.toLowerCase(), country: m.country?.toLowerCase(),
            location: !!m.location, music: !!m.social?.music, reactions: !!reactions.length,
            realmojis: !!reactions.length, comments: !!comments.length, bts: !!m.btsPath,
            caption: !!m.caption, video: m.isVideo, title: m.caption, song: m.social?.music,
            body: comments.map(c => c.text).join(' '),
            handles: [...comments, ...reactions].map(c => '@' + c.username).join(' '),
            places: [m.city, m.suburb, m.country, m.locationName].filter(Boolean).join(' '),
          }};
        }),
      });
      const summary = { ...result, suggestions: searchSuggestions(archive, result.suggestions) };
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
