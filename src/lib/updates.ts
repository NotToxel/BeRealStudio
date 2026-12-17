import { get, writable } from 'svelte/store';
import { isTauri, safeInvoke } from './tauri';
import { APP_VERSION } from './version';

const key = 'bereal_studio_check_updates';
export const startupUpdates = writable(false);
export const checkingUpdates = writable(false);
export const availableUpdate = writable('');
export const updateMessage = writable('');

export function setStartupUpdates(enabled: boolean) {
  localStorage.setItem(key, String(enabled));
  startupUpdates.set(enabled);
}

export function initializeUpdates() {
  try {
    startupUpdates.set(localStorage.getItem(key) === 'true');
  } catch {
    startupUpdates.set(false);
  }
  if (get(startupUpdates) && isTauri()) void checkUpdates();
}

export async function checkUpdates() {
  if (get(checkingUpdates)) return;
  checkingUpdates.set(true);
  updateMessage.set('');
  try {
    const version = await safeInvoke<string>('check_for_updates', { currentVersion: APP_VERSION });
    availableUpdate.set(version);
    updateMessage.set(version ? '' : 'You’re up to date.');
  } catch {
    updateMessage.set(isTauri() ? 'Couldn’t check GitHub. Try again later.' : 'Update checks are available in the desktop app.');
  } finally {
    checkingUpdates.set(false);
  }
}
