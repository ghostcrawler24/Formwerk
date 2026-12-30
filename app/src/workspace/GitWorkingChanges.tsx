import { useEffect, useRef, useState, type ReactNode } from "react";

import type {
  ChangeOperation,
  ChangeValidation,
  ParameterChange,
  ParameterKind,
  ParameterState,
  ProjectUnits,
  WorkingChange,
  WorkingChanges,
} from "../backend/BackendClient";
import type { JsonValue } from "../backend/bindings";
import { hostTree, type Hosted } from "./HostTree";
import { LockableButton } from "./LockableButton";
import { useModelCommit } from "./ModelCommitDialog";
import { useCurrentSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { angleText, lengthText, useUnits } from "./Units";
import type { WorkingChangesLoader } from "./WorkingChangesSource";
import "./GitPanel.css";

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
 * show once the arrow unfolds the row. What was deleted with its host stands indented under it
 * ({@link ChangeRows}).
 *
 * A click on a component that is there selects it in the view shown and moves the view to
 * it; a deleted one, a Storey or a CAD Attribute selects nothing. The list loads anew with
 * every new loader `load`, so after every change, Rückgängig, Wiederholen and Model Commit.
 */
export function GitWorkingChanges({
  load,
  targets,
}: {
  load: WorkingChangesLoader;
  targets: SelectionTargets;
}) {
  const target = useCurrentSelectionTarget(targets);
  const [loaded, setLoaded] = useState<Loaded>({ kind: "loading" });
  useEffect(() => {
    // Only the answer for the newest state counts.
    let current = true;
    void load().then((result) => {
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
  }, [load]);
  const show = (entityId: string) => {
    target?.select([entityId], "replace");
    target?.reveal?.([entityId]);
  };

  return (
    <>
      <CommitBox
        blocked={loaded.kind === "loaded" ? (loaded.changes.commitBlocked ?? null) : null}
      />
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
 * Model Commit of the dialog (#359) made from the panel, through the same hook
 * ({@link useModelCommit}). While the core says in the Working Changes why no commit can be
 * made (`blocked`, e.g. Validation Errors), the button is disabled with that as its tooltip, and
 * while a long action runs greyed out with its reason (#503); the fields can be written always.
 * After a commit the fields are empty and the confirmation stands under the button; when the
 * core makes none, e.g. without a title, its message stands there and the fields keep what was
 * typed.
 */
function CommitBox({ blocked }: { blocked: string | null }) {
  // The confirmation of the last commit, until the next try.
  const [confirmation, setConfirmation] = useState<string | null>(null);
  const { title, setTitle, description, setDescription, refusal, busy, commit } =
    useModelCommit(setConfirmation);

  return (
    <form
      className="git-commit-box"
      onSubmit={(event) => {
        event.preventDefault();
        if (blocked === null) {
          setConfirmation(null);
          void commit();
        }
      }}
    >
      <input
        className="field-input git-commit-field"
        type="text"
        aria-label="Titel"
        placeholder="Titel"
        value={title}
        onChange={(event) => setTitle(event.target.value)}
      />
      <textarea
        className="field-input git-commit-field"
        rows={3}
        aria-label="Beschreibung"
        placeholder="Beschreibung"
        value={description}
        onChange={(event) => setDescription(event.target.value)}
      />
      <LockableButton
        type="submit"
        className="btn primary git-commit-button"
        disabled={blocked !== null || busy}
        title={blocked ?? undefined}
      >
        Commit
      </LockableButton>
      {refusal !== null ? (
        <p className="git-message git-refusal" role="alert">
          {refusal}
        </p>
      ) : confirmation !== null ? (
        <p className="git-message" role="status">
          {confirmation}
        </p>
      ) : null}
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
      <ChangeRows entries={entries} label="Working Changes" hidden={!open} onShow={onShow} />
    </>
  );
}

/**
 * The list `label` with a row per entry of `entries`, in their order, for the Working Changes
 * and the panel *Änderungen* of the Compare Mode (#386) alike: a component deleted with its host
 * stands indented under it, at every depth (#641). One whose host is still there stands on top.
 * The rows of the components `marked` are marked.
 */
export function ChangeRows({
  entries,
  label,
  hidden = false,
  marked,
  onShow,
}: {
  entries: readonly WorkingChange[];
  label: string;
  hidden?: boolean;
  marked?: ReadonlySet<string>;
  onShow: (entityId: string) => void;
}) {
  const deleted = new Set(
    entries.filter(({ operation }) => operation === "deleted").map(({ entityId }) => entityId),
  );
  const tree = hostTree(
    entries,
    ({ entityId }) => entityId,
    ({ entityId, hostId }) =>
      hostId !== null && deleted.has(entityId) && deleted.has(hostId) ? hostId : null,
  );
  const rowOf = ({ entry, subblocks }: Hosted<WorkingChange>, level: number) => (
    <ChangeRow
      key={entry.entityId}
      entry={entry}
      level={level}
      marked={marked?.has(entry.entityId)}
      onShow={onShow}
    >
      {subblocks.length === 0 ? null : (
        <ul className="git-changes git-changes-subblocks">
          {subblocks.map((subblock) => rowOf(subblock, level + 1))}
        </ul>
      )}
    </ChangeRow>
  );
  return (
    <ul className="git-changes" aria-label={label} hidden={hidden}>
      {tree.map((hosted) => rowOf(hosted, 1))}
    </ul>
  );
}

/**
 * One component: its row, and under it, unfolded by the arrow, its changed parameters. A click
 * on its title hands a component that is there to `onShow`. In the panel *Änderungen* of the
 * Compare Mode (#386) the row of a selected component is `marked` (`aria-current`) and scrolled
 * into sight. The row is named by its title; `children` are the rows under it, one `level` down.
 */
function ChangeRow({
  entry,
  level,
  onShow,
  marked = false,
  children,
}: {
  entry: WorkingChange;
  level: number;
  onShow: (entityId: string) => void;
  marked?: boolean;
  children: ReactNode;
}) {
  const units = useUnits();
  const [open, setOpen] = useState(false);
  const row = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (marked) {
      row.current?.scrollIntoView?.({ block: "nearest" });
    }
  }, [marked]);
  const operation = OPERATIONS[entry.operation];
  const check = VALIDATIONS[entry.validation];
  return (
    <li
      ref={row}
      className={`git-change git-change-${entry.validation}${marked ? " git-change-marked" : ""}`}
      aria-label={entryTitle(entry)}
      aria-level={level}
      aria-current={marked ? "true" : undefined}
    >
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
      {children}
    </li>
  );
}

/**
 * E.g. „Fenster window-001 in wall-001“; a CAD Attribute by its own name, which the core gives
 * with its kind: „Layer Wand“. What happened to it stands in the letter at the right of the row.
 */
function entryTitle(entry: WorkingChange): string {
  if (entry.entityKind === "cadAttribute") {
    return entry.name;
  }
  const host = entry.hostId === null ? "" : ` in ${entry.hostId}`;
  return `${entry.name} ${entry.entityId}${host}`;
}

/** Whether a click on `entry` selects its component: a 3D Object that is still there. */
function isSelectable(entry: WorkingChange): boolean {
  return entry.entityKind === "object3d" && entry.operation !== "deleted";
}

/**
 * A changed parameter as the Working Changes and the tab Merge (#363) show it (#354): the label
 * of its field, else its path, with its value before and after, e.g. „Höhe: 2.80 → 3.00“,
 * „Gesperrt: aus → an“. Of an axis whose one end stays, only the other end (#375): „Achse Ende:
 * (4.20, 3.00) → (3.80, 3.00)“. The fields of a Comment Thread in words (#395, see
 * {@link commentFieldText}).
 */
export function parameterText(parameter: ParameterChange, units: ProjectUnits): string {
  const comment = commentFieldText(parameter);
  if (comment !== undefined) {
    return comment;
  }
  const { before, after, kind } = parameter;
  const end = kind === "axis" ? movedEnd(before, after) : undefined;
  if (end !== undefined) {
    return `${parameterName(parameter)} ${end.word}: ${pointText(end.before, units)} → ${pointText(end.after, units)}`;
  }
  return `${parameterName(parameter)}: ${stateText(before, kind, units)} → ${stateText(after, kind, units)}`;
}

/**
 * A changed field of a Comment Thread (#387, #395) in words, not as its JSON: an entry
 * `entries.<Schlüssel>` as the reply it is, „Antwort von Erika Mustermann: Brüstung prüfen“
 * („… entfernt: …“ once it is gone), `resolved` as „Status: offen → erledigt“; `undefined` for
 * any other parameter.
 */
function commentFieldText(parameter: ParameterChange): string | undefined {
  const { path, before, after } = parameter;
  if (path === "resolved" && isFlag(before) && isFlag(after)) {
    return `Status: ${resolvedText(before)} → ${resolvedText(after)}`;
  }
  if (!/^entries\.[^.]+$/.test(path)) {
    return undefined;
  }
  const reply = replyOf(after) ?? replyOf(before);
  if (reply === undefined) {
    return undefined;
  }
  const gone = after.state === "missing" ? " entfernt" : "";
  return `Antwort von ${reply.author}${gone}: ${reply.text}`;
}

/** Whether `state` is missing or a switch, as `resolved` of a Comment Thread is. */
function isFlag(state: ParameterState): boolean {
  return state.state === "missing" || typeof state.value === "boolean";
}

/** `resolved` of a Comment Thread: „erledigt“, else (also missing) „offen“. */
function resolvedText(state: ParameterState): string {
  return state.state === "set" && state.value === true ? "erledigt" : "offen";
}

/** The author and the text of an entry of a Comment Thread, if `state` is one. */
function replyOf(state: ParameterState): { author: string; text: string } | undefined {
  if (state.state !== "set" || typeof state.value !== "object" || state.value === null) {
    return undefined;
  }
  const { author, text } = state.value as { author?: unknown; text?: unknown };
  return typeof author === "string" && typeof text === "string" ? { author, text } : undefined;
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
 * „fehlt“ for a missing field. Fields of the record outside the parameter lists by their kind
 * (#375): an axis or an outline as its points in the length unit, „(-3.11, -0.40) – (1.09,
 * -0.40)“, connections by the wall and its end, „an wall-006 (Körper)“, „keiner“ for none. Any
 * other value without its JSON: a text as it is, a number without the noise of its binary
 * digits, a list or an object shortened with the names of its fields (see {@link shortText}).
 */
export function stateText(
  state: ParameterState,
  kind: ParameterKind | null | undefined,
  units: ProjectUnits,
): string {
  if (kind === "switch" && (state.state === "missing" || typeof state.value === "boolean")) {
    return state.state === "set" && state.value === true ? "an" : "aus";
  }
  if (kind === "connection" || kind === "connections") {
    const text = connectionsText(state.state === "set" ? state.value : null, kind);
    if (text !== undefined) {
      return text;
    }
  }
  if (state.state === "missing") {
    return "fehlt";
  }
  if (typeof state.value === "number" && (kind === "length" || kind === "angle")) {
    return kind === "length" ? lengthText(state.value, units) : angleText(state.value, units);
  }
  if (kind === "axis" || kind === "outline") {
    const points = pointsOf(state.value, kind);
    if (points !== undefined) {
      return pointsText(points, units);
    }
  }
  return shortText(state.value, 0);
}

/** A point of an axis or an outline, `[x, y]` or `[x, y, z]` in metres. */
type Point = readonly number[];

/** What the ends of an axis are called, start first. */
const AXIS_ENDS = ["Anfang", "Ende"] as const;

/** What a connection calls the end of the wall it names: its start, its end or its body. */
const WALL_ENDS: Readonly<Record<string, string>> = {
  start: "Anfang",
  end: "Ende",
  body: "Körper",
};

/** Up to this many points of an outline or plain values of a list are written out. */
const SHOWN_VALUES = 4;

/** Up to this many characters an object without a kind is shown, then „…“. */
const SHORT_LENGTH = 60;

/** The one end of an axis that moved while the other stayed, before and after; else none. */
function movedEnd(
  before: ParameterState,
  after: ParameterState,
): { word: string; before: Point; after: Point } | undefined {
  const old = before.state === "set" ? pointsOf(before.value, "axis") : undefined;
  const now = after.state === "set" ? pointsOf(after.value, "axis") : undefined;
  if (old?.length !== 2 || now?.length !== 2) {
    return undefined;
  }
  const same = (left: Point, right: Point) =>
    left.length === right.length && left.every((value, index) => value === right[index]);
  const moved = [0, 1].filter((index) => !same(old[index], now[index]));
  return moved.length === 1
    ? { word: AXIS_ENDS[moved[0]], before: old[moved[0]], after: now[moved[0]] }
    : undefined;
}

/**
 * The points of `value` as an axis, `[[x, y, z], …]`, or an outline, `[{ point: [x, y], bulge },
 * …]`; none for a value of another shape.
 */
function pointsOf(value: JsonValue, kind: "axis" | "outline"): Point[] | undefined {
  if (!Array.isArray(value)) {
    return undefined;
  }
  const points = value.map((entry) => (kind === "outline" && isObject(entry) ? entry.point : entry));
  return points.every(
    (point): point is number[] =>
      Array.isArray(point) &&
      point.length >= 2 &&
      point.every((coordinate) => typeof coordinate === "number"),
  )
    ? points
    : undefined;
}

/** `points` joined by dashes, beyond {@link SHOWN_VALUES} with their number: „… (6 Punkte)“. */
function pointsText(points: readonly Point[], units: ProjectUnits): string {
  const shown =
    points.length <= SHOWN_VALUES
      ? points.map((point) => pointText(point, units))
      : [
          ...points.slice(0, SHOWN_VALUES - 1).map((point) => pointText(point, units)),
          `… (${points.length} Punkte)`,
        ];
  return shown.join(" – ");
}

/** A point in the length unit of `units`, „(-3.11, -0.40)“; its height only when it has one. */
function pointText(point: Point, units: ProjectUnits): string {
  const shown = point.length > 2 && point[2] !== 0 ? point.slice(0, 3) : point.slice(0, 2);
  return `(${shown.map((coordinate) => lengthText(coordinate, units)).join(", ")})`;
}

/**
 * The connections of one end of a wall, `[{ wallRef, end }, …]`, as „an wall-006 (Körper)“, or
 * of all its ends, `{ start: […], end: […], body: […] }`, as „Ende an wall-004 (Anfang); Körper
 * an wall-005 (Ende)“; „keiner“ or „keine“ for none (`null`: missing); none for another shape.
 */
function connectionsText(
  value: JsonValue,
  kind: "connection" | "connections",
): string | undefined {
  if (kind === "connection") {
    return value === null || (Array.isArray(value) && value.length === 0)
      ? "keiner"
      : partnersText(value);
  }
  if (value === null) {
    return "keine";
  }
  if (!isObject(value)) {
    return undefined;
  }
  const ends = Object.entries(value).map(([end, partners]) => {
    const text = partners === undefined ? undefined : partnersText(partners);
    return text === undefined || text === "" ? text : `${WALL_ENDS[end] ?? end} ${text}`;
  });
  if (ends.some((text) => text === undefined)) {
    return undefined;
  }
  const shown = ends.filter((text) => text !== "");
  return shown.length === 0 ? "keine" : shown.join("; ");
}

/** The wall ends `[{ wallRef, end }, …]` as „an wall-004 (Anfang), …“; none for another shape. */
function partnersText(value: JsonValue): string | undefined {
  if (!Array.isArray(value)) {
    return undefined;
  }
  const partners = value.map((entry) => {
    if (!isObject(entry) || typeof entry.wallRef !== "string") {
      return undefined;
    }
    const end = typeof entry.end === "string" ? (WALL_ENDS[entry.end] ?? entry.end) : undefined;
    return end === undefined ? `an ${entry.wallRef}` : `an ${entry.wallRef} (${end})`;
  });
  return partners.every((text) => text !== undefined) ? partners.join(", ") : undefined;
}

/**
 * `value` without its JSON, for a field without a kind (#375): a text as it is, a number with at
 * most three decimals, a list of up to {@link SHOWN_VALUES} plain values in brackets, „(1,
 * 2.5)“, a longer one or one of lists or objects by its number of entries, „2 Einträge“
 * („leer“ for none), an object by its fields, „factor: 0.3, scale: (1, 2.5)“, cut at
 * {@link SHORT_LENGTH} characters, with „…“ for what lies deeper.
 */
function shortText(value: JsonValue, depth: number): string {
  if (typeof value === "number") {
    return String(Number(value.toFixed(3)));
  }
  if (typeof value === "string") {
    return value;
  }
  if (typeof value === "boolean" || value === null) {
    return String(value);
  }
  if (Array.isArray(value)) {
    if (value.length === 0) {
      return "leer";
    }
    const plain = value.every((entry) => entry === null || typeof entry !== "object");
    return plain && value.length <= SHOWN_VALUES
      ? `(${value.map((entry) => shortText(entry, depth + 1)).join(", ")})`
      : value.length === 1
        ? "1 Eintrag"
        : `${value.length} Einträge`;
  }
  if (depth > 0) {
    return "…";
  }
  const text = Object.entries(value)
    .flatMap(([key, field]) => (field === undefined ? [] : [`${key}: ${shortText(field, 1)}`]))
    .join(", ");
  return text.length > SHORT_LENGTH ? `${text.slice(0, SHORT_LENGTH - 1)}…` : text;
}

function isObject(value: JsonValue | undefined): value is { [key: string]: JsonValue | undefined } {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
