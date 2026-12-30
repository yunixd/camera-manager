import { describe, expect, it } from 'vitest';
import { formatDateTime, niceTicks, formatDrift } from './format';

describe('format', () => {
  it('shows a reading time as local date and time', () => {
    const seconds = new Date(2026, 11, 30, 9, 5).getTime() / 1000;
    expect(formatDateTime(seconds)).toBe('2026-12-30 09:05');
  });

  it('picks round axis values that cover the data', () => {
    expect(niceTicks(6568, 6571)).toEqual([6568, 6569, 6570, 6571]);
    expect(niceTicks(100, 980)).toEqual([0, 200, 400, 600, 800, 1000]);
    expect(niceTicks(5, 5)).toEqual([4, 5, 6]);
  });
});

describe('clock drift', () => {
  it('says how far off the camera was', () => {
    expect(formatDrift(-125)).toBe('2 min 5 s behind');
    expect(formatDrift(64_830)).toBe('18 h 30 s ahead');
  });
});
