import { get } from 'svelte/store';
import { activeJobs, cancellingJobs, clearCancellationRequest } from './stores';
import { cancelJob } from './tauri';

export const JOB_CANCELLED = 'Job cancelled.';

export function cancelledOutputCount(error: unknown): number | undefined {
  const message = String(error);
  if (message === JOB_CANCELLED) return 0;
  if (message.startsWith(`${JOB_CANCELLED} `)) {
    const count = Number(message.slice(JOB_CANCELLED.length + 1));
    if (Number.isSafeInteger(count) && count > 0) return count;
  }
}

export async function requestJobCancellation(jobId: string, deleteFiles: boolean) {
  if (get(cancellingJobs).has(jobId)) return '';
  if (!get(activeJobs).some(job => job.id === jobId && job.status === 'running')) return '';
  cancellingJobs.update(jobs => new Set([...jobs, jobId]));

  try {
    if (!await withDeadline(cancelJob(jobId, deleteFiles), 5000, "Cancellation was not confirmed.")) {
      throw new Error('The job may have already finished.');
    }
    return '';
  } catch (error) {
    clearCancellationRequest(jobId);
    console.warn('Cancellation request failed:', error);
    return 'Cancellation was not confirmed. The job may still be running.';
  }
}

export function listenWithDeadline(registration: Promise<() => void>): Promise<() => void> {
  return new Promise((resolve, reject) => {
    let expired = false;
    const timer = setTimeout(() => {
      expired = true;
      reject(new Error('Could not connect to native progress updates. Try again.'));
    }, 5000);
    registration.then(unlisten => {
      clearTimeout(timer);
      if (expired) unlisten();
      else resolve(unlisten);
    }, error => {
      clearTimeout(timer);
      reject(error);
    });
  });
}

export function withDeadline<T>(operation: Promise<T>, milliseconds: number, message: string): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(message)), milliseconds);
    operation.then(resolve, reject).finally(() => clearTimeout(timer));
  });
}
