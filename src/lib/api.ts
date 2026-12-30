import { invoke } from '@tauri-apps/api/core';

export interface Reading {
  time: number;
  count: number;
  model: string;
}

export interface ShutterResult {
  model: string;
  count: number | null;
  history: Reading[];
  warning: string | null;
  battery: string | null;
  free: number | null;
  total: number | null;
}

export interface Photo {
  id: number;
  name: string;
  size: number;
}

export interface ShootingInfo {
  takenAt: string | null;
  aperture: string | null;
  shutterSpeed: string | null;
  iso: number | null;
  orientation: number | null;
}

export interface CommandError {
  kind: 'busy' | 'noCamera' | 'stale' | 'cancelled' | 'other';
  message: string;
}

export function asError(e: unknown): CommandError {
  return typeof e === 'object' && e !== null && 'kind' in e
    ? (e as CommandError)
    : { kind: 'other', message: String(e) };
}

export const readShutter = () => invoke<ShutterResult>('read_shutter');
export const getHistory = () => invoke<Reading[]>('get_history');
export const listPhotos = () => invoke<Photo[]>('list_photos');
export const thumbnail = (id: number) => invoke<ArrayBuffer>('thumbnail', { id });
export const shootingInfo = (id: number) => invoke<ShootingInfo>('shooting_info', { id });
export const attachedCamera = () => invoke<string | null>('attached_camera');
export const identifyCamera = () => invoke<string>('identify_camera');
export const preview = (id: number) => invoke<ArrayBuffer>('preview', { id });
export const saveCsv = (path: string, contents: string) =>
  invoke<void>('save_csv', { path, contents });
export const cancel = () => invoke<void>('cancel');
