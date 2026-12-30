import { describe, expect, it } from 'vitest';
import { failed, identified, noCamera, observe, retry, unreadable } from './presence';

describe('camera presence', () => {
  it('asks to identify a camera that appears', () => {
    const next = observe(noCamera, 'a');
    expect(next).toMatchObject({ identify: true });
    expect(next.watch.status).toBe('connecting');
  });

  it('leaves an identified camera alone', () => {
    const ready = identified(observe(noCamera, 'a').watch, 'Canon EOS Kiss X4');
    expect(observe(ready, 'a')).toMatchObject({ identify: false, watch: ready });
  });

  it('forgets a camera that goes away', () => {
    const ready = identified(observe(noCamera, 'a').watch, 'Canon EOS Kiss X4');
    expect(observe(ready, null)).toEqual({ watch: noCamera, identify: false });
  });

  it('treats a replugged camera as a new one', () => {
    const ready = identified(observe(noCamera, 'a').watch, 'Canon EOS Kiss X4');
    expect(observe(ready, 'b')).toMatchObject({ identify: true });
  });

  it('counts the camera as gone when the device list cannot be read', () => {
    const error = { kind: 'other' as const, message: 'more than one camera' };
    expect(unreadable(error)).toMatchObject({ id: null, status: 'failed', error });
  });

  it('gives up after three failures until asked to retry', () => {
    let watch = observe(noCamera, 'a').watch;
    for (const expected of [true, true, false]) {
      watch = failed(watch, { kind: 'busy', message: 'in use' });
      expect(observe(watch, 'a').identify).toBe(expected);
    }
    expect(watch.status).toBe('failed');
    expect(observe(retry(watch), 'a').identify).toBe(true);
  });
});
