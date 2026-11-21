/*
 * The Notes of the mock (#384), like `note.rs` in the kernel and `notes.rs` in the
 * orchestrator: each note a Project Record of its own, `notes/<id>.json`, with the prefix and
 * counter `note`. The mock keeps them in the state of the project, so Rückgängig and the
 * branches take them along.
 */

import type { Note } from "../BackendClient";
import type { JsonValue } from "../bindings";
import {
  changedTo,
  highestNumber,
  invalid,
  numberedId,
  type MockChange,
  type MockProjectState,
} from "./MockProject";

/** The ID prefix of a Note and its counter. */
export const NOTE_PREFIX = "note";

/** The Notes of `state`, by ID. */
export function notes(state: MockProjectState): readonly Note[] {
  return state.notes ?? [];
}

/** Path of the record of the note `id`, as the kernel writes it. */
export function noteRecordPath(id: string): string {
  return `notes/${id}.json`;
}

/** The note `note` as the kernel compares its record. */
export function noteRecord({ title, text, author, created }: Note): JsonValue {
  return { title, text, author, created };
}

/**
 * The note `id` of its record `record` as {@link noteRecord} gives it, e.g. as the merge
 * (#384) makes it; a field the record lacks is empty.
 */
export function noteOf(id: string, record: JsonValue): Note {
  const fields = record as Partial<Record<"title" | "text" | "author" | "created", string>>;
  return {
    id,
    title: fields.title ?? "",
    text: fields.text ?? "",
    author: fields.author ?? "",
    created: fields.created ?? "",
  };
}

/**
 * „Notiz anlegen“ like the core: a new note with `title` and `text` by `author` at `created`
 * (RFC 3339 in UTC), the next ID of the counter `note`. A title of only spaces is an invalid
 * change, in the kernel's words.
 */
export function createNote(
  title: string,
  text: string,
  author: string,
  created: string,
): MockChange {
  return (state, numbers) => {
    if (title.trim() === "") {
      return invalid("invalid change: a note needs a title");
    }
    const all = notes(state);
    const number =
      highestNumber(
        all.map(({ id }) => id),
        NOTE_PREFIX,
        numbers.note ?? 0,
      ) + 1;
    const note: Note = { id: numberedId(NOTE_PREFIX, number), title, text, author, created };
    return changedTo({ ...state, notes: [...all, note] }, { numbers: { note: number } });
  };
}

/**
 * „Notiz ändern“ like the core: the note `id` gets `title` and `text`, author and creation
 * stay. An ID that is no note and an empty title are an invalid change.
 */
export function changeNote(id: string, title: string, text: string): MockChange {
  return (state) => {
    const all = notes(state);
    if (!all.some((note) => note.id === id)) {
      return invalid(`invalid change: ${id} is no note`);
    }
    if (title.trim() === "") {
      return invalid("invalid change: a note needs a title");
    }
    return changedTo({
      ...state,
      notes: all.map((note) => (note.id === id ? { ...note, title, text } : note)),
    });
  };
}

/** „Notiz löschen“ like the core: removes the note `id`; an ID that is no note is invalid. */
export function deleteNote(id: string): MockChange {
  return (state) => {
    const all = notes(state);
    if (!all.some((note) => note.id === id)) {
      return invalid(`invalid change: ${id} is no note`);
    }
    return changedTo({ ...state, notes: all.filter((note) => note.id !== id) });
  };
}
