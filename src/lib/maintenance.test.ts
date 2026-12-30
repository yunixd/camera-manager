import { describe, expect, it } from 'vitest';
import { countOn, lastCleaning } from './maintenance';

const at = (day: number) => new Date(2026, 11, day, 12).getTime() / 1000;
const history = [
  { time: at(1), count: 100, model: 'A' },
  { time: at(20), count: 150, model: 'A' },
  { time: at(21), count: 900, model: 'B' },
];
const entry = { id: 1, model: 'A', note: '', kind: 'Cleaning', date: '2026-12-02', count: 100 };

describe('shutter count for an entry', () => {
  it('is the last reading on or before that day', () => {
    expect(countOn(history, 'A', '2026-12-01')).toBe(100);
    expect(countOn(history, 'A', '2026-12-25')).toBe(150);
  });

  it('is unknown without a reading in the week before', () => {
    expect(countOn(history, 'A', '2026-12-10')).toBeNull();
    expect(countOn(history, 'A', '2026-11-30')).toBeNull();
    expect(countOn(history, 'C', '2026-12-20')).toBeNull();
  });
});

describe('time since the last cleaning', () => {
  it('counts days and shots from the latest cleaning', () => {
    const log = [entry, { ...entry, id: 2, date: '2026-11-01', count: 5 }];
    expect(lastCleaning(log, 150, '2026-12-30')).toEqual({ days: 28, shots: 50 });
  });

  it('includes entries saved as sensor cleaning', () => {
    const log = [{ ...entry, kind: 'Sensor cleaning', count: null }];
    expect(lastCleaning(log, 150, '2026-12-02')).toEqual({ days: 0, shots: null });
  });

  it('says nothing without a past cleaning', () => {
    expect(lastCleaning([{ ...entry, kind: 'Repair' }], 150, '2026-12-30')).toBeNull();
    expect(lastCleaning([{ ...entry, date: '2027-01-01' }], 150, '2026-12-30')).toBeNull();
  });
});
