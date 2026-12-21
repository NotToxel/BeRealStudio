import { writable } from 'svelte/store';

type Notice = {
  kind: 'success' | 'error' | 'pending';
  title: string;
  text?: string;
  path?: string;
};

export const memoryNotice = writable<Notice | null>(null);
let timer: ReturnType<typeof setTimeout>;

export function notifyMemory(notice: Notice) {
  clearTimeout(timer);
  memoryNotice.set(notice);
  const dismiss = () => memoryNotice.update(current => current === notice ? null : current);
  if (notice.kind !== 'pending') {
    timer = setTimeout(dismiss, notice.path || notice.kind === 'error' ? 6500 : 3500);
  }
  return dismiss;
}
