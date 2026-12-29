import { useEffect, useRef, useState } from "react";

import type { Note, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { usePanelToggle } from "../layout/PanelSwitches";
import { SymbolButton } from "../layout/SymbolButton";
import { parseReferences, useReferenceIndex, type ReferenceIndex } from "./AiReferences";
import { createdIds, type ChangeHandler } from "./Changes";
import { ReferenceSuggestions, ReferenceText, useReferenceField } from "./References";
import {
  useCurrentSelectionTarget,
  type SelectionTarget,
  type SelectionTargets,
} from "./SelectionTarget";
import "./NotesPanel.css";

/** The id of the panel „Notizblock“ (#384) with the layout contract. */
export const NOTES_PANEL = "notes";

/** The title of the panel „Notizblock“. */
export const NOTES_TITLE = "Notizblock";

/**
 * The button *Notizblock* in the head of a view in the Compare Mode (#396), a symbol with its
 * tooltip: pressed while the panel is shown, a click shows or hides it, like its switch in the
 * title bar.
 */
export function NotesSwitch() {
  const { shown, toggle } = usePanelToggle(NOTES_PANEL);
  return (
    <SymbolButton
      icon="notes"
      name={NOTES_TITLE}
      title="Notizblock ein- und ausblenden"
      pressed={shown}
      size={16}
      className="btn view-head-symbol"
      onClick={toggle}
    />
  );
}

/**
 * The panel „Notizblock“ (#384): the notes of the project as a list and an editor for the
 * title and the text of the one chosen. It loads the notes anew with every new `project`,
 * e.g. after „Notiz anlegen“ or Rückgängig. The editor keeps what is typed in the field and
 * saves it when the field is left, so one change of a note is one Undo Step, not one per
 * letter. „Neue Notiz“ creates a note and chooses it, „Löschen“ removes the chosen one. A
 * `#` reference in the text (#396) is a button that selects its component in the view shown
 * (`targets`), and `@` in the field of the text opens the list of the components.
 */
export function NotesPanel({
  project,
  targets,
  handleChange,
}: {
  project: ProjectState;
  targets: SelectionTargets;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const index = useReferenceIndex(project);
  const target = useCurrentSelectionTarget(targets);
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

  // While the core creates or deletes a note, another click sends nothing.
  const sending = useRef(false);

  async function once(work: () => Promise<void>) {
    if (sending.current) {
      return;
    }
    sending.current = true;
    try {
      await work();
    } finally {
      sending.current = false;
    }
  }

  const create = () =>
    once(async () => {
      const result = await backend.createNote("Neue Notiz", "");
      handleChange(result);
      const [id] = createdIds(result);
      if (id !== undefined) {
        setChosen(id);
      }
    });

  const remove = (id: string) =>
    once(async () => {
      const result = await backend.deleteNote(id);
      if (handleChange(result) === "accepted") {
        // Another note may have been chosen meanwhile.
        setChosen((now) => (now === id ? null : now));
      }
    });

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
      {note === null ? null : <NoteEditor note={note} index={index} target={target} handleChange={handleChange} />}
    </div>
  );
}

/**
 * The editor of `note`: a field for the title and one for the text, each saved when it is
 * left and only if it differs from the note; the answer of the core goes to `handleChange`.
 * The fields follow the note when it changes from outside, e.g. with Rückgängig; when the
 * core refuses a change (an empty title), they show the note again. Below the text field the
 * references in it are shown as buttons that select their component in `target`.
 */
function NoteEditor({
  note,
  index,
  target,
  handleChange,
}: {
  note: Note;
  index: ReferenceIndex;
  target: SelectionTarget | null;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const [title, setTitle] = useState(note.title);
  const [text, setText] = useState(note.text);
  // Only the components after `@` (Story 55), unlike the chat with the AI.
  const list = useReferenceField(index, text, setText, { componentsOnly: true });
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
          ref={list.field}
          className="field-input"
          rows={8}
          value={text}
          placeholder="@ für Verweise auf Bauteile"
          {...list.aria("note-suggestions")}
          onChange={(event) =>
            list.change(
              event.target.value,
              event.target.selectionStart ?? event.target.value.length,
            )
          }
          onSelect={(event) => list.onSelect(event.currentTarget.selectionStart)}
          onKeyDown={(event) => void list.onKeyDown(event)}
          onBlur={() => void save()}
        />
      </label>
      <ReferenceSuggestions id="note-suggestions" list={list} />
      {parseReferences(text).length === 0 ? null : (
        <p className="note-editor-references" aria-label="Verweise im Text">
          <ReferenceText text={text} index={index} target={target} />
        </p>
      )}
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
