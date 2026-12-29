import { useEffect, useState, type FormEvent } from "react";

import type {
  ErrorMessage,
  MergeAnswer,
  MergeEntry,
  MergeEntryStatus,
  MergeFix,
  MergeResult,
  MergeResultOperation,
  MergeState,
  MovedId,
  ParameterChange,
  ParameterConflict,
  ParameterState,
  ProjectDiagnostic,
  ProjectState,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useLayoutContract } from "../layout/contract";
import { parameterName, parameterText, stateText } from "./GitWorkingChanges";
import { LockableButton } from "./LockableButton";
import type { MergeSelection, MergeStep } from "./MergeSelection";
import { MERGE_TAB } from "./MergeTab";
import { useUnits } from "./Units";
import "./MergePanel.css";

/** The id of the panel with the list of the merge in the layout contract (#377). */
export const MERGE_PANEL = "merge-list";

/** The tab of the left panel with {@link MERGE_PANEL}, beside „Git“ and „Panels“ (#377). */
export const MERGE_PANEL_TAB = "Merge";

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

/** The progress of „Merge abschließen“ of „In main mergen“ with GitHub (#464). */
const MERGING_AND_PUSHING = "Mergen und Pushen läuft…";

/** The notice after a Push GitHub refused, when the merge on the new state waits for answers. */
const PUSH_REFUSED =
  "GitHub hat den Push abgelehnt, weil inzwischen jemand anderes main gepusht hat. Der Merge läuft mit dem neuen Stand noch einmal; deine Antworten bleiben, offene Einträge warten auf dich.";

/** The notice when a refused Push brought commits of `main`'s own that need the Pull first. */
const PULL_FIRST =
  "GitHub hat den Push abgelehnt. main hat eigene Commits, die nicht gepusht sind: Erst diesen Pull abschließen, dann noch einmal „In main mergen“.";

/** How the result names a repair (#369). */
const FIX_WORDS: Record<MergeFix["kind"], string> = {
  fit: "eingepasst",
  move: "verschoben",
  omit: "weggelassen",
};

/**
 * The list of the merge „Merge <Quelle> → <Ziel>“ (#363, ADR 0016) of a Model Branch into the
 * current one that runs in the core, in the tab „Merge“ of the left panel (#377), which comes
 * with the merge: once mounted, it shows that tab and the tab {@link MERGE_TAB} in the middle
 * with the views. The step bar shows step 1 (the changes of the target,
 * „Alle behalten“), step 2 (the changes of the source, „Alle ohne Widerspruch übernehmen“, once
 * step 1 is done) and the result (once both are), each step with how many of its entries are
 * decided; after an answer the first step still open is shown. A contradiction in step 2 shows
 * both values per parameter with „wie <Ziel>“ and „wie <Quelle>“ (#365); until each is answered
 * the result stays greyed out. The result lists the components
 * against the common state and the core's check, each error at a subblock with its repairs
 * „Einpassen“, „Verschieben…“ (asks for the distance along the wall) and „Weglassen“ (#369), the
 * repairs applied and the notes of the core (a repair dropped after an answer); „Merge
 * abschließen“ (greyed out while it has an error) writes it and hands the project state to
 * `onFinished`. A merge of „In main mergen“ with GitHub (`merge.pushes`, #464) pushes `main`
 * at once („Mergen und Pushen läuft…“); a Push GitHub refused because someone pushed `main`
 * meanwhile runs the merge again on the new state, which finishes by itself or shows its open
 * entries with a notice; when `main` has to pull first, its own objects that moved up go to
 * `onMoved` for the band in the panel *Git*. Gave it up (three refused Pushes, no network), `main` is as before
 * the merge, and its message goes to `onStopped` with the state of the project. „Abbrechen“
 * forgets the merge (`onAborted`); nothing was written. Every answer of the core goes to `onMergeChanged`; a
 * refusal stands in the list until the next try. The step shown and its current entry come
 * from `selection`, which the views share (#368): the current entry is marked in its list and
 * in the views, a click on a row shows its components there, a click on a component in a view
 * marks its row.
 */
export function MergePanel({
  merge,
  selection,
  onMergeChanged,
  onFinished,
  onAborted,
  onStopped,
  onMoved,
}: {
  merge: MergeState;
  selection: MergeSelection;
  onMergeChanged: (merge: MergeState) => void;
  onFinished: (state: ProjectState) => void;
  onAborted: () => void;
  onStopped: (message: string, state: ProjectState | null) => void;
  onMoved: (moved: readonly MovedId[]) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [refusal, setRefusal] = useState<string | null>(null);
  // What „In main mergen“ runs or did with GitHub (#464), until the next try.
  const [progress, setProgress] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { shown, current, select } = selection;

  // Registered with the merge, the list and the views are shown as it starts.
  useEffect(() => {
    contract.showPanel(MERGE_PANEL);
    contract.openTab(MERGE_TAB);
  }, [contract]);

  async function answer(call: () => Promise<Result<MergeState, ErrorMessage>>) {
    setBusy(true);
    setRefusal(null);
    try {
      const result = await call();
      if (result.status === "ok") {
        onMergeChanged(result.data);
        selection.answered(result.data);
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
    setProgress(null);
    try {
      if (merge.pushes === true) {
        await finishAndPush();
        return;
      }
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

  /** „Merge abschließen“ of „In main mergen“ with GitHub (#464): merge commit and Push. */
  async function finishAndPush() {
    setProgress(MERGING_AND_PUSHING);
    const result = await backend.mergeIntoMainFinish();
    setProgress(null);
    if (result.status !== "ok") {
      // Given up, the merge is gone and `main` as before it; otherwise it still waits.
      const running = await backend.mergeState();
      if (running.status === "ok" && running.data === null) {
        const state = await backend.projectState();
        onStopped(result.error.message, state.status === "ok" ? state.data : null);
      } else {
        setRefusal(result.error.message);
      }
      return;
    }
    const finished = result.data;
    if (finished.kind === "finished") {
      onFinished(finished.project);
      return;
    }
    onMergeChanged(finished.merge);
    selection.answered(finished.merge);
    if (finished.kind === "pulling") {
      onMoved(finished.moved);
      setProgress(PULL_FIRST);
    } else {
      setProgress(PUSH_REFUSED);
    }
  }

  async function abort() {
    await backend.mergeAbort();
    onAborted();
  }

  const counter = (entries: readonly MergeEntry[]) =>
    `${entries.filter((entry) => isDecided(entry.status)).length}/${entries.length}`;
  const step = (id: MergeStep, label: string, enabled: boolean) => (
    <button
      type="button"
      className="merge-step"
      aria-current={shown === id ? "step" : undefined}
      disabled={!enabled}
      onClick={() => selection.show(id)}
    >
      {label}
    </button>
  );

  return (
    <div className="merge-panel">
      <nav className="merge-steps" aria-label="Schritte">
        {step("step1", `Schritt 1 · ${counter(merge.step1)}`, true)}
        {step("step2", `Schritt 2 · ${counter(merge.step2)}`, true)}
        {step("result", "Ergebnis", merge.result !== null)}
      </nav>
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
              <LockableButton
                type="button"
                className="btn"
                disabled={busy || merge.step1Done}
                onClick={() => void answer(() => backend.mergeKeepAll())}
              >
                Alle behalten
              </LockableButton>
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
            />
            <div className="merge-actions">
              <LockableButton
                type="button"
                className="btn"
                disabled={busy || !merge.step1Done || merge.step2Done}
                onClick={() => void answer(() => backend.mergeTakeAllWithoutConflict())}
              >
                Alle ohne Widerspruch übernehmen
              </LockableButton>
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
              <LockableButton
                type="button"
                className="btn primary"
                disabled={busy || !merge.result.canFinish}
                onClick={() => void finish()}
              >
                Merge abschließen
              </LockableButton>
            </div>
          </>
        ) : null}
        {progress === null ? null : (
          <p className="merge-progress" role="status">
            {progress}
          </p>
        )}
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
    </div>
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
        <LockableButton
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => onFix({ kind: "fit" })}
        >
          Einpassen
        </LockableButton>
        <button
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => setDistance((open) => (open === null ? "" : null))}
        >
          Verschieben…
        </button>
        <LockableButton
          type="button"
          className="btn"
          disabled={busy}
          onClick={() => onFix({ kind: "omit" })}
        >
          Weglassen
        </LockableButton>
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
          <LockableButton
            type="submit"
            className="btn"
            disabled={busy || distance.trim() === "" || !Number.isFinite(centre)}
          >
            Verschieben
          </LockableButton>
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
 * `current` is marked, a click on one goes to `onSelect` (#368). Until the finish an object of a
 * branch shows its Branch ID; a merge into `main` gives the Main IDs only when it finishes (#458).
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
}: {
  name: string;
  entries: readonly MergeEntry[];
  choices?: readonly (readonly [MergeAnswer, string])[];
  busy?: boolean;
  onAnswer?: (key: string, answer: MergeAnswer) => void;
  conflicts?: ConflictAnswers;
  current: string | undefined;
  onSelect: (entry: MergeEntry) => void;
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
          <Parameters entityId={entry.entityId} parameters={entry.parameters} />
          {onAnswer === undefined || (entry.status.status !== "open" && entry.status.status !== "decided") ? null : (
            <span className="merge-choices">
              {choices.map(([choice, label]) => (
                <LockableButton
                  key={choice}
                  type="button"
                  className="btn"
                  disabled={busy}
                  aria-pressed={entry.status.status === "decided" && entry.status.answer === choice}
                  onClick={() => onAnswer(entry.key, choice)}
                >
                  {label}
                </LockableButton>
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
          <LockableButton
            key={choice}
            type="button"
            className="btn"
            disabled={answers.disabled}
            aria-pressed={entry.status.status === "decided" && entry.status.answer === choice}
            onClick={() => answers.answer(entry.key, choice)}
          >
            {label}
          </LockableButton>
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
    <LockableButton
      type="button"
      className="merge-choice"
      aria-pressed={conflict.answer === answer}
      disabled={answers.disabled}
      onClick={() => answers.answer(`${entry.key}|${conflict.path}`, answer)}
    >
      {`wie ${branch}: ${stateText(state, conflict.kind, units)}`}
    </LockableButton>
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
