import { expect, test } from 'bun:test';
import { layoutMapPins } from '../src/lib/memoriesMap';

const point = (key: string, x: number, y = 250) => ({
  key, x, y, selected: false, hasPhoto: true, count: 1, takenAt: '2025-01-01',
});

test('screen space determines preview count regardless of feature order', () => {
  const points = Array.from({length: 15}, (_, i) => point(String(i), 80 + 120 * i));
  const layout = layoutMapPins(points, [], 1900, 500);
  expect(layout.size).toBe(15);
  expect([...layoutMapPins(points.reverse(), [], 1900, 500)]).toEqual([...layout]);
});

test('prefer the selected photo, then larger groups, without covering dots', () => {
  const pair = [point('a', 160), {...point('b', 230), count: 3}];
  expect([...layoutMapPins(pair, [], 400, 300)]).toEqual([['b', -13]]);
  pair[0].selected = true;
  expect([...layoutMapPins(pair, [], 400, 300)]).toEqual([['a', -13]]);
  expect(layoutMapPins([point('edge', 20)], [], 400, 400).size).toBe(1);
  expect(layoutMapPins([point('top', 70, 50)], [], 400, 400).get('top')).toBe(13);
  expect(layoutMapPins([point('a', 160), point('dot', 150, 200)], [], 400, 300).has('a')).toBe(false);
});

test('pins stay on their original side across edge crossings until mostly hidden', () => {
  const initial = layoutMapPins([point('a', 100, 160)], [], 400, 400);
  expect(layoutMapPins([point('a', 395, 90)], [], 400, 400, initial).get('a')).toBe(-13);
  expect(layoutMapPins([point('a', -5, 30)], [], 400, 400, initial).get('a')).toBe(13);
  expect(layoutMapPins([point('a', -60)], [], 400, 400).size).toBe(0);
});

test('a focused location inside a large cluster leaves its count clear', () => {
  const focus = {...point('focus', 210), selected: true};
  const layout = layoutMapPins([focus], [{x: 210, y: 250, radius: 38}], 500, 500);
  expect(layout.get('focus')).toBe(-56);
});
