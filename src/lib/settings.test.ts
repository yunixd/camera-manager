import { describe, expect, it } from 'vitest';
import { DEFAULTS, parseSettings } from './settings';

describe('saved settings', () => {
  it('uses the defaults when nothing usable is saved', () => {
    expect(parseSettings(null)).toEqual(DEFAULTS);
    expect(parseSettings('not json')).toEqual(DEFAULTS);
    expect(parseSettings('null')).toEqual(DEFAULTS);
  });

  it('keeps valid values, including a reminder that is off', () => {
    const saved = {
      appearance: 'dark',
      readOnConnect: false,
      clockSync: false,
      batteryAlert: null,
      cardAlert: 20,
      remindMonths: null,
      remindShots: 3000,
    };
    expect(parseSettings(JSON.stringify(saved))).toEqual(saved);
  });

  it('replaces values that make no sense', () => {
    const saved = JSON.stringify({
      appearance: 'blue',
      readOnConnect: 0,
      clockSync: 'no',
      batteryAlert: 33,
      cardAlert: '10',
      remindMonths: -1,
      remindShots: 1.5,
    });
    expect(parseSettings(saved)).toEqual(DEFAULTS);
  });
});
