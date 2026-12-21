import { writable } from 'svelte/store';
import suffixes from './exportSuffixes.json';

export const DEFAULT_IMAGE_QUALITY = 90;

export function savedPreference<T extends object>(key: string, defaults: T) {
  let initial = { ...defaults };
  if (typeof localStorage !== 'undefined') {
    try { initial = { ...initial, ...JSON.parse(localStorage.getItem(key) || '{}') }; } catch {}
  }
  const store = writable(initial);
  if (typeof localStorage !== 'undefined') store.subscribe(value => {
    try { localStorage.setItem(key, JSON.stringify(value)); } catch {}
  });
  return store;
}

export const defaultNaming = { branded: false, compact: false, cameraLabels: false, folder: 'BeReal_Photos' };
export const exportNaming = savedPreference('bereal_export_naming', defaultNaming);
export function mediaStem(time: string, type: string, reversed: boolean, naming: typeof defaultNaming) {
  let suffix: string = suffixes[type as keyof typeof suffixes] ?? type;
  if (naming.cameraLabels && suffix === 'primary') suffix = 'main';
  if (naming.cameraLabels && suffix === 'secondary') suffix = 'selfie';
  const stamp = naming.compact && time !== 'unknown-date' ? time.replaceAll('-', '') : time;
  return (naming.branded ? 'BeReal_' : '') + stamp + '_' + suffix + (reversed ? '_reversed' : '');
}

export function exportStamp(now = new Date()) {
  const pad = (n: number) => String(n).padStart(2, '0');
  return now.getFullYear() + '-' + pad(now.getMonth()+1) + '-' + pad(now.getDate())
    + '_' + [now.getHours(), now.getMinutes(), now.getSeconds()].map(pad).join('-');
}

export function recapName(now = new Date()) {
  return 'BeReal_Recap_' + exportStamp(now) + '.mp4';
}

export function refreshRecapPath(path: string, now = new Date()) {
  return path.replace(/(^|[\\/])BeReal_Recap(?:_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d)?\.mp4$/i,
    (_, separator) => separator + recapName(now));
}
