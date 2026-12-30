import type { Reading } from './api';
import { formatDateTime } from './format';

function field(value: string) {
  return /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
}

export function historyCsv(history: Reading[]) {
  const rows = history.map((r) => [formatDateTime(r.time), r.count, field(r.model)].join(','));
  return ['date,shutter_count,model', ...rows, ''].join('\n');
}
