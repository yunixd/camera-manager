import { describe, expect, it } from 'vitest';
import { historyCsv } from './csv';

describe('history CSV', () => {
  it('has one row per reading with the local date', () => {
    const time = new Date(2026, 11, 30, 9, 5).getTime() / 1000;
    const csv = historyCsv([{ time, count: 6571, model: 'Canon EOS Kiss X4' }]);
    expect(csv).toBe('date,shutter_count,model\n2026-12-30 09:05,6571,Canon EOS Kiss X4\n');
  });

  it('quotes a model name that would break the columns', () => {
    const csv = historyCsv([{ time: 0, count: 1, model: 'A, "B"' }]);
    expect(csv).toContain(',1,"A, ""B"""\n');
  });
});
