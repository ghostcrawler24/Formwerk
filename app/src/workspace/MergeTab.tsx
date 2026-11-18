import { useMemo, useState, type FormEvent } from "react";

import type {
  ErrorMessage,
  MergeAnswer,
  MergeEntry,
  MergeEntryStatus,
  MergeFix,
  MergeResult,
  MergeResultOperation,
  MergeState,
  ParameterChange,
  ParameterConflict,
  ParameterState,
  ProjectDiagnostic,
  ProjectState,
  ProjectStorey,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { parameterName, parameterText, stateText } from "./GitWorkingChanges";
import { useUnits } from "./Units";
import { MergePlans } from "./MergePlans";
import "./MergeTab.css";

/** The id of the tab „Merge“ in the layout contract; at most one merge runs. */
export const MERGE_TAB = "merge";

/** The title of the tab of `merge`, e.g. „Merge variante → main“. */
export function mergeTabTitle(merge: MergeState): string {
  return `Merge ${merge.source} → ${merge.target}`;
}

/** The parts of the step bar. */
type Step = "step1" | "step2" | "result";

/** How an entry names what its branch did to the component. */
const KIND_WORDS: Record<MergeEntry["kind"], string> = {
  created: "erstellt",
  updated: "geändert",
  deleted: "gelöscht",
  restore: "gelöscht",
};

/** The answers of a row of step 1: the change of the target stays or is taken back. */
const STEP1_CHOICES: readonly (readonly [MergeAnswer, string])[] = [
  ["keep", "Behalten"],
  ["revert", "Zurücknehmen"],
];

/** How the result names what it makes of a component against the common state. */
const RESULT_WORDS: Record<MergeResultOperation, string> = {
  created: "erstellt",
  updated: "geändert",
  deleted: "gelöscht",
  unchanged: "gleich geblieben",
};

/** How the result names a repair (#369). */
const FIX_WORDS: Record<MergeFix["kind"], string> = {
  fit: "eingepasst",
  move: "verschoben",
  omit: "weggelassen",
};

/**
 * The tab „Merge <Quelle> → <Ziel>“ (#363, ADR 0016): the merge of a Model Branch into the
 * current one that runs in the core. The step bar shows step 1 (the changes of the target,
 * „Alle behalten“), step 2 (the changes of the source, „Alle ohne Widerspruch übernehmen“, once
 * step 1 is done) and the result (once both are), each step with how many of its entries are
 * decided; after an answer the first step still open is shown. A contradiction in step 2 shows
 * both values per parameter with „wie <Ziel>“ and „wie <Quelle>“ (#365); until each is answered
 * the result stays greyed out. The result lists the components
 * against the common state and the core's check, each error at a subblock with its repairs
 * „Einpassen“, „Verschieben…“ (asks for the distance along the wall) and „Weglassen“ (#369), the
 * repairs applied and the notes of the core (a repair dropped after an answer); „Merge
 * abschließen“ (greyed out while it has an error) writes it and hands the project state to
 * `onFinished`. „Abbrechen“ forgets the merge
 * (`onAborted`); nothing was written. Every answer of the core goes to `onMergeChanged`; a
 * refusal stands in the tab until the next try. Above the steps the three floor plans of the
 * Storeys `storeys` (#368, {@link MergePlans}); the current entry of the step shown (the one
 * last clicked, else the first open one) is marked in its list and in the plans. A click on a
 * row shows its components in the plans, a click on a component marks its row.
 */
export function MergeTab({
  merge,
  onMergeChanged,
  onFinished,
  onAborted,
  storeys,
}: {
  merge: MergeState;
  storeys: readonly ProjectStorey[];
  onMergeChanged: (merge: MergeState) => void;
  onFinished: (state: ProjectState) => void;
  onAborted: () => void;
}) {
  const backend = useBackend();
  const [shown, setShown] = useState<Step>(() => firstOpenStep(merge));
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // The entry last clicked, in a row or in a plan (#368).
  const [selected, setSelected] = useState<string | null>(null);
  const [focus, setFocus] = useState<{ entityIds: readonly string[]; signal: number } | null>(
    null,
  );
  const shownEntries = shown === "step1" ? merge.step1 : shown === "step2" ? merge.step2 : [];
  const current =
    shownEntries.find((entry) => entry.key === selected) ??
    shownEntries.find((entry) => entry.status.status === "open");
  const highlighted = useMemo(() => new Set(current?.shown ?? []), [current]);

  function select(entry: MergeEntry) {
    setSelected(entry.key);
    setFocus((before) => ({ entityIds: entry.shown, signal: (before?.signal ?? 0) + 1 }));
  }

  function pick(entityId: string) {
    const step: Step = shown === "step2" ? "step2" : "step1";
    const found = (entries: readonly MergeEntry[]) =>
      entries.find((entry) => entry.shown.includes(entityId));
    const inShown = found(step === "step1" ? merge.step1 : merge.step2);
    const other = step === "step1" ? "step2" : "step1";
    const entry = inShown ?? found(other === "step1" ? merge.step1 : merge.step2);
    if (entry !== undefined) {
      setShown(inShown !== undefined ? step : other);
      setSelected(entry.key);
    }
  }

  async function answer(call: () => Promise<Result<MergeState, ErrorMessage>>) {
    setBusy(true);
    setRefusal(null);
    try {
      const result = await call();
      if (result.status === "ok") {
        onMergeChanged(result.data);
        setShown(firstOpenStep(result.data));
        setSelected(null);
      } else {
        setRefusal(result.error.message);
      }
    } finally {
      setBusy(false);
    }
  }

  async function finish() {
    setBusy(true);
    setRefusal(null);
    try {
      const result = await backend.mergeFinish();
      if (result.status === "ok") {
        onFinished(result.data);
      } else {
        setRefusal(result.error.message);
      }
    } finally {
      setBusy(false);
    }
  }

  async function abort() {
    await backend.mergeAbort();
    onAborted();
  }

  const counter = (entries: readonly MergeEntry[]) =>
    `${entries.filter((entry) => isDecided(entry.status)).length}/${entries.length}`;
  const step = (id: Step, label: string, enabled: boolean) => (
    <button
      type="button"
      className="merge-step"
      aria-current={shown === id ? "step" : undefined}
      disabled={!enabled}
      onClick={() => {
        setShown(id);
        setSelected(null);
      }}
    >
      {label}
    </button>
  );

  return (
    <section className="merge-tab" aria-label={mergeTabTitle(merge)}>
      <nav className="merge-steps" aria-label="Schritte">
        {step("step1", `Schritt 1 · ${counter(merge.step1)}`, true)}
        {step("step2", `Schritt 2 · ${counter(merge.step2)}`, true)}
        {step("result", "Ergebnis", merge.result !== null)}
      </nav>
      <MergePlans
        merge={merge}
        storeys={storeys}
        highlighted={highlighted}
        focus={focus}
        onPick={pick}
      />
      <div className="merge-body">
        {shown === "step1" ? (
          <>
            <p className="merge-hint">
              Die Änderungen von {merge.target} seit dem gemeinsamen Stand: behalten oder
              zurücknehmen.
            </p>
            <MergeEntries
              name="Schritt 1"
              entries={merge.step1}
              choices={STEP1_CHOICES}
              busy={busy}
              onAnswer={(key, choice) => void answer(() => backend.mergeAnswer(key, choice))}
              current={current?.key}
              onSelect={select}
            />
            <div className="merge-actions">
              <button
                type="button"
                className="btn"
                disabled={busy || merge.step1Done}
                onClick={() => void answer(() => backend.mergeKeepAll())}
              >
                Alle behalten
              </button>
            </div>
          </>
        ) : null}
        {shown === "step2" ? (
          <>
            <p className="merge-hint">
              Was aus {merge.source} hereinkommt, gemessen an {merge.target} nach Schritt 1:
              übernehmen oder nicht übernehmen.
            </p>
            <MergeEntries
              name="Schritt 2"
              entries={merge.step2}
              conflicts={{
                target: merge.target,
                source: merge.source,
                disabled: busy || !merge.step1Done,
                answer: (key, choice) => void answer(() => backend.mergeAnswer(key, choice)),
              }}
              current={current?.key}
              onSelect={select}
              source={merge.source}
            />
            <div className="merge-actions">
              <button
                type="button"
                className="btn"
                disabled={busy || !merge.step1Done || merge.step2Done}
                onClick={() => void answer(() => backend.mergeTakeAllWithoutConflict())}
              >
                Alle ohne Widerspruch übernehmen
              </button>
            </div>
          </>
        ) : null}
        {merge.notes.length === 0 ? null : (
          <ul className="merge-notes" aria-label="Hinweise">
            {merge.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
        )}
        {shown === "result" && merge.result !== null ? (
          <>
            <p className="merge-hint">Das Ergebnis, verglichen mit dem gemeinsamen Stand.</p>
            <ul className="merge-entries" aria-label="Ergebnis">
              {merge.result.entries.map((entry) => (
                <li key={entry.entityId} className="merge-entry">
                  <span className="merge-entry-title">
                    {`${entry.name} ${entry.entityId} ${RESULT_WORDS[entry.operation]}`}
                  </span>
                  <Parameters entityId={entry.entityId} parameters={entry.parameters} />
                </li>
              ))}
            </ul>
            {merge.result.report.length === 0 ? null : (
              <ul className="merge-report" aria-label="Prüfung des Ergebnisses">
                {merge.result.report.map((diagnostic, index) => (
                  <li key={index} className={`merge-report-${diagnostic.severity}`}>
                    {diagnostic.entityId === null
                      ? diagnostic.message
                      : `${diagnostic.entityId}: ${diagnostic.message}`}
                    {repairsAt(merge.result!, index) ? (
                      <MergeRepairs
                        entityId={diagnostic.entityId!}
                        busy={busy}
                        onFix={(fix) =>
                          void answer(() => backend.mergeFix(diagnostic.entityId!, fix))
                        }
                      />
                    ) : null}
                  </li>
                ))}
              </ul>
            )}
            {merge.result.fixes.length === 0 ? null : (
              <ul className="merge-fixes" aria-label="Nachbesserungen">
                {merge.result.fixes.map(({ entityId, fix }) => (
                  <li key={entityId}>{`${entityId} ${FIX_WORDS[fix.kind]}`}</li>
                ))}
              </ul>
            )}
            <div className="merge-actions">
              <button
                type="button"
                className="btn primary"
                disabled={busy || !merge.result.canFinish}
                onClick={() => void finish()}
              >
                Merge abschließen
              </button>
            </div>
          </>
        ) : null}
        {refusal === null ? null : (
          <p className="merge-refusal" role="alert">
            {refusal}
          </p>
        )}
      </div>
      <div className="merge-footer">
        <button type="button" className="btn" disabled={busy} onClick={() => void abort()}>
          Abbrechen
        </button>
      </div>
    </section>
  );
}

/**
 * Whether the diagnostic `index` of the check of `result` carries the repairs: the first error
 * of a subblock the core can repair.
 */
function repairsAt(result: MergeResult, index: number): boolean {
  const isFixable = (diagnostic: ProjectDiagnostic) =>
    diagnostic.severity === "error" &&
    diagnostic.entityId !== null &&
    result.fixable.includes(diagnostic.entityId);
  const diagnostic = result.report[index];
  return (
    isFixable(diagnostic) &&
    result.report.findIndex(
      (other) => isFixable(other) && other.entityId === diagnostic.entityId,
    ) === index
  );
}

/**
 * The repairs of the subblock `entityId` in the result: „Einpassen“, „Verschieben…“ (opens the
 * field „Abstand entlang der Wand“, in metres, a comma allowed) and „Weglassen“.
 */
function MergeRepairs({
  entityId,
  busy,
  onFix,
}: {
  entityId: string;
  busy: boolean;
  onFix: (fix: MergeFix) => void;
}) {
  const [distance, setDistance] = useState<string | null>(null);
  const centre = distance === null ? NaN : Number(distance.trim().replace(",", "."));
  const move = (event: FormEvent) => {
    event.preventDefault();
    if (distance !== null && distance.trim() !== "" && Number.isFinite(centre)) {
      onFix({ kind: "move", centerDistance: centre });
    }
  };
  return (
    <>
      <div className="merge-repairs" role="group" aria-label={`Nachbessern von ${entityId}`}>
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => onFix({ kind: "fit" })}
        >
          Einpassen
        </button>
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => setDistance((open) => (open === null ? "" : null))}
        >
          Verschieben…
        </button>
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => onFix({ kind: "omit" })}
        >
          Weglassen
        </button>
      </div>
      {distance === null ? null : (
        <form className="merge-move" aria-label={`${entityId} verschieben`} onSubmit={move}>
          <label>
            Abstand entlang der Wand
            <input
              className="field-input"
              type="text"
              inputMode="decimal"
              value={distance}
              onChange={(event) => setDistance(event.target.value)}
            />
          </label>
          <span className="merge-unit">m</span>
          <button
            type="submit"
            className="btn"
            disabled={busy || distance.trim() === "" || !Number.isFinite(centre)}
          >
            Verschieben
          </button>
        </form>
      )}
    </>
  );
}

/**
 * How step 2 answers a contradiction per parameter (#365) and a deletion against a change (#366).
 */
interface ConflictAnswers {
  /** The branch merged into and the branch merged, for „wie main“, „wie variante“. */
  target: string;
  source: string;
  disabled: boolean;
  /**
   * Answers the contradiction `<entry key>|<path>` with `target` or `incoming`, a deletion
   * against a change `<entry key>` with `take` or `skip`.
   */
  answer: (key: string, answer: MergeAnswer) => void;
}

/**
 * The entries of a step, each with its answer, and the parameters its branch changed; in step 2
 * each contradiction and each deletion against a change with its two choices. The entry
 * `current` is marked, a click on one goes to `onSelect` (#368).
 * A component the merge renumbered names its ID in the incoming branch `source` (#367).
 */
function MergeEntries({
  name,
  entries,
  choices = [],
  busy = false,
  onAnswer,
  conflicts,
  current,
  onSelect,
  source,
}: {
  name: string;
  entries: readonly MergeEntry[];
  choices?: readonly (readonly [MergeAnswer, string])[];
  busy?: boolean;
  onAnswer?: (key: string, answer: MergeAnswer) => void;
  conflicts?: ConflictAnswers;
  current: string | undefined;
  onSelect: (entry: MergeEntry) => void;
  source?: string;
}) {
  if (entries.length === 0) {
    return <p className="merge-hint">Keine Änderungen seit dem gemeinsamen Stand.</p>;
  }
  return (
    <ul className="merge-entries" aria-label={name}>
      {entries.map((entry) => (
        <li
          key={entry.key}
          className="merge-entry"
          aria-current={entry.key === current ? "true" : undefined}
          onClick={() => onSelect(entry)}
        >
          <span className="merge-entry-title">
            {`${entryTitle(entry)} (${statusText(entry)})`}
          </span>
          {entry.renamedFrom === undefined || source === undefined ? null : (
            <span className="merge-entry-renamed">{`hieß in ${source} ${entry.renamedFrom}`}</span>
          )}
          <Parameters entityId={entry.entityId} parameters={entry.parameters} />
          {onAnswer === undefined || (entry.status.status !== "open" && entry.status.status !== "decided") ? null : (
            <span className="merge-choices">
              {choices.map(([choice, label]) => (
                <button
                  key={choice}
                  type="button"
                  className="btn"
                  disabled={busy}
                  aria-pressed={entry.status.status === "decided" && entry.status.answer === choice}
                  onClick={() => onAnswer(entry.key, choice)}
                >
                  {label}
                </button>
              ))}
            </span>
          )}
          {entry.conflicts.length === 0 ? null : (
            <ul className="merge-parameters" aria-label={`Widersprüche von ${entry.entityId}`}>
              {entry.conflicts.map((conflict) => (
                <li key={conflict.path}>
                  {conflicts === undefined ? (
                    <ConflictValues entry={entry} conflict={conflict} />
                  ) : (
                    <Conflict entry={entry} conflict={conflict} answers={conflicts} />
                  )}
                </li>
              ))}
            </ul>
          )}
          {conflicts === undefined ||
          (entry.kind !== "restore" && entry.against.length === 0) ||
          (entry.status.status !== "open" && entry.status.status !== "decided") ? null : (
            <Deletion entry={entry} answers={conflicts} />
          )}
        </li>
      ))}
    </ul>
  );
}

/**
 * A deletion against a change (#366), asked once at the topmost deleted component: what sits in
 * it, marked where the other branch changed or added something, and „Gelöscht lassen“ or
 * „Wiederherstellen wie <Quelle>“ if the target deleted it, „Löschen“ or „Behalten“ if the source
 * did; the answer holds for everything in it.
 */
function Deletion({ entry, answers }: { entry: MergeEntry; answers: ConflictAnswers }) {
  const restore = entry.kind === "restore";
  const changedOn = restore ? answers.source : answers.target;
  const inside = [...new Set([...entry.shown, ...entry.against])].filter(
    (id) => id !== entry.entityId,
  );
  const choices: readonly (readonly [MergeAnswer, string])[] = restore
    ? [
        ["skip", "Gelöscht lassen"],
        ["take", `Wiederherstellen wie ${answers.source}`],
      ]
    : [
        ["take", "Löschen"],
        ["skip", "Behalten"],
      ];
  return (
    <>
      <span className="merge-hint">
        {restore
          ? `In ${answers.target} gelöscht, in ${answers.source} darin geändert.`
          : `In ${answers.source} gelöscht, in ${answers.target} darin geändert.`}
      </span>
      {inside.length === 0 ? null : (
        <ul className="merge-parameters" aria-label={`In ${entry.entityId}`}>
          {inside.map((id) => (
            <li key={id}>
              {entry.against.includes(id) ? `${id} (in ${changedOn} geändert oder neu)` : id}
            </li>
          ))}
        </ul>
      )}
      <span
        className="merge-choices"
        role="group"
        aria-label={`Gelöscht gegen geändert: ${entry.entityId}`}
      >
        {choices.map(([choice, label]) => (
          <button
            key={choice}
            type="button"
            className="btn"
            disabled={answers.disabled}
            aria-pressed={entry.status.status === "decided" && entry.status.answer === choice}
            onClick={() => answers.answer(entry.key, choice)}
          >
            {label}
          </button>
        ))}
      </span>
    </>
  );
}

/**
 * A contradiction (#365): both branches changed the parameter differently, „wie <Ziel>: <Wert>“
 * or „wie <Quelle>: <Wert>“; the answer given is pressed.
 */
function Conflict({
  entry,
  conflict,
  answers,
}: {
  entry: MergeEntry;
  conflict: ParameterConflict;
  answers: ConflictAnswers;
}) {
  const units = useUnits();
  const label = conflictLabel(entry, conflict);
  const choice = (answer: "target" | "incoming", branch: string, state: ParameterState) => (
    <button
      type="button"
      className="merge-choice"
      aria-pressed={conflict.answer === answer}
      disabled={answers.disabled}
      onClick={() => answers.answer(`${entry.key}|${conflict.path}`, answer)}
    >
      {`wie ${branch}: ${stateText(state, conflict.kind, units)}`}
    </button>
  );
  return (
    <div className="merge-conflict" role="group" aria-label={label}>
      <span>{`${label}:`}</span>
      {choice("target", answers.target, conflict.target)}
      {choice("incoming", answers.source, conflict.incoming)}
    </div>
  );
}

function Parameters({
  entityId,
  parameters,
}: {
  entityId: string;
  parameters: readonly ParameterChange[];
}) {
  const units = useUnits();
  if (parameters.length === 0) {
    return null;
  }
  return (
    <ul className="merge-parameters" aria-label={`Parameter von ${entityId}`}>
      {parameters.map((parameter) => (
        <li key={parameter.path}>{parameterText(parameter, units)}</li>
      ))}
    </ul>
  );
}

/** A contradiction without choices: both values, e.g. „Höhe: Ziel 3.00, hereinkommend 3.20“. */
function ConflictValues({ entry, conflict }: { entry: MergeEntry; conflict: ParameterConflict }) {
  const units = useUnits();
  return (
    <>{`${conflictLabel(entry, conflict)}: Ziel ${stateText(conflict.target, conflict.kind, units)}, hereinkommend ${stateText(conflict.incoming, conflict.kind, units)}`}</>
  );
}

/** What a contradiction is about: its parameter like {@link parameterName}, else the whole entry. */
function conflictLabel(entry: MergeEntry, conflict: ParameterConflict): string {
  return conflict.path === "" ? wholeLabel(entry) : parameterName(conflict);
}

/**
 * What a contradiction with the empty path is about: a file both branches changed (#370), else
 * the whole record of a component.
 */
function wholeLabel(entry: MergeEntry): string {
  return entry.name === FILE_NAME ? "ganze Datei" : "ganzes Bauteil";
}

/** What the backend calls an entry of a file that is no component (#370). */
const FILE_NAME = "Datei";

/** E.g. „Wand wall-001 geändert“, „Fenster window-002 in wall-001 erstellt“. */
function entryTitle(entry: MergeEntry): string {
  const host = entry.hostId === null ? "" : ` in ${entry.hostId}`;
  // What a restore brings back is listed below its row.
  const subblocks =
    entry.kind === "restore" ? [] : entry.shown.filter((id) => id !== entry.entityId);
  const withText = subblocks.length === 0 ? "" : ` mit ${subblocks.join(", ")}`;
  return `${entry.name} ${entry.entityId}${host}${withText} ${KIND_WORDS[entry.kind]}`;
}

function statusText({ kind, against, status }: MergeEntry): string {
  switch (status.status) {
    case "open":
      return "offen";
    case "locked":
      return `kommt nach ${status.blocker}`;
    case "dropped":
      return `entfällt wegen ${status.host}`;
    case "decided":
      // A deletion against a change has words of its own (#366).
      if (kind === "restore" && (status.answer === "take" || status.answer === "skip")) {
        return status.answer === "take" ? "wiederhergestellt" : "gelöscht gelassen";
      }
      if (
        kind === "deleted" &&
        against.length > 0 &&
        (status.answer === "take" || status.answer === "skip")
      ) {
        return status.answer === "take" ? "gelöscht" : "behalten";
      }
      return {
        keep: "behalten",
        revert: "zurückgenommen",
        take: "übernommen",
        skip: "nicht übernommen",
        target: "wie Ziel",
        incoming: "wie hereinkommend",
      }[status.answer];
  }
}

function isDecided(status: MergeEntryStatus): boolean {
  return status.status === "decided" || status.status === "dropped";
}

/** The first step with an open entry, else the result. */
function firstOpenStep(merge: MergeState): Step {
  if (!merge.step1Done) {
    return "step1";
  }
  return merge.step2Done ? "result" : "step2";
}
