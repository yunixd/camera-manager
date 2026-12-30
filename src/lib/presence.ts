import type { CommandError } from './api';

/** Identifying can fail while macOS is still looking at a new camera */
const ATTEMPTS = 3;

export interface Watch {
  id: string | null;
  status: 'none' | 'connecting' | 'ready' | 'failed';
  model: string;
  error: CommandError | null;
  attempts: number;
}

export const noCamera: Watch = { id: null, status: 'none', model: '', error: null, attempts: 0 };

/** What to do after seeing which camera is plugged in */
export function observe(watch: Watch, id: string | null) {
  const lost = watch.id !== null && watch.id !== id;
  let next = watch;
  if (id === null) next = noCamera;
  else if (id !== watch.id) next = { ...noCamera, id, status: 'connecting' };
  return { watch: next, identify: next.status === 'connecting', lost };
}

/** The device list could not be read, so nothing is known to be attached */
export function unreadable(watch: Watch, error: CommandError) {
  const next: Watch = { ...noCamera, status: 'failed', error };
  return { watch: next, lost: watch.id !== null };
}

export function identified(watch: Watch, model: string): Watch {
  return { ...watch, status: 'ready', model, error: null };
}

export function failed(watch: Watch, error: CommandError): Watch {
  const attempts = watch.attempts + 1;
  const status = attempts < ATTEMPTS ? 'connecting' : 'failed';
  return { ...watch, status, error, attempts };
}

export function retry(watch: Watch): Watch {
  return { ...watch, status: 'connecting', error: null, attempts: 0 };
}
