import { describe, expect, it, vi } from 'vitest';
import { formatDateTime, formatSize, niceTicks } from './format';
import { createQueue } from './queue';

describe('format', () => {
  it('shows file sizes in megabytes', () => {
    expect(formatSize(23_225_945)).toBe('23.2 MB');
  });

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

describe('queue', () => {
  const tick = () => new Promise((resolve) => setTimeout(resolve));

  it('runs one job at a time, newest first, and drops withdrawn ones', async () => {
    const started: string[] = [];
    let finish = () => {};
    const job = (name: string) => () => {
      started.push(name);
      return new Promise<void>((resolve) => (finish = resolve));
    };
    const queue = createQueue();
    queue.add(job('a'));
    queue.add(job('b'));
    const withdraw = queue.add(job('c'));
    queue.add(job('d'));
    await tick();
    expect(started).toEqual(['a']);
    withdraw();
    finish();
    await tick();
    finish();
    await tick();
    expect(started).toEqual(['a', 'd', 'b']);
  });

  it('keeps going after a job fails', async () => {
    const queue = createQueue();
    const next = vi.fn(async () => {});
    queue.add(async () => {
      throw new Error('no thumbnail');
    });
    queue.add(next);
    await tick();
    await tick();
    expect(next).toHaveBeenCalled();
  });
});
