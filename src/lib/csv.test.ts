import { describe, expect, it } from 'vitest';
import { historyCsv, maintenanceCsv } from './csv';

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

describe('maintenance CSV', () => {
  const entry = { id: 1, model: 'A', date: '2026-12-02', kind: 'Cleaning', note: '', count: 100 };

  it('has one row per entry, oldest first', () => {
    const other = { ...entry, id: 2, date: '2026-12-01', kind: 'Other', note: 'Grip, new', count: null };
    expect(maintenanceCsv([entry, other])).toBe(
      'date,kind,note,shutter_count,model\n2026-12-01,Other,"Grip, new",,A\n2026-12-02,Cleaning,,100,A\n',
    );
  });
});
