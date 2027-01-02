import { memo, useReducer, useRef, useState } from "react";

import type { Note } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { usePanelToggle } from "../layout/PanelSwitches";
import { SymbolButton } from "../layout/SymbolButton";
import { useAnswerEffect, useProject } from "../project/ProjectContext";
import { parseReferences, useReferenceIndex, type ReferenceIndex } from "./AiReferences";
import { createdIds, type ChangeHandler } from "./Changes";
import {
  draftKey,
  draftsOf,
  noteLoaded,
  savingRefused,
  startSaving,
  typeInto,
  type NoteFields,
} from "./NoteDrafts";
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
 * title and the text of the one chosen. It loads the notes anew whenever they may have changed,
 * e.g. after „Notiz anlegen“ or Rückgängig. What is typed is kept as the draft of the note
 * (see `NoteDrafts.ts`) and saved when the field is left, so one change of a note is one Undo
 * Step, not one per letter. „Neue Notiz“ creates a note and chooses it, „Löschen“ removes the
 * chosen one. A `#` reference in the text (#396) is a button that selects its component in the view shown
 * (`targets`), and `@` in the field of the text opens the list of the components.
 */
export const NotesPanel = memo(function NotesPanel({
  targets,
  handleChange,
}: {
  targets: SelectionTargets;
  handleChange: ChangeHandler;
}) {
  const backend = useBackend();
  const index = useReferenceIndex();
  const target = useCurrentSelectionTarget(targets);
  // `null` until loaded; a failed load shows nothing and is tried again with the next state.
  const [notes, setNotes] = useState<readonly Note[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const folder = useProject((project) => project.folder);
  const drafts = draftsOf(backend);
  const [, showDrafts] = useReducer((count: number) => count + 1, 0);
  // The note typed into whose field is not left yet.
  const typing = useRef<Note | null>(null);

  useAnswerEffect(["notes"], (failed) => {
    let current = true;
    void backend.notes().then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        for (const note of result.data) {
          noteLoaded(drafts, draftKey(folder, note), note);
        }
        setNotes(result.data);
      } else {
        failed();
      }
    });
    return () => {
      current = false;
    };
  }, [backend, folder, drafts]);

  function type(note: Note, typed: Partial<NoteFields>) {
    typing.current = note;
    typeInto(drafts, draftKey(folder, note), note, typed);
    showDrafts();
  }

  /** Saves what is typed into `note`, if it differs from the note. */
  async function save(note: Note) {
    typing.current = null;
    const key = draftKey(folder, note);
    const saving = startSaving(drafts, key);
    if (saving === null) {
      return;
    }
    const { title, text } = saving.fields;
    const result = await backend.changeNote(note.id, title, text);
    if (handleChange(result) === "accepted") {
      saving.accepted = true;
    } else {
      savingRefused(drafts, key, saving);
      showDrafts();
    }
  }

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
        // The new note takes the place of a field typed into meanwhile, which is never left (#600).
        if (typing.current !== null) {
          void save(typing.current);
        }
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
      {note === null ? null : (
        <NoteEditor
          key={note.id}
          note={note}
          fields={drafts.get(draftKey(folder, note))?.typed ?? note}
          index={index}
          target={target}
          onType={(typed) => type(note, typed)}
          onLeave={() => void save(note)}
        />
      )}
    </div>
  );
});

/**
 * The editor of `note`: a field for the title and one for the text, which show `fields`, its
 * draft or the note itself. Typing goes to `onType`, leaving a field to `onLeave`. Below the
 * text field the references in it are shown as buttons that select their component in `target`.
 */
function NoteEditor({
  note,
  fields: { title, text },
  index,
  target,
  onType,
  onLeave,
}: {
  note: Note;
  fields: NoteFields;
  index: ReferenceIndex;
  target: SelectionTarget | null;
  onType: (typed: Partial<NoteFields>) => void;
  onLeave: () => void;
}) {
  // Only the components after `@` (Story 55), unlike the chat with the AI.
  const list = useReferenceField(index, text, (typed) => onType({ text: typed }), {
    componentsOnly: true,
  });

  return (
    <div className="note-editor">
      <label className="field">
        <span className="field-label">Titel</span>
        <input
          className="field-input"
          value={title}
          onChange={(event) => onType({ title: event.target.value })}
          onBlur={onLeave}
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
          onBlur={onLeave}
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
