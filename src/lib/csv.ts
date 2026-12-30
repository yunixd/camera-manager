import type { Entry, Reading } from './api';
import { formatDateTime } from './format';

function field(value: string) {
  return /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
}

export function historyCsv(history: Reading[]) {
  const rows = history.map((r) => [formatDateTime(r.time), r.count, field(r.model)].join(','));
  return ['date,shutter_count,model', ...rows, ''].join('\n');
}

export function maintenanceCsv(log: Entry[]) {
  const rows = [...log]
    .sort((a, b) => a.date.localeCompare(b.date) || a.id - b.id)
    .map((e) => [e.date, field(e.kind), field(e.note), e.count ?? '', field(e.model)].join(','));
  return ['date,kind,note,shutter_count,model', ...rows, ''].join('\n');
}
