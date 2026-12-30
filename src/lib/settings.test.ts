import { describe, expect, it } from 'vitest';
import { DEFAULTS, parseSettings } from './settings';

describe('saved settings', () => {
  it('uses the defaults when nothing usable is saved', () => {
    expect(parseSettings(null)).toEqual(DEFAULTS);
    expect(parseSettings('not json')).toEqual(DEFAULTS);
    expect(parseSettings('null')).toEqual(DEFAULTS);
  });

  it('keeps valid values, including a reminder that is off', () => {
    const saved = { clockSync: false, remindMonths: null, remindShots: 3000 };
    expect(parseSettings(JSON.stringify(saved))).toEqual(saved);
  });

  it('replaces values that make no sense', () => {
    const saved = JSON.stringify({ clockSync: 'no', remindMonths: -1, remindShots: 1.5 });
    expect(parseSettings(saved)).toEqual(DEFAULTS);
  });
});
