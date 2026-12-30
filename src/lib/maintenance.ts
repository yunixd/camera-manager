import type { Entry, Reading } from './api';
import type { Settings } from './settings';
import { formatDateTime } from './format';

/** Broad on purpose: anything more specific is written under Other */
export const KINDS = ['Cleaning', 'Repair', 'Inspection', 'Purchase', 'Other'];

/** A reading older than this says too little about the count on a given day */
const RECENT_DAYS = 7;

/** Whole days between two "YYYY-MM-DD" dates */
function daysBetween(from: string, to: string) {
  return (Date.parse(to) - Date.parse(from)) / (24 * 60 * 60 * 1000);
}

/** The count of the last reading on or before `date`, if it is recent enough */
export function countOn(history: Reading[], model: string, date: string) {
  const reading = history
    .filter((r) => r.model === model && formatDateTime(r.time).slice(0, 10) <= date)
    .sort((a, b) => a.time - b.time)
    .at(-1);
  if (!reading) return null;
  const age = daysBetween(formatDateTime(reading.time).slice(0, 10), date);
  return age <= RECENT_DAYS ? reading.count : null;
}

/** `log` holds the entries of one camera, `current` its latest shutter count */
export function lastCleaning(log: Entry[], current: number | null, today: string) {
  const last = log
    // Entries from earlier versions say "Sensor cleaning"
    .filter((e) => (e.kind === 'Cleaning' || e.kind === 'Sensor cleaning') && e.date <= today)
    .sort((a, b) => a.date.localeCompare(b.date) || a.id - b.id)
    .at(-1);
  if (!last) return null;
  const shots = current !== null && last.count !== null ? current - last.count : null;
  return { days: daysBetween(last.date, today), shots: shots !== null && shots >= 0 ? shots : null };
}

/** The reminder to show, given what `lastCleaning` found */
export function cleaningDue(
  cleaning: ReturnType<typeof lastCleaning>,
  settings: Pick<Settings, 'remindMonths' | 'remindShots'>,
) {
  if (!cleaning) return null;
  const { remindMonths, remindShots } = settings;
  if (remindShots !== null && cleaning.shots !== null && cleaning.shots >= remindShots) {
    return `Time to clean: ${cleaning.shots.toLocaleString('en-US')} shots since the last cleaning.`;
  }
  // An average month
  if (remindMonths !== null && cleaning.days >= Math.round(remindMonths * 30.44)) {
    return `Time to clean: the last cleaning was ${cleaning.days} days ago.`;
  }
  return null;
}
