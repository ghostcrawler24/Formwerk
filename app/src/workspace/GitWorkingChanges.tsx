import { useEffect, useState } from "react";

import type {
  ChangeOperation,
  ChangeValidation,
  ParameterChange,
  ParameterKind,
  ParameterState,
  ProjectState,
  ProjectUnits,
  WorkingChange,
  WorkingChanges,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { announceModelCommit, onModelCommitted } from "./ModelCommitDialog";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { angleText, lengthText, useUnits } from "./Units";

/** The letter and the word of what happened to a component, as VS Code marks a file. */
const OPERATIONS: Record<ChangeOperation, { letter: string; word: string }> = {
  created: { letter: "N", word: "neu" },
  updated: { letter: "G", word: "geändert" },
  deleted: { letter: "L", word: "gelöscht" },
};

/** How an entry names the core's check: its sign and its word (the tooltip). */
const VALIDATIONS: Record<ChangeValidation, { sign: string; word: string }> = {
  valid: { sign: "✓", word: "Gültig" },
  warning: { sign: "⚠", word: "Warnung" },
  error: { sign: "✕", word: "Fehler" },
};

/** What the part shows: nothing yet, the core's message, or the Working Changes. */
type Loaded =
  | { readonly kind: "loading" }
  | { readonly kind: "failed"; readonly message: string }
  | { readonly kind: "loaded"; readonly changes: WorkingChanges };

/**
 * The part „Working Changes“ of the panel „Git“ (#357, #374), built like „Source Control“ of
 * VS Code: above, the fields „Titel“ and „Beschreibung“ with „Commit“ ({@link CommitBox}),
 * below, the head „Changes“ with the number of entries, which folds the list in and out. One
 * row per component as the core's Change Summary gives it: an arrow, its kind and id („Wand
 * wall-001“, „Fenster window-001 in wall-001“), at the right the core's check as a sign (its
 * word is the tooltip) and the letter N (neu), G (geändert) or L (gelöscht) in its colour.
 * The changed parameters „vorher → nachher“, where a missing field is „fehlt“, not `null`,
 * show once the arrow unfolds the row.
 *
 * A click on a component that is there selects it in the view shown and moves the view to
 * it; a deleted one, a Storey or a CAD Attribute selects nothing. The list loads anew with
 * every new `project`, so after every change, Rückgängig and Wiederholen.
 */
export function GitWorkingChanges({
  project,
  targets,
}: {
  project: ProjectState;
  targets: SelectionTargets;
}) {
  const backend = useBackend();
  const target = useCurrentSelectionTarget(targets);
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  // Counts the Model Commits made, which load the list anew: a commit changes no project state.
  const [commits, setCommits] = useState(0);
  useEffect(() => onModelCommitted(() => setCommits((count) => count + 1)), []);
  useEffect(() => {
    // Only the answer for the newest state counts.
    let current = true;
    void backend.workingChanges().then((result) => {
      if (current) {
        setLoaded(
          result.status === "ok"
            ? { kind: "loaded", changes: result.data }
            : { kind: "failed", message: result.error.message },
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project, commits]);
  const show = (entityId: string) => {
    target?.select([entityId], "replace");
    target?.reveal?.(entityId);
  };

  return (
    <>
      <CommitBox project={project} />
      {loaded.kind === "loading" ? null : loaded.kind === "failed" ? (
        <p className="git-message">{loaded.message}</p>
      ) : loaded.changes.entries.length === 0 ? (
        <p className="git-message">Keine Working Changes seit dem letzten Commit.</p>
      ) : (
        <ChangesList entries={loaded.changes.entries} onShow={show} />
      )}
    </>
  );
}

/**
 * The fields „Titel“ and „Beschreibung“ with „Commit“ below them over the whole width: the
 * Model Commit of the dialog (#359) made from the panel, through the same call. Without a
 * title, or while the project has Validation Errors (the reason as the tooltip), the button
 * is disabled. After a commit the fields are empty and the listeners of
 * {@link onModelCommitted} hear of it; when the core makes none, its message stays under the
 * button and the fields keep what was typed.
 */
function CommitBox({ project }: { project: ProjectState }) {
  const backend = useBackend();
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  // What the last try came to: the core's refusal, or the confirmation.
  const [outcome, setOutcome] = useState<{ ok: boolean; message: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const errors = project.diagnostics.filter((diagnostic) => diagnostic.severity === "error").length;
  const reason =
    errors > 0
      ? `Kein Model Commit möglich: Das Projekt hat ${errors} Fehler.`
      : title.trim() === ""
        ? "Ein Model Commit braucht einen Titel."
        : null;

  async function commit() {
    if (reason !== null || busy) {
      return;
    }
    setBusy(true);
    setOutcome(null);
    try {
      const result = await backend.modelCommit(title, description);
      if (result.status === "ok") {
        setOutcome({ ok: true, message: `Model Commit „${title.trim()}“ erstellt.` });
        setTitle("");
        setDescription("");
        announceModelCommit();
      } else {
        setOutcome({ ok: false, message: result.error.message });
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      className="git-commit-box"
      onSubmit={(event) => {
        event.preventDefault();
        void commit();
      }}
    >
      <input
        className="git-commit-field"
        type="text"
        aria-label="Titel"
        placeholder="Titel"
        value={title}
        onChange={(event) => setTitle(event.target.value)}
      />
      <textarea
        className="git-commit-field"
        rows={3}
        aria-label="Beschreibung"
        placeholder="Beschreibung"
        value={description}
        onChange={(event) => setDescription(event.target.value)}
      />
      <button
        type="submit"
        className="btn primary git-commit-button"
        disabled={reason !== null || busy}
        title={reason ?? undefined}
      >
        Commit
      </button>
      {outcome === null ? null : outcome.ok ? (
        <p className="git-message" role="status">
          {outcome.message}
        </p>
      ) : (
        <p className="git-message git-refusal" role="alert">
          {outcome.message}
        </p>
      )}
    </form>
  );
}

/** The head „Changes“ with the number of entries, which folds the rows below it. */
function ChangesList({
  entries,
  onShow,
}: {
  entries: readonly WorkingChange[];
  onShow: (entityId: string) => void;
}) {
  const [open, setOpen] = useState(true);
  return (
    <>
      <button
        type="button"
        className="git-changes-head"
        aria-expanded={open}
        onClick={() => setOpen((shown) => !shown)}
      >
        Changes
        <span className="git-changes-count">{entries.length}</span>
      </button>
      <ul className="git-changes" aria-label="Working Changes" hidden={!open}>
        {entries.map((entry) => (
          <ChangeRow key={entry.entityId} entry={entry} onShow={onShow} />
        ))}
      </ul>
    </>
  );
}

/** One component: its row, and under it, unfolded by the arrow, its changed parameters. */
function ChangeRow({
  entry,
  onShow,
}: {
  entry: WorkingChange;
  onShow: (entityId: string) => void;
}) {
  const units = useUnits();
  const [open, setOpen] = useState(false);
  const operation = OPERATIONS[entry.operation];
  const check = VALIDATIONS[entry.validation];
  return (
    <li className={`git-change git-change-${entry.validation}`}>
      <div className="git-change-row">
        {entry.parameters.length === 0 ? (
          <span className="git-change-arrow" aria-hidden="true" />
        ) : (
          <button
            type="button"
            className="git-change-arrow git-change-toggle"
            aria-expanded={open}
            aria-label={`Parameter von ${entry.entityId}`}
            onClick={() => setOpen((shown) => !shown)}
          />
        )}
        {isSelectable(entry) ? (
          <button
            type="button"
            className="git-change-title git-change-jump"
            onClick={() => onShow(entry.entityId)}
          >
            {entryTitle(entry)}
          </button>
        ) : (
          <span className="git-change-title">{entryTitle(entry)}</span>
        )}
        <span className="git-change-check" role="img" aria-label={check.word} title={check.word}>
          {check.sign}
        </span>
        <span
          className={`git-change-letter git-change-${entry.operation}`}
          role="img"
          aria-label={operation.word}
          title={operation.word}
        >
          {operation.letter}
        </span>
      </div>
      {!open || entry.parameters.length === 0 ? null : (
        <ul className="git-parameters" aria-label={`Parameter von ${entry.entityId}`}>
          {entry.parameters.map((parameter) => (
            <li key={parameter.path}>{parameterText(parameter, units)}</li>
          ))}
        </ul>
      )}
    </li>
  );
}

/**
 * E.g. „Fenster window-001 in wall-001“, „Wand wall-003 mit window-004“; a CAD Attribute by
 * its own name, which the core gives with its kind: „Layer Wand“. What happened to it stands
 * in the letter at the right of the row.
 */
function entryTitle(entry: WorkingChange): string {
  if (entry.entityKind === "cadAttribute") {
    return entry.name;
  }
  const host = entry.hostId === null ? "" : ` in ${entry.hostId}`;
  const deleted =
    entry.deletedSubblocks.length === 0 ? "" : ` mit ${entry.deletedSubblocks.join(", ")}`;
  return `${entry.name} ${entry.entityId}${host}${deleted}`;
}

/** Whether a click on `entry` selects its component: a 3D Object that is still there. */
function isSelectable(entry: WorkingChange): boolean {
  return entry.entityKind === "object3d" && entry.operation !== "deleted";
}

/**
 * A changed parameter as the Working Changes and the tab Merge (#363) show it (#354): the label
 * of its field, else its path, with its value before and after, e.g. „Höhe: 2.80 → 3.00“,
 * „Gesperrt: aus → an“.
 */
export function parameterText(parameter: ParameterChange, units: ProjectUnits): string {
  const { before, after, kind } = parameter;
  return `${parameterName(parameter)}: ${stateText(before, kind, units)} → ${stateText(after, kind, units)}`;
}

/** What a changed parameter is called: the label of its field, else its path. */
export function parameterName(parameter: {
  readonly path: string;
  readonly label?: string | null;
}): string {
  return parameter.label ?? parameter.path;
}

/**
 * A parameter's value as the entry shows it, like its field (#354): a length or an angle in the
 * unit of `units` with its decimals, a switch „an“ or „aus“ (also missing, its standard), else
 * „fehlt“ for a missing field and its JSON.
 */
export function stateText(
  state: ParameterState,
  kind: ParameterKind | null | undefined,
  units: ProjectUnits,
): string {
  if (kind === "switch" && (state.state === "missing" || typeof state.value === "boolean")) {
    return state.state === "set" && state.value === true ? "an" : "aus";
  }
  if (state.state === "missing") {
    return "fehlt";
  }
  if (typeof state.value === "number" && (kind === "length" || kind === "angle")) {
    return kind === "length" ? lengthText(state.value, units) : angleText(state.value, units);
  }
  return typeof state.value === "string" ? state.value : JSON.stringify(state.value);
}
