import type { Reading } from './api';
import type { Settings } from './settings';

/**
 * Commonly quoted shutter ratings, by the names a camera can report. They are
 * reference values (Canon does not publish one for every body), so the user
 * can change them.
 */
const RATINGS: [number, string[]][] = [
  [100_000, ['550D', 'Kiss X4', 'REBEL T2i', '1300D', 'Kiss X80', 'REBEL T6']],
  [100_000, ['60D', '70D', '80D', '6D']],
  [150_000, ['7D', '5D Mark III']],
  [200_000, ['7D Mark II']],
  [400_000, ['1D X Mark II']],
];

export function ratedCycles(model: string): number | null {
  // A second body of the same model is numbered "(2)"
  const name = model
    .replace(/^Canon (EOS )?/i, '')
    .replace(/ \(\d+\)$/, '')
    .toLowerCase();
  const found = RATINGS.find(([, names]) => names.some((n) => n.toLowerCase() === name));
  return found ? found[0] : null;
}

const DAY = 24 * 60 * 60;
/** A shorter record says too little about the usual pace */
const MIN_DAYS = 7;

/** `history` holds the readings of one camera, oldest first. */
export function forecast(history: Reading[], rated: number) {
  const first = history.at(0);
  const last = history.at(-1);
  if (!first || !last) return { used: 0, yearsLeft: null, reachedAt: null };
  const days = (last.time - first.time) / DAY;
  const shots = last.count - first.count;
  const yearsLeft =
    days >= MIN_DAYS && shots > 0 ? Math.max(rated - last.count, 0) / (shots / days) / 365 : null;
  const reachedAt = yearsLeft === null ? null : last.time + yearsLeft * 365 * DAY;
  return { used: last.count / rated, yearsLeft, reachedAt };
}

/** When the user put the count back to zero, and what it was then */
export type Replacement = { time: number; count: number };

/**
 * The readings of the shutter now in the camera, and the count it started at.
 * A count that goes down means the counter was reset; otherwise a replacement
 * entered by the user says where to count from. `history` holds one camera.
 */
export function currentShutter(history: Reading[], replaced: Replacement | null) {
  let reset = 0;
  history.forEach((r, i) => {
    if (i && r.count < history[i - 1].count) reset = i;
  });
  if (!replaced || (reset && history[reset].time >= replaced.time)) {
    return { readings: history.slice(reset), base: 0 };
  }
  return { readings: history.filter((r) => r.time >= replaced.time), base: replaced.count };
}

const replacedKey = (model: string) => `shutter-replaced:${model}`;

export function loadReplaced(model: string): Replacement | null {
  try {
    return JSON.parse(localStorage.getItem(replacedKey(model)) ?? 'null');
  } catch {
    return null;
  }
}

export function storeReplaced(model: string, replaced: Replacement | null) {
  if (replaced) localStorage.setItem(replacedKey(model), JSON.stringify(replaced));
  else localStorage.removeItem(replacedKey(model));
}

const ratedKey = (model: string) => `rated-cycles:${model}`;

/** The rating the user entered for this camera, or the reference one */
export function loadRated(model: string): number | null {
  const own = Number(localStorage.getItem(ratedKey(model)));
  return own > 0 ? own : ratedCycles(model);
}

/** A value that is not positive goes back to the reference rating */
export function storeRated(model: string, value: number) {
  if (value > 0) localStorage.setItem(ratedKey(model), String(value));
  else localStorage.removeItem(ratedKey(model));
}

type Limits = Pick<Settings, 'batteryAlert' | 'cardAlert'>;

export function lowBattery(battery: string | null, at: Limits['batteryAlert']) {
  if (battery === null || at === null) return false;
  return (battery === 'Low' ? 0 : parseInt(battery, 10)) <= at;
}

export function lowCard(free: number | null, total: number | null, below: Limits['cardAlert']) {
  return below !== null && free !== null && total !== null && total > 0 && free / total < below / 100;
}

export function alerts(
  battery: string | null,
  free: number | null,
  total: number | null,
  { batteryAlert, cardAlert }: Limits,
) {
  const found: string[] = [];
  if (lowBattery(battery, batteryAlert)) found.push('Battery low');
  if (lowCard(free, total, cardAlert)) found.push('Card almost full');
  return found;
}
