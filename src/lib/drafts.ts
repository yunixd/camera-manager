import type { Entry } from './api';

/** What is in the maintenance form but not yet added */
export type Draft = { date: string; kind: string; note: string };

/** The entry being edited, by camera model */
export type Edits = Map<string, Draft & { entry: Entry }>;

/** Drafts by camera model, so that switching cameras does not lose one */
export type Drafts = Map<string, Draft>;

export function loadDraft(drafts: Drafts, model: string, empty: Draft): Draft {
  return { ...(drafts.get(model) ?? empty) };
}

export function saveDraft(drafts: Drafts, model: string, draft: Draft) {
  drafts.set(model, { ...draft });
}

/** Called once a note is in the log. A note typed since then is kept. */
export function clearSentNote(drafts: Drafts, model: string, sent: string) {
  const draft = drafts.get(model);
  if (draft && draft.note.trim() === sent) drafts.set(model, { ...draft, note: '' });
}
