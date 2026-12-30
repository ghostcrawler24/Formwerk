import { useEffect, useRef, useState } from "react";

import type { AiDirective, AiDirectiveScope } from "../backend/BackendClient";
import { useLockReason } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import { chatDay } from "./AiChat";
import type { AiMemoryStore } from "./AiMemory";
import { DeleteConfirm } from "./DeleteConfirm";
import "./AiMemoryList.css";

/** The two groups of the list. */
const GROUPS: readonly { scope: AiDirectiveScope; title: string; empty: string }[] = [
  { scope: "project", title: "Dieses Projekt", empty: "Keine Vorgaben für dieses Projekt." },
  { scope: "global", title: "Alle Projekte", empty: "Keine Vorgaben für alle Projekte." },
];

/** Most characters of a directive in the name of a button. */
const NAME_LENGTH = 40;

/** What names the row of `directive` in the list; the same ID may stand in both groups. */
function keyOf({ scope, id }: AiDirective): string {
  return `${scope}:${id}`;
}

/** `text` in quotation marks, cut for the name of a button. */
function quoted(text: string): string {
  return text.length > NAME_LENGTH ? `„${text.slice(0, NAME_LENGTH).trimEnd()} …“` : `„${text}“`;
}

/**
 * The AI Directives that hold in the open project (#518), in the groups *Dieses Projekt* and
 * *Alle Projekte*, each with its text, *Bearbeiten*, the change to the other group and
 * *Löschen*, which asks first. A group whose file cannot be read says why. A refused change
 * says so in its row, or above the groups if the directive is gone.
 *
 * The focus follows what changed: to the directive in its new group, after *Löschen* to the
 * next one, and to the heading of the group when none is left.
 */
export function AiMemoryList({ store, onBack }: { store: AiMemoryStore; onBack: () => void }) {
  const { memory } = store;
  const [refusal, setRefusal] = useState<{ key: string; reason: string } | null>(null);
  // What takes the focus once the list shows the change: a row by its key, or a group.
  const [focus, setFocus] = useState<{ key: string; group: AiDirectiveScope } | null>(null);
  const view = useRef<HTMLDivElement>(null);
  const busy = useRef(false);

  useEffect(() => {
    if (focus === null) {
      return;
    }
    const targets = [...(view.current?.querySelectorAll<HTMLElement>("[data-memory]") ?? [])];
    const named = (name: string) => targets.find((target) => target.dataset.memory === name);
    (named(focus.key) ?? named(focus.group))?.focus();
  }, [focus]);

  /** Runs `change` of `directive`, one at a time; answers whether it was done. */
  async function run(directive: AiDirective, change: () => Promise<string | null>) {
    if (busy.current) {
      return false;
    }
    busy.current = true;
    setRefusal(null);
    try {
      const reason = await change();
      if (reason !== null) {
        setRefusal({ key: keyOf(directive), reason });
      }
      return reason === null;
    } finally {
      busy.current = false;
    }
  }

  async function move(directive: AiDirective) {
    const to = directive.scope === "project" ? "global" : "project";
    if (await run(directive, () => store.move(directive, to))) {
      setFocus({ key: keyOf({ ...directive, scope: to }), group: to });
    }
  }

  async function remove(directive: AiDirective, neighbour: AiDirective | undefined) {
    if (await run(directive, () => store.remove(directive))) {
      setFocus({
        key: neighbour === undefined ? directive.scope : keyOf(neighbour),
        group: directive.scope,
      });
    }
  }

  const rows = memory === null ? [] : [...memory.project.directives, ...memory.global.directives];
  const inRow = rows.some((directive) => keyOf(directive) === refusal?.key);
  return (
    <div ref={view} className="ai-memory">
      <div className="ai-chat-reading">
        <button type="button" className="btn" onClick={onBack}>
          Zurück zum Chat
        </button>
      </div>
      <p className="ai-chat-hint">
        Vorgaben hält die KI in jedem Auftrag ein; Änderungen gelten ab dem nächsten. Für eine neue
        schreibst du ihr in Approval oder Full Access z. B. „Merke dir: Innenwände immer 12,5 cm“.
      </p>
      {store.failure === null ? null : (
        <p className="ai-memory-refusal" role="alert">
          {store.failure}
        </p>
      )}
      {refusal === null || inRow ? null : (
        <p className="ai-memory-refusal" role="alert">
          {refusal.reason}
        </p>
      )}
      {memory === null
        ? null
        : GROUPS.map(({ scope, title, empty }) => {
            const { directives, failure } = memory[scope];
            return (
              <section key={scope} className="ai-memory-group" aria-label={title}>
                <h3 className="ai-memory-title" tabIndex={-1} data-memory={scope}>
                  {title}
                </h3>
                {failure != null ? (
                  <p className="ai-memory-refusal" role="note">
                    {`✗ Nicht lesbar, darum gilt keine davon: ${failure} Formwerk ändert die Datei nicht.`}
                  </p>
                ) : directives.length === 0 ? (
                  <p className="ai-chat-history-empty">{empty}</p>
                ) : (
                  <ul className="ai-chat-history-list" aria-label={`Vorgaben: ${title}`}>
                    {directives.map((directive, index) => (
                      <DirectiveRow
                        key={keyOf(directive)}
                        directive={directive}
                        refusal={refusal?.key === keyOf(directive) ? refusal.reason : null}
                        onEdit={(text) => run(directive, () => store.edit(directive, text))}
                        onMove={() => void move(directive)}
                        onDelete={() =>
                          void remove(directive, directives[index + 1] ?? directives[index - 1])
                        }
                      />
                    ))}
                  </ul>
                )}
              </section>
            );
          })}
    </div>
  );
}

/**
 * A row of the list. *Bearbeiten* and *Löschen* put a field or the question in place of the
 * text; closed, also with Escape, they give the focus back to their button. `onEdit` answers
 * whether the text was taken; if not, the field stays with what was typed.
 */
function DirectiveRow({
  directive,
  refusal,
  onEdit,
  onMove,
  onDelete,
}: {
  directive: AiDirective;
  refusal: string | null;
  onEdit: (text: string) => Promise<boolean>;
  onMove: () => void;
  onDelete: () => void;
}) {
  const [open, setOpen] = useState<"edit" | "delete" | null>(null);
  const row = useRef<HTMLLIElement>(null);
  const before = useRef(open);
  useEffect(() => {
    if (open === null && before.current !== null) {
      row.current?.querySelector<HTMLElement>(`.ai-memory-${before.current}`)?.focus();
    }
    before.current = open;
  }, [open]);

  async function save(text: string) {
    if (text === directive.text || (await onEdit(text))) {
      setOpen(null);
    }
  }

  const name = `Vorgabe ${quoted(directive.text)}`;
  const inProject = directive.scope === "project";
  // Another project may be about to open, and the directive would move to that one.
  const locked = useLockReason();
  return (
    <li
      ref={row}
      className="ai-memory-row"
      tabIndex={-1}
      data-memory={keyOf(directive)}
      onKeyDown={(event) => {
        if (event.key === "Escape" && open !== null) {
          event.stopPropagation();
          setOpen(null);
        }
      }}
    >
      {open === "edit" ? (
        <DirectiveEditor text={directive.text} onSave={save} onClose={() => setOpen(null)} />
      ) : open === "delete" ? (
        <DeleteConfirm
          question={`Vorgabe „${directive.text}“ löschen?`}
          takeFocus
          onClose={() => setOpen(null)}
          onDelete={onDelete}
        />
      ) : (
        <>
          <span className="ai-memory-text">{directive.text}</span>
          <div className="ai-memory-foot">
            <span className="ai-chat-history-meta">{`gemerkt am ${chatDay(directive.created)}`}</span>
            <SymbolButton
              icon="edit"
              name={`${name} bearbeiten`}
              size={16}
              className="btn ai-chat-history ai-memory-edit"
              onClick={() => setOpen("edit")}
            />
            <SymbolButton
              icon={inProject ? "all-projects" : "this-project"}
              name={`${name} ${inProject ? "für alle Projekte" : "nur für dieses Projekt"} setzen`}
              size={16}
              className="btn ai-chat-history"
              impossible={locked}
              onClick={onMove}
            />
            <SymbolButton
              icon="delete"
              name={`${name} löschen`}
              size={16}
              className="btn ai-chat-history ai-memory-delete"
              onClick={() => setOpen("delete")}
            />
          </div>
        </>
      )}
      {refusal === null ? null : (
        <p className="ai-memory-refusal" role="alert">
          {refusal}
        </p>
      )}
    </li>
  );
}

/**
 * The field for the text of a directive, which starts with `text` and keeps what is typed
 * until it closes. Enter and *Speichern* save (`onSave`), *Abbrechen* closes (`onClose`).
 */
function DirectiveEditor({
  text,
  onSave,
  onClose,
}: {
  text: string;
  onSave: (text: string) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(text);
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    field.current?.focus();
    field.current?.setSelectionRange(field.current.value.length, field.current.value.length);
  }, []);
  const blank = draft.trim() === "";
  return (
    <div className="ai-memory-editor">
      <textarea
        ref={field}
        className="field-input ai-chat-input"
        aria-label="Wortlaut der Vorgabe"
        rows={3}
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            if (!blank) {
              onSave(draft);
            }
          }
        }}
      />
      <div className="ai-memory-actions">
        <button type="button" className="btn" disabled={blank} onClick={() => onSave(draft)}>
          Speichern
        </button>
        <button type="button" className="btn" onClick={onClose}>
          Abbrechen
        </button>
      </div>
    </div>
  );
}
