import { invoke } from '@tauri-apps/api/core';

export interface Reading {
  time: number;
  count: number;
  model: string;
}

export interface Entry {
  id: number;
  model: string;
  date: string;
  kind: string;
  note: string;
  /** Shutter count at the time, if known */
  count: number | null;
}

export interface ShutterResult {
  model: string;
  /** Only the end of the number, the rest hidden */
  serial: string | null;
  firmware: string | null;
  count: number | null;
  history: Reading[];
  warning: string | null;
  battery: string | null;
  lens: string | null;
  free: number | null;
  total: number | null;
  clock: { status: 'synced' | 'unavailable' | 'failed'; drift: number; message: string | null };
}

export interface CommandError {
  kind: 'busy' | 'noCamera' | 'cancelled' | 'other';
  message: string;
}

export function asError(e: unknown): CommandError {
  return typeof e === 'object' && e !== null && 'kind' in e
    ? (e as CommandError)
    : { kind: 'other', message: String(e) };
}

export const readShutter = (syncClock: boolean) =>
  invoke<ShutterResult>('read_shutter', {
    utcOffset: -new Date().getTimezoneOffset() * 60,
    syncClock,
  });
export const getHistory = () => invoke<Reading[]>('get_history');
export const attachedCamera = () => invoke<string | null>('attached_camera');
export const identifyCamera = () => invoke<string>('identify_camera');
export const getMaintenance = () => invoke<Entry[]>('get_maintenance');
export const addMaintenance = (
  model: string,
  date: string,
  kind: string,
  note: string,
  count: number | null,
) => invoke<Entry[]>('add_maintenance', { model, date, kind, note, count });
export const updateMaintenance = (
  id: number,
  model: string,
  date: string,
  kind: string,
  note: string,
  count: number | null,
) => invoke<Entry[]>('update_maintenance', { id, model, date, kind, note, count });
export const removeMaintenance = (id: number) => invoke<Entry[]>('remove_maintenance', { id });
export const saveCsv = (path: string, contents: string) =>
  invoke<void>('save_csv', { path, contents });

/** Null: the camera does not report the field (or, when writing, leave it) */
export interface Owner {
  name: string | null;
  artist: string | null;
  copyright: string | null;
}

export const readOwner = () => invoke<Owner>('read_owner');
export const writeOwner = (camera: string, change: Owner) =>
  invoke<Owner>('write_owner', { camera, change });
