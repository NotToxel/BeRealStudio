import assert from 'node:assert/strict';
import test from 'node:test';
import { photoChanges } from '../src/lib/recapPacing.ts';

test('the displayed cadence follows the plan, independent of screen width', () => {
  for (const width of [320, 640, 1400]) {
    for (const beats of [4, 2, 1, 0.5]) {
      const durations = [3, ...Array(32).fill(beats / 2), 5];
      const plan = photoChanges(durations, width, 3, 5, 120);
      assert.equal(plan.cadence, `≈ ${beats} ${beats === 1 ? 'beat' : 'beats'}/photo`);
      assert.equal(plan.groups[0].position, 3 / plan.total);
      assert.equal(plan.groups.at(-1).position, (plan.total - 5) / plan.total);
    }
  }
});

test('markers follow irregular cut times and leave both holds clear', () => {
  const plan = photoChanges([2, 1, 0.5, 1.5, 3], 800, 2, 3, 120);
  assert.deepEqual(plan.groups.map(group => group.position), [2/8, 3/8, 3.5/8, 5/8]);
  assert.equal(plan.cadence, '≈ 2 beats/photo');
});

test('grouping dense cuts preserves the count and the final boundary', () => {
  const plan = photoChanges([1, ...Array(1500).fill(0.25), 2], 400, 1, 2, 120);
  assert.ok(plan.groups.length <= 102);
  assert.equal(plan.groups.reduce((sum, group) => sum + group.count, 0), 1501);
  assert.equal(plan.groups.at(-1).position, 376 / 378);
  assert.equal(photoChanges([], 400, 0, 0), undefined);
  assert.equal(photoChanges([5], 400, 0, 0), undefined);
});
