import { expect, test } from 'bun:test';
import { layoutMapPins, zoneContains, zoneMatchesCircle } from '../src/lib/memoriesMap';

test('freehand zones close the last edge and respect concave cutouts', () => {
  const zone = [[0,0], [100,0], [100,100], [50,50], [0,100]].map(([x,y]) => ({ x, y }));
  expect(zoneContains(zone, { x: 20, y: 70 })).toBe(true);
  expect(zoneContains(zone, { x: 50, y: 80 })).toBe(false);
  expect(zoneContains(zone, { x: -1, y: 20 })).toBe(false);
  expect(zoneContains(zone.reverse(), { x: 20, y: 70 })).toBe(true);
});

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

test('a dense area keeps the focused pin above nearby dots even when both sides are blocked', () => {
  const focus = { ...point('focus', 210, 250), selected: true };
  const points = [point('north', 210, 170), point('south', 210, 330), focus];
  const clusters = [{ x: 210, y: 250, radius: 38 }];
  expect(layoutMapPins(points, clusters, 500, 500).get('focus')).toBe(-13);
  expect(layoutMapPins(points, clusters, 500, 500, new Map([['focus', 56]])).get('focus')).toBe(56);
});

test('cluster modes distinguish enclosure, cuts, touching and misses', () => {
  const zone = [[0,0], [100,0], [100,100], [50,50], [0,100]].map(([x,y]) => ({ x, y }));
  for (const [x, y, hybrid, overlap] of [
    [20, 30, true, true], [50, 45, false, true], [5, 30, false, true],
    [-10, 30, false, true], [-11, 30, false, false]
  ] as const) {
    expect(zoneMatchesCircle(zone, { x, y }, 10, 'hybrid')).toBe(hybrid);
    expect(zoneMatchesCircle(zone, { x, y }, 10, 'overlap')).toBe(overlap);
  }
});
