import { expect, test } from 'bun:test';
import { defaultNaming, mediaStem, recapName, refreshRecapPath } from '../src/lib/exportDefaults';

test('the same composition uses one name across photo containers', () => {
  for (const type of ['combined_pip', 'motion_photo', 'apple_live_photo', 'apple_live_photo_pvt']) {
    expect(mediaStem('time', type, false, defaultNaming)).toBe('time_combined');
  }
  expect(mediaStem('time', 'primary_only', false, defaultNaming)).toBe('time_primary');
  expect(mediaStem('time', 'secondary_only', false, defaultNaming)).toBe('time_secondary');
  expect(mediaStem('time', 'bts_only', false, defaultNaming)).toBe('time_bts');
  expect(mediaStem('time', 'combined_pip', true, defaultNaming)).toBe('time_combined_reversed');
  expect(mediaStem('time', 'combined_sidebyside', true, defaultNaming)).toBe('time_sidebyside_reversed');
});

test('optional naming controls preserve the unknown date marker', () => {
  const prefs = { ...defaultNaming, compact: true, cameraLabels: true, branded: true };
  expect(mediaStem('unknown-date', 'primary_only', false, prefs)).toBe('BeReal_unknown-date_main');
  expect(mediaStem('2024-07-14T18-32-05', 'secondary_only', false, prefs)).toBe('BeReal_20240714T183205_selfie');
});

test('recaps refresh suggested local times while preserving custom names and folders', () => {
  const now = new Date(2024, 6, 14, 18, 32, 5);
  expect(recapName(now)).toBe('BeReal_Recap_2024-07-14_18-32-05.mp4');
  expect(refreshRecapPath('D:\\Photos\\BeReal_Recap.mp4', now)).toBe('D:\\Photos\\' + recapName(now));
  expect(refreshRecapPath('/exports/BeReal_Recap_2023-03-22_01-02-03.mp4', now)).toBe('/exports/' + recapName(now));
  expect(refreshRecapPath('/exports/My_BeReal_Recap.mp4', now)).toBe('/exports/My_BeReal_Recap.mp4');
});
