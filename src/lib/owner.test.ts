import { describe, expect, it } from 'vitest';
import { changes, copyrightFor } from './owner';

const stored = { name: '', artist: 'Old', copyright: null };

describe('owner fields', () => {
  it('writes a copyright line in plain letters', () => {
    expect(copyrightFor(' Ann Lee ', 2026)).toBe('Copyright (C) 2026 Ann Lee');
    expect(copyrightFor('', 2026)).toBe('');
  });

  it('sends only what was changed', () => {
    expect(changes(stored, { name: 'Ann', artist: 'Old', copyright: '' })).toEqual({
      name: 'Ann',
      artist: null,
      copyright: null,
    });
  });

  it('has nothing to send when nothing changed', () => {
    expect(changes(stored, { name: '', artist: 'Old', copyright: '' })).toBeNull();
  });
});
