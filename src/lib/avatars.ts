import { friendDirectory } from './interactionStats';
import type { ExplorerData } from './types';

const palette = ['#896806', '#301b76', '#631c34', '#05728f', '#a19a05', '#8d3705', '#053b87'];

function hash(key: string) {
  let value = 2166136261;
  for (const char of key) value = Math.imul(value ^ char.codePointAt(0)!, 16777619);
  return value >>> 0;
}

function handle(user: string) {
  return user.trim().replace(/^@/, '').normalize().toLowerCase();
}

export function avatarColor(user: string) {
  return palette[hash(handle(user)) % palette.length];
}

export function initials(name: string | undefined, user: string) {
  const words = (name?.trim() || user.trim().replace(/^@/, '') || '?').normalize().split(/\s+/);
  const first = (word: string) => Array.from(word)[0].toUpperCase();
  return first(words[0]) + (words.length > 1 ? first(words[words.length - 1]) : '');
}

const orderKey = 'bereal-avatar-order-v1';
let sessionOrder: number[] | undefined;

function loadOrder() {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(orderKey) ?? '[]');
    if (Array.isArray(saved) && saved.every(Number.isInteger)) return saved as number[];
  } catch {
    // Storage can be unavailable in private browsing.
  }
  return [];
}

export function avatarDirectory(data: ExplorerData | null, order: number[]) {
  const friends = friendDirectory(data?.enhanced?.friends ?? data?.friends);
  const users = new Set(friends.keys());
  for (const { social } of data?.memories ?? []) {
    if (!social) continue;
    for (const r of social.realmojis) users.add(handle(r.username));
    for (const c of social.comments) users.add(handle(c.username));
  }

  // Preserve each slot even if its person is absent from this import.
  const slots = new Map(order.map((id, i) => [id, i]));
  const roster = Array.from(users, key => ({ key, id: hash(handle(key)) }));
  roster.sort((a, b) => a.id - b.id);
  return new Map(roster.map(({ key, id }) => {
    let slot = slots.get(id);
    if (slot === undefined) {
      slot = order.length;
      slots.set(id, slot);
      order.push(id);
    }
    return [key, { name: friends.get(key)?.name, color: palette[slot % palette.length] }];
  }));
}

export function savedAvatarDirectory(data: ExplorerData | null) {
  const order = sessionOrder ??= loadOrder();
  const previousLength = order.length;
  const profiles = avatarDirectory(data, order);
  if (order.length !== previousLength) {
    try {
      // Store only the ordered handle hashes, independent of archive paths.
      localStorage.setItem(orderKey, JSON.stringify(order));
    } catch {
      // Keep the assignments for this session if storage is disabled or full.
    }
  }
  return profiles;
}
