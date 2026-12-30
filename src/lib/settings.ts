export type Settings = {
  /** Set the camera clock to the computer's while reading */
  clockSync: boolean;
  /** null turns that reminder off */
  remindMonths: number | null;
  remindShots: number | null;
};

export const DEFAULTS: Settings = { clockSync: true, remindMonths: 6, remindShots: 5000 };

const KEY = 'settings';

const amount = (value: unknown, fallback: number | null) =>
  value === null || (Number.isInteger(value) && (value as number) > 0)
    ? (value as number | null)
    : fallback;

export function parseSettings(text: string | null): Settings {
  let saved: Partial<Record<keyof Settings, unknown>> = {};
  try {
    saved = JSON.parse(text ?? '{}') ?? {};
  } catch {
    // Unreadable settings are only preferences: start over
  }
  return {
    clockSync: typeof saved.clockSync === 'boolean' ? saved.clockSync : DEFAULTS.clockSync,
    remindMonths: amount(saved.remindMonths, DEFAULTS.remindMonths),
    remindShots: amount(saved.remindShots, DEFAULTS.remindShots),
  };
}

export const loadSettings = () => parseSettings(localStorage.getItem(KEY));
export const storeSettings = (settings: Settings) =>
  localStorage.setItem(KEY, JSON.stringify(settings));
