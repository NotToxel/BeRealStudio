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

export function recapName(dates: string[] = [], musicPath = '', title?: string | null) {
  const days = dates.filter(day => /^\d{4}-\d{2}-\d{2}$/.test(day)).sort();
  const first = days[0], last = days.at(-1);
  let period = 'Recap';
  if (first && last) {
    if (first === last) period = first;
    else if (first.slice(0, 7) === last.slice(0, 7)) period = first.slice(0, 7);
    else if (first.slice(0, 4) === last.slice(0, 4)) period = first.slice(0, 4);
    else period = first.slice(0, 4) + '-' + last.slice(0, 4);
  }
  const filename = musicPath.split(/[\\/]/).at(-1)?.replace(/\.[^.]+$/, '') ?? '';
  const clean = (value: string) => Array.from(value.normalize('NFC').replace(/[\p{Cc}<>:"/\\|?*\s]+/gu, '-'))
    .slice(0, 55).join('').replace(/^[-.]+|[-.]+$/g, '');
  const song = clean(title ?? '') || clean(filename);
  return 'BeReal_' + period + (song ? '_' + song : '') + '.mp4';
}

// Keep the automatic template in settings, separate from the displayed filename.
// Also recognise timestamp-based defaults saved by earlier releases.
export function automaticRecapPath(path: string) {
  return /(^|[\\/])BeReal_Recap(?:_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d)?\.mp4$/i.test(path);
}

export function refreshRecapPath(path: string, name: string) {
  return automaticRecapPath(path) ? path.slice(0, Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1) + name : path;
}
