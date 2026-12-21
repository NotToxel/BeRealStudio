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

test('recap filenames describe the capture period and soundtrack without a photo count', () => {
  const dates = ['2024-08-15', '2024-08-21', '2024-11-15', '2022-12-31'];
  const song = 'D:\\Music\\Golden Hour.mp3';
  expect(recapName([], song)).toBe('BeReal_Recap_Golden-Hour.mp4');
  expect(recapName(dates.slice(0,1), song)).toBe('BeReal_2024-08-15_Golden-Hour.mp4');
  expect(recapName(dates.slice(0,2), song)).toBe('BeReal_2024-08_Golden-Hour.mp4');
  expect(recapName(dates.slice(0,3), song)).toBe('BeReal_2024_Golden-Hour.mp4');
  expect(recapName(dates, song, 'My: Song / Title?')).toBe('BeReal_2022-2024_My-Song-Title.mp4');
  expect(recapName([], song, '...')).toBe('BeReal_Recap_Golden-Hour.mp4');
});

test('automatic recap names update without changing custom names or directories', () => {
  const name = recapName([], '/music/Track.flac');
  expect(refreshRecapPath('D:\\Photos\\BeReal_Recap.mp4', name)).toBe('D:\\Photos\\' + name);
  expect(refreshRecapPath('/exports/BeReal_Recap_2023-03-22_01-02-03.mp4', name)).toBe('/exports/' + name);
  expect(refreshRecapPath('/exports/My_BeReal_Recap.mp4', name)).toBe('/exports/My_BeReal_Recap.mp4');
});
