import { useEffect, useState } from "react";

import type { Note, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import { createdIds, type ChangeHandler } from "./Changes";
import "./NotesPanel.css";

/** The id of the panel „Notizblock“ (#384) with the layout contract. */
export const NOTES_PANEL = "notes";

/** The title of the panel „Notizblock“. */
export const NOTES_TITLE = "Notizblock";

/**
 * The panel „Notizblock“ (#384): the notes of the project as a list and an editor for the
 * title and the text of the one chosen. It loads the notes anew with every new `project`,
 * e.g. after „Notiz anlegen“ or Rückgängig. The editor keeps what is typed in the field and
 * saves it when the field is left, so one change of a note is one Undo Step, not one per
 * letter. „Neue Notiz“ creates a note and chooses it, „Löschen“ removes the chosen one.
 */
export function NotesPanel({
  project,
  handleChange,
}: {
  project: ProjectState;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  // `null` until loaded; a failed load shows nothing.
  const [notes, setNotes] = useState<readonly Note[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    void backend.notes().then((result) => {
      if (current && result.status === "ok") {
        setNotes(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project]);

  async function create() {
    const result = await backend.createNote("Neue Notiz", "");
    handleChange(result);
    const [id] = createdIds(result);
    if (id !== undefined) {
      setChosen(id);
    }
  }

  async function remove(id: string) {
    const result = await backend.deleteNote(id);
    if (handleChange(result) === "accepted") {
      setChosen(null);
    }
  }

  if (notes === null) {
    return null;
  }
  const note = notes.find(({ id }) => id === chosen) ?? null;
  return (
    <div className="notes">
      <div className="notes-bar">
        <SymbolButton icon="new-note" name="Neue Notiz" size={16} onClick={() => void create()} />
        {note === null ? null : (
          <SymbolButton
            icon="delete"
            name="Löschen"
            size={16}
            onClick={() => void remove(note.id)}
          />
        )}
      </div>
      {notes.length === 0 ? (
        <p className="notes-empty">Keine Notizen.</p>
      ) : (
        <ul className="notes-list">
          {notes.map(({ id, title }) => (
            <li key={id} aria-label={id}>
              <button
                type="button"
                className="notes-item"
                aria-pressed={id === chosen}
                onClick={() => setChosen(id)}
              >
                <span className="notes-item-id">{id}</span>
                {" · "}
                <span className="notes-item-title">{title}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {note === null ? null : <NoteEditor note={note} handleChange={handleChange} />}
    </div>
  );
}

/**
 * The editor of `note`: a field for the title and one for the text, each saved when it is
 * left and only if it differs from the note; the answer of the core goes to `handleChange`.
 * The fields follow the note when it changes from outside, e.g. with Rückgängig; when the
 * core refuses a change (an empty title), they show the note again.
 */
function NoteEditor({ note, handleChange }: { note: Note; handleChange: ChangeHandler }) {
  const backend = useBackend();
  const [title, setTitle] = useState(note.title);
  const [text, setText] = useState(note.text);
  // Each field follows its stored value, not the other one: leaving the title for the text
  // must not take the text being typed away.
  useEffect(() => setTitle(note.title), [note.id, note.title]);
  useEffect(() => setText(note.text), [note.id, note.text]);

  async function save() {
    if (title === note.title && text === note.text) {
      return;
    }
    const result = await backend.changeNote(note.id, title, text);
    if (handleChange(result) !== "accepted") {
      setTitle(note.title);
      setText(note.text);
    }
  }

  return (
    <div className="note-editor">
      <label className="field">
        <span className="field-label">Titel</span>
        <input
          className="field-input"
          value={title}
          onChange={(event) => setTitle(event.target.value)}
          onBlur={() => void save()}
        />
      </label>
      <label className="field">
        <span className="field-label">Text</span>
        <textarea
          className="field-input"
          rows={8}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onBlur={() => void save()}
        />
      </label>
      <p className="note-editor-meta">
        {note.author} · <time dateTime={note.created}>{shownTime(note.created)}</time>
      </p>
    </div>
  );
}

/** `time` (RFC 3339 in UTC) as the panel shows it, in local time, e.g. „19.11.26, 11:12“. */
function shownTime(time: string): string {
  const date = new Date(time);
  return Number.isNaN(date.getTime())
    ? time
    : date.toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" });
}
