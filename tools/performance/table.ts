/**
 * The evaluation of the measuring script (#493): from the profile lines of the core
 * (`crates/application-orchestrator/src/profile.rs`) and the `performance.measure` entries of
 * the webview (`app/src/profile.ts`) to the table of the stages t1–t9 of
 * `Documentation/software-architektur/performance.md`, and for the moves of a wall from the
 * command to the frame (#616). Pure, without files or processes.
 *
 * Nothing is estimated: what a run did not leave shows as „fehlt“, and what cannot be told
 * apart stands in one row that says so.
 */

import { PROFILE_MEASURES, PROFILE_PREFIX } from "../../app/src/profile.ts";

/** A `performance.measure` entry of the webview; `start` in the time of `performance.now()`. */
export interface WebviewMeasure {
  readonly name: string;
  /** The method of the backend it belongs to, if it belongs to one. */
  readonly command?: string;
  readonly start: number;
  readonly ms: number;
}

/** What the webview left of one phase of a run. */
export interface MeasuredPhase {
  readonly measures: readonly WebviewMeasure[];
  /** When the first frame with the new scene was drawn; `null` if it never was. */
  readonly shownAt: number | null;
  /** When the core had answered every command after it; `null` if it never had. */
  readonly quietAt: number | null;
}

/** One run of the app with one project. */
export interface MeasuredRun {
  readonly project: string;
  /** The name of the build, the heading of its column. */
  readonly build: string;
  /** What the app wrote to stderr. */
  readonly log: string;
  /**
   * Opening the project, the tab 3D, drawing a wall and moving one several times, as far as the
   * run came.
   */
  readonly phases: {
    readonly open?: MeasuredPhase;
    readonly model?: MeasuredPhase;
    readonly change?: MeasuredPhase;
    readonly moves?: readonly MeasuredPhase[];
  };
  /** Why the run ended early; `null` if it was measured to its end. */
  readonly failure: string | null;
  /** What the script did besides, e.g. close a dialog the app showed by itself. */
  readonly notes?: readonly string[];
}

/**
 * The command the script waits with until the core has answered all others; it is no part of
 * what is measured.
 */
export const FENCE_COMMAND = "recent_projects";

/** How often a run moves the wall. */
export const MOVES = 10;

const PREFIX = `${PROFILE_PREFIX} `;
const MISSING = "fehlt";
/** How long the reason of a failure may be in a cell. */
const MAX_REASON = 160;

/** The stages of the core inside the time of an action, without the JSON of its answer. */
const CORE_STAGES = ["load", "validate", "derive", "occt", "state"] as const;

interface CoreStage {
  readonly stage: string;
  readonly count: number;
  readonly ms: number;
}

/** A profile line of the core. */
interface CoreAction {
  readonly action: string;
  readonly ms: number;
  readonly stages: readonly CoreStage[];
  readonly answerBytes: number | null;
}

/** A value of one run: a time in milliseconds or a size in bytes, and how often it ran. */
interface Sample {
  readonly value: number;
  readonly count?: number;
}

/** One phase of a run, with everything its rows are computed from. */
interface PhaseData {
  readonly phase: MeasuredPhase | undefined;
  readonly receive: WebviewMeasure | undefined;
  readonly core: CoreAction | undefined;
  /** The actions of the core after it, up to the next phase that changes the project. */
  readonly after: readonly CoreAction[];
}

interface Row {
  readonly label: string;
  readonly of: (run: MeasuredRun) => Sample | undefined;
  readonly format?: (value: number) => string;
}

/** The profile lines in `log`, in their order; every other line is skipped. */
function coreActions(log: string): CoreAction[] {
  return log.split(/\r?\n/).flatMap((line) => {
    if (!line.startsWith(PREFIX)) {
      return [];
    }
    try {
      const entry = JSON.parse(line.slice(PREFIX.length)) as Partial<CoreAction> | null;
      return typeof entry?.action === "string" &&
        typeof entry.ms === "number" &&
        Array.isArray(entry.stages) &&
        entry.action !== FENCE_COMMAND
        ? [entry as CoreAction]
        : [];
    } catch {
      return [];
    }
  });
}

/** Opening (`open`) or drawing a wall (`change`) in `run`. */
function phaseData(run: MeasuredRun, name: "open" | "change"): PhaseData {
  const actions = coreActions(run.log);
  const opened = actions.findIndex(({ action }) => action === "open_project");
  const changed = actions.findIndex(({ action }) => action === "create_wall");
  const at = name === "open" ? opened : changed;
  // The wall is taken back before the moves; what follows that is not its follow-up.
  const undone = actions.findIndex(({ action }, index) => index > changed && action === "undo");
  const end =
    name === "open" && changed >= 0 ? changed : changed >= 0 && undone >= 0 ? undone : actions.length;
  const phase = run.phases[name];
  const command = name === "open" ? "openProject" : "createWall";
  return {
    phase,
    receive: phase?.measures.find(
      (measure) => measure.name === PROFILE_MEASURES.receiveState && measure.command === command,
    ),
    core: at < 0 ? undefined : actions[at],
    after: at < 0 ? [] : actions.slice(at + 1, end),
  };
}

function stage(core: CoreAction | undefined, name: string): Sample | undefined {
  const found = core?.stages.find((candidate) => candidate.stage === name);
  return found === undefined ? undefined : { value: found.ms, count: found.count };
}

/** The time of the core outside its stages; missing if one of them is. */
function restOfCore(core: CoreAction | undefined): Sample | undefined {
  const stages = CORE_STAGES.map((name) => stage(core, name)?.value);
  return core === undefined || stages.some((value) => value === undefined)
    ? undefined
    : { value: core.ms - sum(stages as number[]) };
}

/**
 * Serializing the answer, the transfer and the parsing: the time from the call to the parsed
 * answer without the work of the core. The app serializes the answer once and the profile
 * measures just that, as the stage `json` outside of the time of the core
 * (`app/src-tauri/src/answer.rs`, #501).
 */
function transfer({ receive, core }: PhaseData): Sample | undefined {
  return receive === undefined || core === undefined
    ? undefined
    : { value: receive.ms - core.ms };
}

/** The runs of `setScene` called `name` until the first frame of `phase`. */
function setScene(phase: MeasuredPhase | undefined, name: string): Sample | undefined {
  const shownAt = phase?.shownAt ?? Infinity;
  const runs = (phase?.measures ?? []).filter(
    (measure) => measure.name === name && measure.start <= shownAt,
  );
  return runs.length === 0
    ? undefined
    : { value: sum(runs.map(({ ms }) => ms)), count: runs.length };
}

/** From the parsed answer to the first frame, without `setScene`. */
function drawing({ phase, receive }: PhaseData): Sample | undefined {
  const scene = setScene(phase, PROFILE_MEASURES.setScenePlan);
  return phase === undefined || phase.shownAt === null || receive === undefined || scene === undefined
    ? undefined
    : { value: phase.shownAt - (receive.start + receive.ms) - scene.value };
}

function untilShown({ phase, receive }: PhaseData): Sample | undefined {
  return phase === undefined || phase.shownAt === null || receive === undefined
    ? undefined
    : { value: phase.shownAt - receive.start };
}

/** The work of the core the UI asked for afterwards; missing unless it came to its end. */
function followUps({ phase, core, after }: PhaseData): Sample | undefined {
  return core === undefined || phase === undefined || phase.quietAt === null
    ? undefined
    : { value: sum(after.map(({ ms }) => ms)), count: after.length };
}

function answerSize(core: CoreAction | undefined): Sample | undefined {
  return typeof core?.answerBytes === "number" ? { value: core.answerBytes } : undefined;
}

/** The rows of the phase `name`; `model`: with the rows of the tab 3D. */
function rowsOf(name: "open" | "change", model: readonly Row[]): Row[] {
  const row = (label: string, of: (data: PhaseData) => Sample | undefined): Row => ({
    label,
    of: (run) => of(phaseData(run, name)),
  });
  return [
    row("t1 Laden", ({ core }) => stage(core, "load")),
    row("t1 Prüfen", ({ core }) => stage(core, "validate")),
    row("t2 Ableiten", ({ core }) => stage(core, "derive")),
    row("t3 OCCT", ({ core }) => stage(core, "occt")),
    row("t4 `ProjectState` bauen", ({ core }) => stage(core, "state")),
    row("Übriges im Backend", ({ core }) => restOfCore(core)),
    row("Backend gesamt", ({ core }) => (core === undefined ? undefined : { value: core.ms })),
    row("t5 + t6 JSON, IPC und Parsen", transfer),
    row("davon t5 JSON serialisieren", ({ core }) => stage(core, "json")),
    ...model,
    row("t8 `setScene` Grundriss", ({ phase }) => setScene(phase, PROFILE_MEASURES.setScenePlan)),
    row("t9 React, Layout und Zeichnen (nicht trennbar)", drawing),
    row("Gesamt vom Aufruf bis zum Bild", untilShown),
    row("Folgeaufrufe im Backend danach", followUps),
    { ...row("Größe der Antwort", ({ core }) => answerSize(core)), format: sizeText },
  ];
}

const OPEN_ROWS = rowsOf("open", [
  {
    label: "t7 `setScene` 3D (erst im Tab 3D)",
    of: ({ phases }) => setScene(phases.model, PROFILE_MEASURES.setSceneModel),
  },
]);
const CHANGE_ROWS = rowsOf("change", []);

/** Each move of a wall in `run`, with the actions of the core up to its Rückgängig. */
function movesData(run: MeasuredRun): PhaseData[] {
  const actions = coreActions(run.log);
  const sent = actions.flatMap(({ action }, index) => (action === "move_objects" ? [index] : []));
  return (run.phases.moves ?? []).map((phase, move) => {
    const at = sent[move];
    const undone = actions.findIndex(
      ({ action }, index) => at !== undefined && index > at && action === "undo",
    );
    return {
      phase,
      receive: phase.measures.find(
        (measure) => measure.name === PROFILE_MEASURES.receiveState && measure.command === "moveObjects",
      ),
      core: at === undefined ? undefined : actions[at],
      after: at === undefined ? [] : actions.slice(at + 1, undone < 0 ? actions.length : undone),
    };
  });
}

/** The way from sending the command to the frame with the moved wall. */
function commandToFrame({ phase }: PhaseData): Sample | undefined {
  const found = phase?.measures.find(
    (measure) => measure.name === PROFILE_MEASURES.commandToFrame && measure.command === "moveObjects",
  );
  return found === undefined ? undefined : { value: found.ms };
}

/** The bytes of all answers of `meshes` after the move; missing while there is no such call. */
function meshesSize({ after }: PhaseData): Sample | undefined {
  const calls = after.filter(({ action }) => action === "meshes");
  return calls.length === 0 || calls.some(({ answerBytes }) => answerBytes === null)
    ? undefined
    : { value: sum(calls.map(({ answerBytes }) => answerBytes!)), count: calls.length };
}

/** A row of the moves: a value of each move, not of each run. */
interface MoveRow {
  readonly label: string;
  readonly of: (data: PhaseData) => Sample | undefined;
  readonly format?: (value: number) => string;
}

const MOVE_ROWS: readonly MoveRow[] = [
  { label: "Senden bis gezeichnet", of: commandToFrame },
  { label: "Backend gesamt", of: ({ core }) => (core === undefined ? undefined : { value: core.ms }) },
  { label: "t5 + t6 JSON, IPC und Parsen", of: transfer },
  {
    label: "t8 `setScene` Grundriss",
    of: ({ phase }) => setScene(phase, PROFILE_MEASURES.setScenePlan),
  },
  { label: "Folgeaufrufe im Backend danach", of: followUps },
  { label: "Größe der Antwort (Zustand)", of: ({ core }) => answerSize(core), format: sizeText },
  { label: "Größe der Antworten von `meshes()`", of: meshesSize, format: sizeText },
];

/** The mean of `row` over all moves of `runs`, with the range and how often it ran. */
function moveCell(row: MoveRow, runs: readonly MeasuredRun[]): string {
  const samples = runs.flatMap((run) => movesData(run).flatMap((move) => row.of(move) ?? []));
  if (samples.length === 0) {
    return MISSING;
  }
  const format = row.format ?? timeText;
  const values = samples.map(({ value }) => value);
  const range = `(${format(Math.min(...values))} – ${format(Math.max(...values))})`;
  return `${format(sum(values) / values.length)} ${range}${countsText(samples)} · ${samples.length} Verschiebungen`;
}

/** How often the samples ran, e.g. „ · 3×“; empty if that is not counted. */
function countsText(samples: readonly Sample[]): string {
  const counts = unique(samples.map(({ count }) => count)).filter((count) => count !== undefined);
  return counts.length === 0 ? "" : ` · ${counts.sort((a, b) => a - b).join("/")}×`;
}

/** The tables of `runs` in Markdown: one per project, a row per stage, a column per build. */
export function measurementTable(runs: readonly MeasuredRun[]): string {
  return unique(runs.map(({ project }) => project))
    .map((project) => projectTable(project, runs.filter((run) => run.project === project)))
    .join("\n\n");
}

function projectTable(project: string, runs: readonly MeasuredRun[]): string {
  const columns = unique(runs.map(({ build }) => build)).map((build) =>
    runs.filter((run) => run.build === build),
  );
  const line = (cells: readonly string[]) => `| ${cells.join(" | ")} |`;
  // A phase that left nothing in any column is one row that says so, not a page of them.
  const section = <Of extends { readonly label: string }>(
    title: string,
    rows: readonly Of[],
    text: (row: Of, column: readonly MeasuredRun[]) => string,
  ) => {
    const values = rows.map((row) => columns.map((column) => text(row, column)));
    return values.every((cells) => cells.every((text) => text === MISSING))
      ? [line([`**${title}** (alle Stufen)`, ...columns.map(() => MISSING)])]
      : [
          line([`**${title}**`, ...columns.map(() => "")]),
          ...rows.map((row, index) => line([row.label, ...values[index]!])),
        ];
  };
  return [
    `### ${project}`,
    "",
    line(["Stufe", ...columns.map(([run]) => run!.build)]),
    line(["---", ...columns.map(() => "---")]),
    line(["Ergebnis", ...columns.map(outcome)]),
    ...(runs.some(({ notes }) => notes?.length) ? [line(["Hinweis", ...columns.map(notesOf)])] : []),
    ...section("Öffnen", OPEN_ROWS, cell),
    ...section("Wand anlegen", CHANGE_ROWS, cell),
    ...section("Wand verschieben", MOVE_ROWS, moveCell),
  ].join("\n");
}

/** How many of `runs` came to their end, and why the others did not. */
function outcome(runs: readonly MeasuredRun[]): string {
  const failures = runs.flatMap(({ failure }) => (failure === null ? [] : [shortReason(failure)]));
  const reasons = counted(failures).map((reason) => `; ${reason}`);
  return `${runs.length - failures.length} von ${runs.length} ganz gemessen${reasons.join("")}`;
}

function notesOf(runs: readonly MeasuredRun[]): string {
  return counted(runs.flatMap(({ notes }) => notes ?? [])).join("; ") || "–";
}

/** Each of `texts` once, with how often it is there. */
function counted(texts: readonly string[]): string[] {
  return unique(texts).map((text) => `${texts.filter((other) => other === text).length}× ${text}`);
}

/**
 * `reason` for a cell: of an error of WebDriver its kind and what the script was doing, which
 * stands after its details; anything else on one line, cut when long. The raw log and
 * `laeufe.json` have the whole text.
 */
function shortReason(reason: string): string {
  const [, kind, doing] = /^WebDriverError: ([a-z ]+):.* (beim \S.*)$/s.exec(reason) ?? [];
  const text = kind !== undefined && doing !== undefined ? `WebDriver: ${kind} ${doing}` : reason;
  const line = text.replace(/\s*[|\r\n]+\s*/g, " ");
  return line.length <= MAX_REASON ? line : `${line.slice(0, MAX_REASON - 1)}…`;
}

/** The median of `row` over `runs`, with the range of several and how often it ran. */
function cell(row: Row, runs: readonly MeasuredRun[]): string {
  const samples = runs.flatMap((run) => row.of(run) ?? []);
  if (samples.length === 0) {
    return MISSING;
  }
  const format = row.format ?? timeText;
  const values = samples.map(({ value }) => value).sort((a, b) => a - b);
  const range =
    values.length === 1 ? "" : ` (${format(values[0]!)} – ${format(values[values.length - 1]!)})`;
  const of = samples.length === runs.length ? "" : ` · ${samples.length} von ${runs.length} Läufen`;
  return `${format(median(values))}${range}${countsText(samples)}${of}`;
}

/** The median of `sorted`, which is not empty. */
export function median(sorted: readonly number[]): number {
  const middle = sorted.length / 2;
  return (sorted[Math.ceil(middle) - 1]! + sorted[Math.floor(middle)]!) / 2;
}

/** `ms` for a cell, in seconds from one on. */
export function timeText(ms: number): string {
  if (Math.abs(ms) >= 1000) {
    return `${decimal(ms / 1000, 1)} s`;
  }
  return `${decimal(ms, ms !== 0 && Math.abs(ms) < 10 ? 1 : 0)} ms`;
}

function sizeText(bytes: number): string {
  return bytes >= 100_000 ? `${decimal(bytes / 1_000_000, 1)} MB` : `${decimal(bytes / 1000, 1)} kB`;
}

function decimal(value: number, digits: number): string {
  return value.toFixed(digits).replace(".", ",");
}

function sum(values: readonly number[]): number {
  return values.reduce((total, value) => total + value, 0);
}

function unique<T>(values: readonly T[]): T[] {
  return [...new Set(values)];
}
