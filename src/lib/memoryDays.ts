import type { ExplorerData, ExplorerMemory } from './types';

export function mainPost(posts: ExplorerMemory[]) {
  let main: ExplorerMemory | undefined;
  for (const post of posts) {
    if (post.social?.isMain === false) continue;
    if (!main || (post.social?.isMain === true && !main.social?.isMain) ||
        (!!post.social?.isMain === !!main.social?.isMain && Date.parse(post.takenAt) < Date.parse(main.takenAt))) {
      main = post;
    }
  }
  return main;
}

// Resolve once on the full archive, before filters or display sorting can hide a main.
export function resolveMemoryDays(data: ExplorerData) {
  const days = new Map<string, ExplorerMemory[]>();
  let previous: ExplorerMemory | undefined;
  const ordered = [...data.memories].sort((a, b) =>
    Date.parse(a.takenAt) - Date.parse(b.takenAt) || Number(b.social?.isMain === true) - Number(a.social?.isMain === true));
  for (const post of ordered) {
    if (post.social?.isMain === true) previous = post;
    if (post.social?.isMain === false && previous) {
      const { year, month, day, dayNumber, monthKey, dateFormatted } = previous;
      // A missing stretch of sidecars must not move posts back several days.
      const gap = Date.UTC(post.year, post.month - 1, post.day) - Date.UTC(year, month - 1, day);
      if (gap === 86400000) Object.assign(post, { year, month, day, dayNumber, monthKey, dateFormatted });
    }
    const key = post.monthKey + '-' + post.day;
    const group = days.get(key) ?? [];
    group.push(post);
    days.set(key, group);
  }
  for (const posts of days.values()) {
    const main = mainPost(posts);
    for (const post of posts) {
      if (post === main) continue;
      post.isLate = false;
      post.lateDuration = post.lateExact = post.lateInSeconds = undefined;
    }
  }
  data.uniqueMonths = [...new Set(data.memories.map(m => m.monthKey))].sort();
  data.uniqueYears = [...new Set(data.memories.map(m => m.year))].sort((a, b) => a - b);
}
