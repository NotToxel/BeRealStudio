import { derived, get, writable } from 'svelte/store';
import { Channel } from '@tauri-apps/api/core';
import { installingUpdate, isTauri, nativeOperations, safeInvoke, transfer } from './tauri';
import { downloads as imageDownloads } from './morphe';
import { activeJobs, isScanning, processingSettingsSaveStatus } from './stores';
import { APP_VERSION } from './version';

export const releasesUrl = 'https://github.com/NotToxel/BeRealStudio/releases/latest';
const promptedKey = 'bereal_studio_prompted_version';
const key = 'bereal_studio_check_updates';
const downloadKey = 'bereal_studio_auto_download';
const historyKey = 'bereal_studio_update_history';
const day = 24 * 60 * 60 * 1000;
type Release = { version: string; notes: string; installable: boolean };
type History = Release & { checked: number; installed: string };

export const updatePromptOpen = writable(false);
export const startupUpdates = writable(true);
export const autoDownload = writable(false);
export const checkingUpdates = writable(false);
export const availableUpdate = writable('');
export const updateMessage = writable('');
export const releaseNotes = writable('');
export const installable = writable(false);
export const lastChecked = writable(0);
export const downloading = writable(false);
export const downloaded = writable(false);
export const progress = writable({ received: 0, total: 0 });
export const restartBlocked = derived(
  [nativeOperations, activeJobs, isScanning, processingSettingsSaveStatus, imageDownloads],
  ([count, jobs, scanning, saving, images]) => count > 0 || scanning || saving === 'saving'
    || images.running || jobs.some(j => j.status === 'running'),
);
export const updateBusy = derived([checkingUpdates, downloading, installingUpdate],
  values => values.some(Boolean));

let generation = 0;
let background = false;

function discard() {
  generation++;
  downloaded.set(false);
  downloading.set(false);
  if (isTauri()) void safeInvoke('discard_update').catch(() => {});
}

export function setStartupUpdates(enabled: boolean) {
  localStorage.setItem(key, String(enabled));
  startupUpdates.set(enabled);
  if (!enabled) {
    discard();
    updatePromptOpen.set(false);
    availableUpdate.set('');
    updateMessage.set('');
    autoDownload.set(false);
    localStorage.removeItem(downloadKey);
    localStorage.removeItem(historyKey);
    lastChecked.set(0);
  }
}

export function setAutoDownload(enabled: boolean) {
  localStorage.setItem(downloadKey, String(enabled));
  autoDownload.set(enabled);
  if (!enabled && background && get(downloading)) discard();
  if (enabled && get(startupUpdates)) void downloadUpdate(true);
}

function showRelease(release: Release) {
  if (get(availableUpdate) !== release.version && get(downloaded)) discard();
  availableUpdate.set(release.version);
  releaseNotes.set(release.notes);
  installable.set(release.installable);
}

export function initializeUpdates() {
  try {
    startupUpdates.set(localStorage.getItem(key) !== 'false');
    autoDownload.set(get(startupUpdates) && localStorage.getItem(downloadKey) === 'true');
  } catch {
    startupUpdates.set(false);
  }
  if (!isTauri()) return;
  try {
    const saved: History = JSON.parse(localStorage.getItem(historyKey) || 'null');
    if (saved?.installed === APP_VERSION && Number.isFinite(saved.checked)) {
      lastChecked.set(saved.checked);
      const age = Date.now() - saved.checked;
      if (get(startupUpdates) && age >= 0 && age < day) {
        showRelease(saved);
        return;
      }
    }
  } catch { /* A corrupt cache should not prevent a fresh check. */ }
  if (get(startupUpdates)) void checkUpdates(true);
}

export function cancelManualDownload() {
  if (!background && get(downloading)) discard();
}

export async function checkUpdates(automatic = false, signal?: AbortSignal) {
  if (get(updateBusy)) return;
  checkingUpdates.set(true);
  updateMessage.set('');
  let fetchPackage = false;
  try {
    const release = await transfer<Release>('check_for_updates', {}, signal ?? new AbortController().signal);
    if (signal?.aborted) return;
    if (automatic && !get(startupUpdates)) return;
    showRelease(release);
    const checked = Date.now();
    lastChecked.set(checked);
    try {
      localStorage.setItem(historyKey, JSON.stringify({ ...release, checked, installed: APP_VERSION }));
      if (release.version && automatic && localStorage.getItem(promptedKey) !== release.version) {
        updatePromptOpen.set(true);
        localStorage.setItem(promptedKey, release.version);
      }
    } catch { /* Keep manual checks available when storage is full. */ }
    if (!release.version) updateMessage.set('You’re up to date.');
    fetchPackage = get(startupUpdates) && get(autoDownload);
  } catch {
    if (!automatic && !signal?.aborted) updateMessage.set(isTauri() ? 'Couldn’t check GitHub. Try again later.' : 'Update checks are available in the desktop app.');
  } finally {
    checkingUpdates.set(false);
  }
  if (fetchPackage) void downloadUpdate(true);
}

export async function downloadUpdate(automatic = false) {
  const version = get(availableUpdate);
  if (!version || !get(installable) || get(updateBusy) || get(downloaded)) return;
  const token = ++generation;
  background = automatic;
  downloading.set(true);
  updateMessage.set('');
  progress.set({ received: 0, total: 0 });
  try {
    const channel = new Channel<[number, number | null]>();
    channel.onmessage = ([received, total]) => {
      if (generation === token) progress.set({ received, total: total || 0 });
    };
    await safeInvoke('download_update', { version, progress: channel });
    if (generation === token) downloaded.set(true);
  } catch {
    if (generation === token) updateMessage.set('Couldn’t download or verify the update. Check again or use GitHub.');
  } finally {
    if (generation === token) downloading.set(false);
  }
}

export async function installUpdate() {
  if (!get(downloaded) || get(updateBusy) || get(restartBlocked)) return;
  installingUpdate.set(true);
  updateMessage.set('');
  try {
    await safeInvoke('install_update', { version: get(availableUpdate) });
  } catch {
    installingUpdate.set(false);
    downloaded.set(false);
    updateMessage.set('Couldn’t install the update. Finish active work and try again, or use GitHub.');
  }
}
