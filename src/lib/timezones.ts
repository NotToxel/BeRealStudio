import type { TimezoneOption } from './types';

export function getSystemTimezone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
}

export function withSystemTimezone(timezones: TimezoneOption[]): TimezoneOption[] {
  const value = getSystemTimezone();
  if (timezones.some((timezone) => timezone.value === value)) return timezones;
  return [{ value, label: 'System time zone' }, ...timezones];
}
