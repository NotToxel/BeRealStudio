export type Issue = { kind: string; stage: string; status?: number; retryAfter?: number };
export type Task = { key: string; account?: string; category: 'Standard' | 'Instant' | 'Profiles'; user: string };
export type Failure = Task & { issue: Issue };
export const labels: Record<string, string> = {
  limited: 'Too many requests',
  missing: 'Not found',
  no_photo: 'No public photo',
  denied: 'Access denied',
  redirect: 'Unexpected redirect',
  metadata: 'Profile data unavailable',
  mismatch: 'Account changed',
  invalid: 'Unsupported link',
  network: 'Connection failed',
  timeout: 'Timed out',
  server: 'Server unavailable',
  http: 'Request failed',
  oversize: 'Image too large',
  decode: 'Unreadable image',
  storage: 'Could not save',
  unknown: 'Download failed',
};
export const retryable = (e: Issue) =>
  [
    'limited',
    'network',
    'timeout',
    'server',
    'storage',
    'unknown',
    'metadata',
    'denied',
    'decode',
    'http',
  ].includes(e.kind);
export const emptyProgress = () => ({
  running: false,
  paused: false,
  cancelled: false,
  done: 0,
  total: 0,
  saved: 0,
  unchanged: 0,
  failures: [] as Failure[],
  waitUntil: 0,
  limited: 0,
  retries: 0,
  waitReason: '',
  current: '',
});
export type Progress = ReturnType<typeof emptyProgress>;
export async function processImages(
  tasks: Task[],
  request: (task: Task) => Promise<void | "unchanged">,
  state: Progress,
  emit: () => void,
  active: () => boolean,
  paused: () => boolean,
  wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms)),
  now = Date.now,
) {
  const queue = tasks.map((task) => ({ task, attempt: 0 }));
  let nextProfile = 0;
  let consecutiveFailures = 0;
  // Preserve the remaining tasks for Retry instead of waiting per image offline.
  function deferQueue(issue: Issue) {
    for (const work of [profilesQueue, imagesQueue]) {
      for (const { task } of work) state.failures.push({ ...task, issue });
      state.done += work.length;
      work.length = 0;
    }
  }
  const profilesQueue = queue.filter(({ task }) => task.category === 'Profiles');
  const imagesQueue = queue.filter(({ task }) => task.category !== 'Profiles');
  async function worker(profiles: boolean) {
    const work = profiles ? profilesQueue : imagesQueue;
    while (active() && work.length) {
      const until = Math.max(state.waitUntil, profiles ? nextProfile : 0);
      if (until - now() > 120_000) {
        deferQueue({ kind: 'limited', stage: 'request' });
        emit();
        return;
      }
      if (paused() || until > now()) {
        await wait(Math.min(500, Math.max(100, until - now())));
        continue;
      }
      const entry = work.shift()!;
      const { task } = entry;
      if (profiles) nextProfile = now() + 1000;
      state.current = task.category;
      emit();
      try {
        const result = await request(task);
        if (!active()) return;
        consecutiveFailures = 0;
        if (result === 'unchanged') state.unchanged++;
        else state.saved++;
      } catch (error) {
        if (!active()) return;
        const issue: Issue =
          error && typeof error === 'object' && 'kind' in error
            ? (error as Issue)
            : { kind: 'unknown', stage: 'request' };
        const transient = ['limited', 'network', 'timeout', 'server'].includes(issue.kind);
        if (issue.kind === 'limited' || issue.retryAfter) {
          if (issue.kind === 'limited') state.limited++;
          const seconds = issue.retryAfter ?? 30 * 2 ** entry.attempt;
          state.waitUntil = Math.max(state.waitUntil, now() + Math.max(1, seconds) * 1000);
          state.waitReason = (labels[issue.kind] || issue.kind) + (issue.status ? ' · HTTP ' + issue.status : '');
        }
        const disconnected = issue.kind === 'network' || issue.kind === 'timeout';
        consecutiveFailures = disconnected ? consecutiveFailures + 1 : 0;
        if (consecutiveFailures >= 3 || (issue.retryAfter ?? 0) > 120) {
          deferQueue(issue);
        } else if (transient && entry.attempt < 2) {
          state.retries++;
          emit();
          if (!issue.retryAfter && issue.kind !== 'limited') await wait(1000 * 2 ** entry.attempt);
          if (!active()) return;
          work.unshift({ task, attempt: entry.attempt + 1 });
          continue;
        }
        state.failures.push({ ...task, issue });
      }
      state.done++;
      emit();
    }
  }
  await Promise.all([worker(true), worker(false), worker(false), worker(false)]);
}
