import { describe, expect, it } from 'vitest';
import { clearSentNote, loadDraft, saveDraft, type Drafts } from './drafts';

const empty = { date: '2026-12-30', kind: 'Sensor cleaning', note: '' };

describe('maintenance drafts', () => {
  it('starts with an empty form', () => {
    expect(loadDraft(new Map(), 'A', empty)).toEqual(empty);
  });

  it('keeps what was typed for each camera model', () => {
    const drafts: Drafts = new Map();
    saveDraft(drafts, 'A', { ...empty, note: 'half typed' });
    saveDraft(drafts, 'B', { ...empty, kind: 'Repair' });
    expect(loadDraft(drafts, 'A', empty).note).toBe('half typed');
    expect(loadDraft(drafts, 'B', empty)).toEqual({ ...empty, kind: 'Repair' });
  });

  it('clears the note that was added, but not one typed since', () => {
    const drafts: Drafts = new Map();
    saveDraft(drafts, 'A', { ...empty, note: 'sent ' });
    clearSentNote(drafts, 'A', 'sent');
    expect(loadDraft(drafts, 'A', empty).note).toBe('');
    saveDraft(drafts, 'A', { ...empty, note: 'newer' });
    clearSentNote(drafts, 'A', 'sent');
    expect(loadDraft(drafts, 'A', empty).note).toBe('newer');
  });

  it('is not changed by edits to a loaded form', () => {
    const drafts: Drafts = new Map();
    saveDraft(drafts, 'A', empty);
    loadDraft(drafts, 'A', empty).note = 'not saved';
    expect(loadDraft(drafts, 'A', empty).note).toBe('');
  });
});
