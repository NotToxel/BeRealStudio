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
    if (!await cancelJob(jobId, deleteFiles)) {
      throw new Error('The job may have already finished.');
    }
    return '';
  } catch (error) {
    clearCancellationRequest(jobId);
    console.warn('Cancellation request failed:', error);
    return 'Cancellation was not confirmed. The job may still be running.';
  }
}
