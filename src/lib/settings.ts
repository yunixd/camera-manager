import { setTheme } from '@tauri-apps/api/app';

export const APPEARANCES = ['system', 'light', 'dark'] as const;
/** Battery levels to warn at; 0 means only when the camera says "Low" */
export const BATTERY_ALERTS = [0, 25, 50] as const;
export const CARD_ALERTS = [5, 10, 20] as const;

export type Settings = {
  appearance: (typeof APPEARANCES)[number];
  /** Read a camera as soon as it is connected */
  readOnConnect: boolean;
  /** Set the camera clock to the computer's while reading */
  clockSync: boolean;
  /** Warn at this battery level or below; null turns the warning off */
  batteryAlert: (typeof BATTERY_ALERTS)[number] | null;
  /** Warn below this share of free space, in percent; null turns it off */
  cardAlert: (typeof CARD_ALERTS)[number] | null;
  /** null turns that reminder off */
  remindMonths: number | null;
  remindShots: number | null;
};

export const DEFAULTS: Settings = {
  appearance: 'system',
  readOnConnect: true,
  clockSync: true,
  batteryAlert: 25,
  cardAlert: 10,
  remindMonths: 6,
  remindShots: 5000,
};

const KEY = 'settings';

const amount = (value: unknown, fallback: number | null) =>
  value === null || (Number.isInteger(value) && (value as number) > 0)
    ? (value as number | null)
    : fallback;

const oneOf = <T>(value: unknown, choices: readonly T[], fallback: T) =>
  choices.includes(value as T) ? (value as T) : fallback;

const flag = (value: unknown, fallback: boolean) =>
  typeof value === 'boolean' ? value : fallback;

export function parseSettings(text: string | null): Settings {
  let saved: Partial<Record<keyof Settings, unknown>> = {};
  try {
    saved = JSON.parse(text ?? '{}') ?? {};
  } catch {
    // Unreadable settings are only preferences: start over
  }
  return {
    appearance: oneOf(saved.appearance, APPEARANCES, DEFAULTS.appearance),
    readOnConnect: flag(saved.readOnConnect, DEFAULTS.readOnConnect),
    clockSync: flag(saved.clockSync, DEFAULTS.clockSync),
    batteryAlert: oneOf(saved.batteryAlert, [...BATTERY_ALERTS, null], DEFAULTS.batteryAlert),
    cardAlert: oneOf(saved.cardAlert, [...CARD_ALERTS, null], DEFAULTS.cardAlert),
    remindMonths: amount(saved.remindMonths, DEFAULTS.remindMonths),
    remindShots: amount(saved.remindShots, DEFAULTS.remindShots),
  };
}

export const loadSettings = () => parseSettings(localStorage.getItem(KEY));
export const storeSettings = (settings: Settings) =>
  localStorage.setItem(KEY, JSON.stringify(settings));

/** Applies to every window, including the title bar */
export const applyAppearance = (appearance: Settings['appearance']) =>
  setTheme(appearance === 'system' ? null : appearance);
