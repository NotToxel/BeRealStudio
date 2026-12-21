import { get } from 'svelte/store';
import { save } from '@tauri-apps/plugin-dialog';
import { cache, type Reaction } from './morphe';
import { memoryExportSavePath } from './memoriesStore';
import { safeInvoke, transfer } from './tauri';

export async function saveRealmoji(reaction: Reaction, signal: AbortSignal, localImage?: string | null) {
  const { username, emoji, postedAt, url } = reaction;
  if (!localImage && !url) throw new Error('No image available');
  const slug = username.replace(/[^\p{L}\p{N}._-]/gu, '_').slice(0, 64);
  const original = localImage?.split(/[\\/]/).pop();
  const dated = postedAt && new Date(postedAt).toISOString().replaceAll(':', '-');
  const output = await save({
    defaultPath: await memoryExportSavePath(dated ? dated + '_RealMoji_' + slug + '.jpg' : original!),
    filters: dated
      ? [{ name: 'JPEG with EXIF', extensions: ['jpg', 'jpeg'] }]
      : [{ name: 'Original image', extensions: [original!.split('.').pop()!] }],
  });
  if (!output || signal.aborted) return;
  if (!localImage && !get(cache)[url]) {
    const path = await transfer<string>('download_morphe_image', { key: url }, signal);
    cache.update(c => ({ ...c, [url]: path }));
  }
  if (signal.aborted) return;
  await safeInvoke('export_realmoji', { key: url, localImage, output, posted: postedAt, username, emoji });
  return output;
}
