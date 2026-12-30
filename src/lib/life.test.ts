import { describe, expect, it } from 'vitest';
import { alerts, currentShutter, forecast, ratedCycles } from './life';

const DAY = 24 * 60 * 60;
const reading = (day: number, count: number) => ({ time: day * DAY, count, model: 'm' });

describe('rated shutter life', () => {
  it('knows the same body under its names in other regions', () => {
    for (const name of ['Canon EOS Kiss X4', 'Canon EOS 550D', 'Canon EOS REBEL T2i']) {
      expect(ratedCycles(name)).toBe(100_000);
    }
    expect(ratedCycles('Canon EOS 7D Mark II')).toBe(200_000);
    expect(ratedCycles('Canon EOS 7D')).toBe(150_000);
  });

  it('rates a second body of a model like the first', () => {
    expect(ratedCycles('Canon EOS Kiss X4 (2)')).toBe(100_000);
  });

  it('does not guess for a model it does not know', () => {
    expect(ratedCycles('Canon EOS R100')).toBeNull();
  });
});

describe('forecast', () => {
  it('estimates the years left from the pace so far', () => {
    // 10 a day, 90,000 to go: 9,000 days
    const result = forecast([reading(0, 9_900), reading(10, 10_000)], 100_000);
    expect(result.used).toBeCloseTo(0.1);
    expect(result.yearsLeft).toBeCloseTo(9_000 / 365);
  });

  it('says when the rating would be reached', () => {
    const result = forecast([reading(0, 9_900), reading(10, 10_000)], 100_000);
    expect(result.reachedAt).toBeCloseTo((10 + 9_000) * DAY);
    expect(forecast([reading(0, 5), reading(30, 5)], 100_000).reachedAt).toBeNull();
  });

  it('gives no estimate from less than a week of readings', () => {
    expect(forecast([reading(0, 1), reading(6, 500)], 100_000).yearsLeft).toBeNull();
  });

  it('gives no estimate when the camera has not been used', () => {
    expect(forecast([reading(0, 5), reading(30, 5)], 100_000).yearsLeft).toBeNull();
  });
});

describe('alerts', () => {
  const limits = { batteryAlert: 25, cardAlert: 10 } as const;

  it('warns about a low battery and a nearly full card', () => {
    expect(alerts('Low', 1e9, 64e9, limits)).toEqual(['Battery low', 'Card almost full']);
    expect(alerts('25%', 30e9, 64e9, limits)).toEqual(['Battery low']);
  });

  it('stays quiet when all is well or unknown', () => {
    expect(alerts('100%', 30e9, 64e9, limits)).toEqual([]);
    expect(alerts(null, null, null, limits)).toEqual([]);
  });

  it('warns at the chosen levels', () => {
    expect(alerts('50%', 10e9, 64e9, { batteryAlert: 50, cardAlert: 20 })).toEqual([
      'Battery low',
      'Card almost full',
    ]);
    expect(alerts('25%', 5e9, 64e9, { batteryAlert: 0, cardAlert: 5 })).toEqual([]);
    expect(alerts('Low', 30e9, 64e9, { batteryAlert: 0, cardAlert: 5 })).toEqual(['Battery low']);
  });

  it('can be turned off', () => {
    expect(alerts('Low', 0, 64e9, { batteryAlert: null, cardAlert: null })).toEqual([]);
  });
});

describe('the shutter now in the camera', () => {
  // Noon, so that the local date is the same in every time zone
  const at = (day: number, count: number) => ({
    time: new Date(2026, 0, day, 12).getTime() / 1000,
    count,
    model: 'm',
  });
  const replaced = (day: number, count: number) => ({ time: at(day, count).time, count });

  it('is the only one there was when nothing says otherwise', () => {
    const readings = [at(1, 10), at(9, 20)];
    expect(currentShutter(readings, null)).toEqual({ readings, base: 0 });
  });

  it('starts over when the count goes down', () => {
    const readings = [at(1, 90_000), at(9, 20), at(19, 50)];
    expect(currentShutter(readings, null)).toEqual({ readings: readings.slice(1), base: 0 });
  });

  it('counts from the reset if the camera kept counting', () => {
    const readings = [at(1, 900), at(9, 1000), at(19, 1100)];
    const since = currentShutter(readings, replaced(9, 1000));
    expect(since).toEqual({ readings: readings.slice(1), base: 1000 });
  });

  it('does not subtract anything if the counter went down after the reset', () => {
    const readings = [at(1, 90_000), at(12, 20)];
    const since = currentShutter(readings, replaced(10, 90_000));
    expect(since).toEqual({ readings: readings.slice(1), base: 0 });
  });

  it('counts from the reset before anything new has been read', () => {
    const since = currentShutter([at(1, 900)], replaced(10, 900));
    expect(since).toEqual({ readings: [], base: 900 });
  });
});
