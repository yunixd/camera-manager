import { describe, expect, it } from 'vitest';
import { alerts, forecast, ratedCycles } from './life';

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
  it('warns about a low battery and a nearly full card', () => {
    expect(alerts('Low', 1e9, 64e9)).toEqual([
      'Battery low',
      'Card almost full',
    ]);
    expect(alerts('25%', 30e9, 64e9)).toEqual(['Battery low']);
  });

  it('stays quiet when all is well or unknown', () => {
    expect(alerts('100%', 30e9, 64e9)).toEqual([]);
    expect(alerts(null, null, null)).toEqual([]);
  });
});
