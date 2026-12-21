import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ReleaseVersion } from './release-version.mjs';

const FIXTURES = [
  [2026, 12, 20, '26.12.03.07', '26.12.307'],
  [2026, 12, 21, '26.12.04.01', '26.12.401'],
  [2026, 11, 1, '26.11.01.07', '26.11.107'],
  [2026, 11, 2, '26.11.02.01', '26.11.201'],
  [2026, 11, 29, '26.11.05.07', '26.11.507'],
  [2026, 11, 30, '26.11.06.01', '26.11.601'],
  [2026, 8, 31, '26.08.06.01', '26.8.601'],
  [2026, 12, 31, '26.12.05.04', '26.12.504'],
  [2027, 1, 1, '27.01.01.05', '27.1.105'],
  [2027, 1, 4, '27.01.02.01', '27.1.201'],
];

const REFUSED = [
  '', '26', '26.12', '26.12.3.7', '26.12.03.08', '26.13.01.01', '26.12.00.01',
  '26.12.07.01', '26.12.03.07-0', '26.12.03.07-01', '26.12.03.07-', 'v26.12.03.07',
  '26.12.0307', '26.012.307', '26.12.307.1', '2026.12.03.07', '26.12.03.07 ', '26.54.01',
  '26.46.08', '26.12.308', '26.12.700', '26.11.06.02', '26.12.06.01', '26.11.01.01',
  '26.02.05.07', '26.11.602', '27.53.01', '26.00.01',
];

const before = (left, right) => ReleaseVersion.compare(ReleaseVersion.parse(left), ReleaseVersion.parse(right)) < 0;

for (const [year, month, day, four, three] of FIXTURES) {
  test(`${year}-${month}-${day} gives ${four} and ${three}`, () => {
    const version = ReleaseVersion.fromDate(year, month, day);
    assert.equal(version.fourPart(), four);
    assert.equal(version.threePart(), three);
    assert.deepEqual(ReleaseVersion.parse(four).date(), [year, month, day]);
    assert.deepEqual(ReleaseVersion.parse(three).date(), [year, month, day]);
    assert.equal(ReleaseVersion.parse(three).fourPart(), four);
  });
}

test('the old form reads as an ISO week date', () => {
  assert.deepEqual(ReleaseVersion.parse('26.46.02').date(), [2026, 11, 10]);
  assert.deepEqual(ReleaseVersion.parse('26.45.07').date(), [2026, 11, 8]);
  assert.deepEqual(ReleaseVersion.parse('26.01.01').date(), [2025, 12, 29]);
  assert.ok(ReleaseVersion.isValid('26.53.01'));
});

test('the old form sorts before the new form across the change', () => {
  assert.ok(before('26.46.02', '26.12.03.07'));
  assert.ok(before('26.46.03', '26.11.06.01'));
  assert.equal(ReleaseVersion.compare(ReleaseVersion.parse('26.46.02'), ReleaseVersion.parse('26.11.03.02')), 0);
});

test('a same-day suffix sorts after the plain version and by its number', () => {
  assert.ok(before('26.12.03.07', '26.12.03.07-1'));
  assert.ok(before('26.12.03.07-1', '26.12.03.07-2'));
  assert.ok(before('26.12.03.07-2', '26.12.03.07-10'));
  assert.ok(before('26.12.03.07-10', '26.12.04.01'));
  const second = ReleaseVersion.parse('26.12.307-2');
  assert.equal(second.sequence, 2);
  assert.equal(second.fourPart(), '26.12.03.07-2');
  assert.equal(second.threePart(), '26.12.307-2');
});

test('the year change sorts in date order', () => {
  assert.ok(before('26.12.05.04', '27.01.01.05'));
  assert.ok(before('26.53.04', '27.01.01.05'));
});

test('sorting a list puts it in date order', () => {
  const sorted = ['27.1.105', '26.12.03.07-1', '26.46.02', '26.12.03.07'].map((text) => ReleaseVersion.parse(text)).sort(ReleaseVersion.compare);
  assert.deepEqual(sorted.map((version) => version.fourPart()), ['26.11.03.02', '26.12.03.07', '26.12.03.07-1', '27.01.01.05']);
});

for (const text of REFUSED) {
  test(`refuses ${JSON.stringify(text)}`, () => {
    assert.throws(() => ReleaseVersion.parse(text), /release version/);
    assert.equal(ReleaseVersion.isValid(text), false);
  });
}

test('fromDate refuses a date that does not exist', () => {
  assert.throws(() => ReleaseVersion.fromDate(2026, 2, 29), /release version/);
  assert.throws(() => ReleaseVersion.fromDate(2026, 13, 1), /release version/);
});

test('toString shows the four-part text', () => {
  assert.equal(String(ReleaseVersion.parse('26.12.307')), '26.12.03.07');
});
