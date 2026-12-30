import type { BackendClient, Note } from "../backend/BackendClient";

/*
 * The drafts of the Notizblock (#502, #600): what is typed into the fields of a note, from the
 * first letter until the note of the project has it. They live outside the panel, for the
 * session, so that they are still there after another note, the panel closed or another project
 * opened. The fields show the draft, so an answer of the core never takes typed text away.
 */

/** The fields of a note that can be typed into. */
export type NoteFields = Pick<Note, "title" | "text">;

/** One saving sent to the core: its fields, and whether the core has accepted it. */
interface Saving {
  readonly fields: NoteFields;
  accepted: boolean;
}

/** What is typed into a note and not yet in the note of the project. */
export interface NoteDraft {
  readonly typed: NoteFields;
  /** The fields of the note `typed` was typed over. */
  readonly stored: NoteFields;
  /** The savings the loaded note does not show yet, the oldest first. */
  readonly sent: readonly Saving[];
}

export type NoteDrafts = Map<string, NoteDraft>;

const DRAFTS = new WeakMap<BackendClient, NoteDrafts>();

export function draftsOf(backend: BackendClient): NoteDrafts {
  const drafts = DRAFTS.get(backend) ?? new Map<string, NoteDraft>();
  DRAFTS.set(backend, drafts);
  return drafts;
}

/** The key of the draft of `note` of the project in `folder`. */
export function draftKey(folder: string, note: Note): string {
  // With its time: a new note may get the ID of a deleted one.
  return [folder, note.id, note.created].join("\n");
}

function fieldsOf({ title, text }: NoteFields): NoteFields {
  return { title, text };
}

function same(a: NoteFields, b: NoteFields): boolean {
  return a.title === b.title && a.text === b.text;
}

/** Puts `typed` into the draft of `note`. */
export function typeInto(
  drafts: NoteDrafts,
  key: string,
  note: Note,
  typed: Partial<NoteFields>,
): void {
  const draft = drafts.get(key) ?? { typed: fieldsOf(note), stored: fieldsOf(note), sent: [] };
  drafts.set(key, { ...draft, typed: { ...draft.typed, ...typed } });
}

/**
 * The saving the draft under `key` needs, noted as sent; `null` if the note has what is typed
 * or will have it with the last saving on its way.
 */
export function startSaving(drafts: NoteDrafts, key: string): Saving | null {
  const draft = drafts.get(key);
  if (draft === undefined || same(draft.typed, draft.sent.at(-1)?.fields ?? draft.stored)) {
    return null;
  }
  const saving: Saving = { fields: draft.typed, accepted: false };
  drafts.set(key, { ...draft, sent: [...draft.sent, saving] });
  return saving;
}

/**
 * The core refused `saving`: what is typed stays for a later one (#502). Only an empty title,
 * which no note has, gives way to the stored one.
 */
export function savingRefused(drafts: NoteDrafts, key: string, saving: Saving): void {
  const draft = drafts.get(key);
  if (draft === undefined) {
    return;
  }
  const { title } = draft.typed;
  const emptied = title.trim() === "" && title === saving.fields.title;
  drafts.set(key, {
    ...draft,
    typed: emptied ? { ...draft.typed, title: draft.stored.title } : draft.typed,
    sent: draft.sent.filter((sent) => sent !== saving),
  });
}

/**
 * Brings the draft under `key` up to the `note` just loaded. If the note shows a saving of the
 * draft, what was typed since stays. If it changed otherwise, e.g. with Rückgängig, the fields
 * that changed follow it. Once the note has all that is typed, the draft is gone.
 */
export function noteLoaded(drafts: NoteDrafts, key: string, note: Note): void {
  const draft = drafts.get(key);
  if (draft === undefined) {
    return;
  }
  // The note has every accepted saving; it may already have one whose answer is on its way.
  const accepted = draft.sent.map((saving) => saving.accepted).lastIndexOf(true);
  if (accepted === -1 && same(note, draft.stored)) {
    return;
  }
  const shown = draft.sent.findIndex(
    ({ fields }, index) => index >= accepted && same(fields, note),
  );
  const saved = draft.sent[accepted]?.fields;
  const follow = (field: keyof NoteFields): string => {
    // After an accepted saving, a field typed into since then keeps that, the other follows.
    const keeps =
      saved === undefined
        ? note[field] === draft.stored[field]
        : draft.typed[field] !== saved[field];
    return keeps ? draft.typed[field] : note[field];
  };
  const typed = shown === -1 ? { title: follow("title"), text: follow("text") } : draft.typed;
  const sent = draft.sent.slice(Math.max(shown, accepted) + 1);
  if (sent.length === 0 && same(typed, note)) {
    drafts.delete(key);
  } else {
    drafts.set(key, { typed, stored: fieldsOf(note), sent });
  }
}
