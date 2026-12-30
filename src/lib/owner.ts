import type { Owner } from './api';

export type OwnerForm = { [K in keyof Owner]: string };

/** The camera only holds plain ASCII, so there is no © sign */
export function copyrightFor(name: string, year: number) {
  const who = name.trim();
  return who ? `Copyright (C) ${year} ${who}` : '';
}

/** The fields to write, or null if there are none. Unreported fields stay untouched. */
export function changes(stored: Owner, form: OwnerForm): Owner | null {
  const changed = (key: keyof Owner) =>
    stored[key] !== null && form[key] !== stored[key] ? form[key] : null;
  const change = {
    name: changed('name'),
    artist: changed('artist'),
    copyright: changed('copyright'),
  };
  return Object.values(change).some((v) => v !== null) ? change : null;
}
