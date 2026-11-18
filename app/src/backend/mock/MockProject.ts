/*
 * The open project of the mock: its state, its Undo Steps and the Change Entries of each
 * change, like the orchestrator keeps them. A change comes in as a {@link MockChange} with the
 * name of its Undo Step and the reason it was not done, and goes out as the `ChangeResult` the
 * core answers with, the way `Orchestrator::apply` does it.
 */

import type {
  CadAttributeKind,
  ChangeEntry,
  ChangeResult,
  ComponentEntry,
  ErrorMessage,
  HistoryCommit,
  ModelBranch,
  ProjectDiagnostic,
  ProjectState,
  RenovationFilter,
  Result,
  WorkingChanges,
} from "../BackendClient";
import { mockLockedForAi } from "../MockComponents";
import { MOCK_ATTRIBUTES, mockRecordPath, type MockAttributes } from "./Attributes";
import {
  NO_COMMIT_YET,
  branchExists,
  branchIsCurrent,
  branchMissing,
  branchNameError,
  branchNotDeletable,
  switchBlocked,
} from "./Branches";
import { NO_PROJECT_INFO, type MockProjectInfo } from "./ProjectSettings";
import { openingMisfitErrors } from "./Openings";
import { derivedState } from "./Scene";
import type { MockWallParameters } from "./WallParameters";
import { workingChanges } from "./WorkingChanges";

/**
 * A folder on disk: a Formwerk project with the state the core would load from it, or a
 * folder that is no Formwerk project, with the names of the files in it (none: an empty
 * folder). `workingChanges` says whether the project changed since its last Model Commit
 * (or was never committed); left out, there is nothing to commit.
 */
export type MockFolder =
  | {
      project: ProjectState;
      workingChanges?: boolean;
      /**
       * The Bauteil-Liste the core gives for the project (`componentList`, #224), with windows,
       * doors and names; left out, the walls of its scenes.
       */
      components?: ComponentEntry[];
      /**
       * The history of the project (#362), the newest commit first, each with the names of the
       * branches at it (`main` at the head if none names it); left out, a project without
       * Working Changes has one commit, from its opening. Every branch holds the opened state.
       */
      history?: HistoryCommit[];
    }
  | { files: string[] };

/**
 * The state of the open project that an Undo Step restores: the project state, and beside it
 * what the mock keeps of the project that the project state does not hold.
 */
export interface MockProjectState {
  readonly project: ProjectState;
  /**
   * The parameter values the changes gave the walls, by wall ID, besides those the scenes
   * hold (see `wallParameters`).
   */
  readonly parameters: ReadonlyMap<string, MockWallParameters>;
  /** The project info, given by „Projekt-Einstellungen ändern“. */
  readonly projectInfo: MockProjectInfo;
  /** The CAD Attributes, given by „Attribute ändern“. */
  readonly attributes: MockAttributes;
  /** The components locked for the AI (#225), by „AI Access ändern“. */
  readonly lockedForAi: ReadonlySet<string>;
}

/**
 * The highest numbers of the IDs given out, like `id-counters.json`: Rückgängig of a new wall
 * does not give its ID out again.
 */
export interface MockIdNumbers {
  /** Of the walls of the folder. */
  readonly wall: number;
  /** Of the slabs of the folder (#303). */
  readonly slab: number;
  /** Of the windows of the folder (#331); left out, none were given out. */
  readonly window?: number;
  /** Of the doors of the folder (#335); left out, none were given out. */
  readonly door?: number;
  /** Of the Storeys of the folder. */
  readonly storey: number;
  /** Of the CAD Attributes, per ID prefix. */
  readonly attributes: ReadonlyMap<string, number>;
}

/**
 * Where the mock counts the IDs it gave out: walls and Storeys per folder, CAD Attributes per
 * ID prefix. They outlast closing the project.
 */
export interface MockIdCounters {
  readonly walls: Map<string, number>;
  /** The slabs per folder (#303); left out, none were given out. */
  readonly slabs?: Map<string, number>;
  /** The windows per folder (#331); left out, none were given out. */
  readonly windows?: Map<string, number>;
  /** The doors per folder (#335); left out, none were given out. */
  readonly doors?: Map<string, number>;
  readonly storeys: Map<string, number>;
  readonly attributes: Map<string, number>;
}

/** What a change makes of the open project, see {@link MockChange}. */
export type MockOutcome =
  /** Accepted: the project has `state` now, one Undo Step; the IDs up to `numbers` are out. */
  | {
      readonly status: "changed";
      readonly state: MockProjectState;
      readonly numbers: Partial<MockIdNumbers>;
      readonly notice: string | null;
    }
  /** Accepted, but nothing changed: no Undo Step, like the core. */
  | { readonly status: "unchanged"; readonly notice: string | null }
  /**
   * Blocked by the kernel's Validation Errors `errors`; nothing changes. With `after`, the state
   * the change would have made, whose warnings the report carries like the kernel's.
   */
  | {
      readonly status: "blocked";
      readonly errors: readonly ProjectDiagnostic[];
      readonly after?: MockProjectState;
    }
  /** Blocked with `message` as it is, without a report; nothing changes. */
  | { readonly status: "refused"; readonly message: string }
  /** The kernel's error for an invalid change, in its wording. */
  | { readonly status: "invalid"; readonly message: string };

/**
 * A change of the mock: what it makes of the state of the open project, with the IDs given out
 * so far `numbers`. It changes nothing itself; {@link MockProject.apply} applies its outcome.
 */
export type MockChange = (state: MockProjectState, numbers: MockIdNumbers) => MockOutcome;

/** The change made the project `state`, with the IDs up to `numbers` and `notice`. */
export function changedTo(
  state: MockProjectState,
  {
    numbers = {},
    notice = null,
  }: { numbers?: Partial<MockIdNumbers>; notice?: string | null } = {},
): MockOutcome {
  return { status: "changed", state, numbers, notice };
}

/** The change changed nothing, with `notice`. */
export function noChange(notice: string | null = null): MockOutcome {
  return { status: "unchanged", notice };
}

/**
 * The kernel blocks the change with the Validation Errors `errors`. Its report holds the
 * diagnostics of the project after the change, which the mock knows with `after`, the state
 * the change would have made (#302); without, those of the state before.
 */
export function blockedBy(
  errors: readonly ProjectDiagnostic[],
  after?: MockProjectState,
): MockOutcome {
  return after === undefined ? { status: "blocked", errors } : { status: "blocked", errors, after };
}

/** The change is blocked with `message`, e.g. by the AI (#223). */
export function refusedWith(message: string): MockOutcome {
  return { status: "refused", message };
}

/** The change is invalid: the kernel's error `message`. */
export function invalid(message: string): MockOutcome {
  return { status: "invalid", message };
}

/** The Undo Steps of the changes that may mend an opening that does not fit (#352). */
const MENDING_STEPS: ReadonlySet<string> = new Set([
  "In Wand einpassen",
  "Öffnung verschieben",
  "Löschen",
  "Öffnung in andere Wand verschieben",
]);

/** What names a misfit, as the kernel compares errors of two states: opening and message. */
function misfitKey(error: ProjectDiagnostic): string {
  return `${error.recordPath}
${error.message}`;
}

/**
 * A Model Commit of the mock on a branch: its ID, the state it holds and the commit before it
 * (`null` for the first), which tells the commits a branch holds alone (#361).
 */
interface MockCommit {
  readonly id: string;
  readonly state: MockProjectState;
  readonly parent: MockCommit | null;
}

/** The author the mock gives every Model Commit, as the tests of the core do. */
const MOCK_AUTHOR = "Erika Mustermann";

/** The time of the commit a folder opens with, in seconds, and the time between two commits. */
const MOCK_START_TIME = 1_700_000_000;
const MOCK_COMMIT_INTERVAL = 60;

/** ID of the commit a folder opened without Working Changes stands on. */
const OPENED_COMMIT_ID = "0".repeat(40);

/** Most Undo Steps kept, as in the core; with one more, the oldest falls out. */
const MAX_UNDO_STEPS = 100;

/** An Undo Step of the mock: the name of the change and the state of the project around it. */
interface MockUndoStep {
  readonly name: string;
  readonly before: MockProjectState;
  readonly after: MockProjectState;
}

/**
 * The open project of the mock in its folder of `folders`, the disk of the mock: it starts
 * with the project there, the CAD Attributes `attributes` and no Undo Steps, and writes every
 * change back into the folder, as Working Changes. The IDs it gives out it counts in
 * `counters`.
 */
export class MockProject {
  readonly folder: string;
  /** The Bauteil-Liste the folder gives (see {@link MockFolder}). */
  readonly components: readonly ComponentEntry[] | undefined;
  readonly #folders: Map<string, MockFolder>;
  readonly #counters: MockIdCounters;
  #state: MockProjectState;
  /**
   * The state of the last Model Commit, against which the Working Changes compare (#357);
   * `null` before the first one. A folder opened without Working Changes counts as committed.
   */
  #committed: MockProjectState | null;
  /**
   * The Model Branches (#360) by name, each with its last Model Commit (`null` before the
   * first one), and the name of the current one, whose commit is {@link #committed}.
   */
  readonly #branches = new Map<string, MockCommit | null>();
  #currentBranch = "main";
  /** The commits of the history (#362), the newest first, without the names of branches. */
  #commits: HistoryCommit[] = [];
  /** The state each commit of {@link #commits} holds; a seeded history holds the opened one. */
  readonly #commitStates = new Map<string, MockProjectState>();
  /** The Undo Steps, the latest last; like the core, they last as long as the project is open. */
  #undoSteps: MockUndoStep[] = [];
  #redoSteps: MockUndoStep[] = [];
  /** The Pen Set chosen for the floor plan of each Storey, by its ID, for the session (#185). */
  readonly #planPenSets = new Map<string, string>();
  #renovationFilter: RenovationFilter = "all";

  constructor(
    folder: string,
    folders: Map<string, MockFolder>,
    {
      attributes = MOCK_ATTRIBUTES,
      counters = { walls: new Map(), storeys: new Map(), attributes: new Map() },
    }: { attributes?: MockAttributes; counters?: MockIdCounters } = {},
  ) {
    const contents = folders.get(folder);
    if (contents === undefined || !("project" in contents)) {
      throw new Error(`„${folder}“ holds no project of the mock.`);
    }
    this.folder = folder;
    this.components = contents.components;
    this.#folders = folders;
    this.#counters = counters;
    this.#state = {
      project: contents.project,
      parameters: new Map(),
      projectInfo: NO_PROJECT_INFO,
      attributes,
      lockedForAi: mockLockedForAi(contents.components),
    };
    this.#committed = contents.workingChanges === true ? null : this.#state;
    if (contents.history !== undefined) {
      this.#commits = contents.history.map((commit) => ({ ...commit, branches: [] }));
      for (const commit of contents.history) {
        for (const name of commit.branches) {
          this.#branches.set(name, { id: commit.id, state: this.#state, parent: null });
        }
      }
      if (!this.#branches.has(this.#currentBranch)) {
        this.#branches.set(this.#currentBranch, { id: contents.history[0].id, state: this.#state, parent: null });
      }
      for (const commit of contents.history) {
        this.#commitStates.set(commit.id, this.#state);
      }
      this.#committed = this.#state;
    } else {
      this.#branches.set(
        this.#currentBranch,
        this.#committed === null ? null : { id: OPENED_COMMIT_ID, state: this.#committed, parent: null },
      );
      if (this.#committed !== null) {
        this.#commitStates.set(OPENED_COMMIT_ID, this.#committed);
        this.#commits = [
          {
            id: OPENED_COMMIT_ID,
            parents: [],
            title: "Stand beim Öffnen",
            description: "",
            warnings: [],
            author: MOCK_AUTHOR,
            time: MOCK_START_TIME,
            branches: [],
          },
        ];
      }
    }
  }

  /** The Working Changes since the last Model Commit, see {@link workingChanges}. */
  workingChanges(): WorkingChanges {
    return workingChanges(this.#committed, this.#state);
  }

  /**
   * A Model Commit `commitId` of the state now on the current branch: the Working Changes
   * start anew from it.
   */
  committed(commitId: string, title: string, description: string): void {
    const parent = this.#branches.get(this.#currentBranch)?.id;
    this.#committed = this.#state;
    this.#branches.set(this.#currentBranch, {
      id: commitId,
      state: this.#state,
      parent: this.#branches.get(this.#currentBranch) ?? null,
    });
    this.#commitStates.set(commitId, this.#state);
    this.#commits.unshift({
      id: commitId,
      parents: parent === undefined ? [] : [parent],
      title: title.trim(),
      description: description.trim(),
      warnings: [],
      author: MOCK_AUTHOR,
      time: MOCK_START_TIME + MOCK_COMMIT_INTERVAL * this.#commits.length,
      branches: [],
    });
  }

  /**
   * The history (#362): `limit` commits after the first `offset` ones, the newest first, with
   * the names of the branches at them, sorted. A commit comes before its parents, as the
   * core's order is topological.
   */
  history(offset: number, limit: number): HistoryCommit[] {
    return this.#commits.slice(offset, offset + limit).map((commit) => ({
      ...commit,
      branches: this.branches()
        .filter((branch) => branch.commitId === commit.id)
        .map((branch) => branch.name),
    }));
  }

  /** The commit `id` as a node of a branch: found in the commits the branches hold, else alone. */
  #commitNode(id: string): MockCommit {
    for (const tip of this.#branches.values()) {
      for (let walk = tip; walk !== null; walk = walk.parent) {
        if (walk.id === id) {
          return walk;
        }
      }
    }
    return { id, state: this.#commitStates.get(id) ?? this.#state, parent: null };
  }

  /**
   * „Branch hier anlegen“ (#362): the branch `name` at the commit `commitId`; the current
   * branch and the state stay. The core's message for an invalid or existing name.
   */
  createBranchAt(name: string, commitId: string): ModelBranch[] | string {
    const nameError = branchNameError(name);
    if (nameError !== null) {
      return nameError;
    }
    if (this.#branches.has(name)) {
      return branchExists(name);
    }
    const commit = this.#commits.find((candidate) => candidate.id === commitId);
    if (commit === undefined) {
      return `Der Commit ${commitId} ließ sich nicht lesen.`;
    }
    this.#branches.set(name, this.#commitNode(commit.id));
    return this.branches();
  }

  /**
   * „Verwerfen“ (#361): the state of the last Model Commit of the current branch is the
   * state of the project again, as Rückgängig back to it would give; without a commit
   * nothing changes, as in the core.
   */
  discardWorkingChanges(): void {
    if (this.#committed === null) {
      return;
    }
    this.#state = this.#committed;
    this.#folders.set(this.folder, {
      project: this.#committed.project,
      workingChanges: false,
      components: this.components === undefined ? undefined : [...this.components],
    });
  }

  /**
   * „Löschen“ of the branch `name` (#361), with the core's message for `main`, the current
   * branch and one that does not exist; the Model Branches after it.
   */
  deleteBranch(name: string): ModelBranch[] | string {
    if (name === "main") {
      return branchNotDeletable(name);
    }
    if (!this.#branches.has(name)) {
      return branchMissing(name);
    }
    if (name === this.#currentBranch) {
      return branchIsCurrent(name);
    }
    this.#branches.delete(name);
    return this.branches();
  }

  /**
   * How many commits of the branch `name` stand in no other branch (#361): the ones its
   * last commit reaches that no other branch reaches; `null` if there is no such branch.
   */
  unmergedCommits(name: string): number | null {
    const tip = this.#branches.get(name);
    if (tip === undefined) {
      return null;
    }
    const reached = new Set<string>();
    for (const [other, commit] of this.#branches) {
      for (let walk = other === name ? null : commit; walk !== null; walk = walk.parent) {
        reached.add(walk.id);
      }
    }
    let count = 0;
    for (let walk = tip; walk !== null; walk = walk.parent) {
      count += reached.has(walk.id) ? 0 : 1;
    }
    return count;
  }

  /** Whether the state of the project is not that of the last Model Commit (#361). */
  hasWorkingChanges(): boolean {
    return this.#state !== this.#committed;
  }

  /** The Model Branches sorted by name, like the core (#360). */
  branches(): ModelBranch[] {
    return [...this.#branches]
      .sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0))
      .map(([name, commit]) => ({
        name,
        commitId: commit?.id ?? null,
        current: name === this.#currentBranch,
      }));
  }

  /**
   * „Neuer Branch“: the branch `name` at the last commit of the current one becomes the
   * current one; the state, its Working Changes and the Undo Steps stay. The core's message
   * for an invalid or existing name or before the first commit.
   */
  createBranch(name: string): ModelBranch[] | string {
    const nameError = branchNameError(name);
    if (nameError !== null) {
      return nameError;
    }
    if (this.#branches.has(name)) {
      return branchExists(name);
    }
    const commit = this.#branches.get(this.#currentBranch) ?? null;
    if (commit === null) {
      return NO_COMMIT_YET;
    }
    this.#branches.set(name, commit);
    this.#currentBranch = name;
    return this.branches();
  }

  /**
   * „Wechseln“: the state of the last commit of `name` becomes the state of the project,
   * without Undo Steps, as after opening it; the session's Pen Sets and Umbau-Filter stay.
   * Working Changes block it; the core's message then. The current branch changes nothing.
   */
  switchBranch(name: string): ProjectState | string {
    if (!this.#branches.has(name)) {
      return branchMissing(name);
    }
    if (name === this.#currentBranch) {
      return this.answer();
    }
    // Rückgängig back to the commit gives its state again: no Working Changes, like Git.
    if (this.#state !== this.#committed) {
      return switchBlocked(name);
    }
    const commit = this.#branches.get(name) ?? null;
    if (commit === null) {
      return branchMissing(name);
    }
    this.#currentBranch = name;
    this.#committed = commit.state;
    this.#undoSteps = [];
    this.#redoSteps = [];
    this.#state = commit.state;
    this.#folders.set(this.folder, {
      project: commit.state.project,
      workingChanges: false,
      components: this.components === undefined ? undefined : [...this.components],
    });
    return this.answer();
  }

  /** The state of the project now. */
  get state(): MockProjectState {
    return this.#state;
  }

  /** The highest numbers of the IDs given out so far. */
  get numbers(): MockIdNumbers {
    return {
      wall: this.#counters.walls.get(this.folder) ?? 0,
      slab: this.#counters.slabs?.get(this.folder) ?? 0,
      window: this.#counters.windows?.get(this.folder) ?? 0,
      door: this.#counters.doors?.get(this.folder) ?? 0,
      storey: this.#counters.storeys.get(this.folder) ?? 0,
      attributes: new Map(this.#counters.attributes),
    };
  }

  /**
   * Applies `change`, like the orchestrator: an accepted one that changes something is the
   * Undo Step `stepName` on top of Rückgängig (the oldest falls out beyond 100), empties
   * Wiederholen and answers with its Change Entries; a blocked one answers with the message
   * starting with `notDone`, e.g. „Die Wand wurde nicht angelegt: …“, and changes nothing.
   */
  apply(change: MockChange, stepName: string, notDone: string): Result<ChangeResult, ErrorMessage> {
    const before = this.#state;
    const outcome = change(before, this.numbers);
    switch (outcome.status) {
      case "invalid":
        return { status: "error", error: { message: outcome.message } };
      case "refused":
        return ok({
          status: "blocked",
          report: [],
          message: outcome.message,
          state: this.answer(),
          entries: [],
        });
      case "blocked": {
        const state = this.answer();
        return ok({
          status: "blocked",
          report:
            outcome.after === undefined
              ? [...structuredClone(state.diagnostics), ...outcome.errors]
              : reportAfter(
                  derivedState(outcome.after, this.#planPenSets, this.#renovationFilter, NO_HISTORY)
                    .diagnostics,
                  outcome.errors,
                ),
          message: `${notDone}: ${outcome.errors.map((diagnostic) => diagnostic.message).join("; ")}.`,
          state,
          entries: [],
        });
      }
      case "unchanged":
        return accepted(this.answer(), [], outcome.notice);
      case "changed": {
        // An opening that does not fit into its wall is a Validation Error (#352), which
        // blocks the change like any other. The changes that mend it only refuse a new one.
        const known = new Set(openingMisfitErrors(before).map(misfitKey));
        const misfits = openingMisfitErrors(outcome.state).filter(
          (error) => !MENDING_STEPS.has(stepName) || !known.has(misfitKey(error)),
        );
        if (misfits.length > 0) {
          return this.apply(() => blockedBy(misfits, outcome.state), stepName, notDone);
        }
        const { wall, slab, window, door, storey, attributes } = outcome.numbers;
        if (wall !== undefined) {
          this.#counters.walls.set(this.folder, wall);
        }
        if (slab !== undefined) {
          this.#counters.slabs?.set(this.folder, slab);
        }
        if (window !== undefined) {
          this.#counters.windows?.set(this.folder, window);
        }
        if (door !== undefined) {
          this.#counters.doors?.set(this.folder, door);
        }
        if (storey !== undefined) {
          this.#counters.storeys.set(this.folder, storey);
        }
        for (const [prefix, number] of attributes ?? []) {
          this.#counters.attributes.set(prefix, number);
        }
        const step: MockUndoStep = { name: stepName, before, after: outcome.state };
        this.#undoSteps.push(step);
        if (this.#undoSteps.length > MAX_UNDO_STEPS) {
          this.#undoSteps.shift();
        }
        this.#redoSteps = [];
        this.#write(outcome.state);
        return accepted(this.answer(), changeEntries(before, outcome.state), outcome.notice);
      }
    }
  }

  /** Rückgängig: the state before the latest Undo Step; nothing to undo is an error. */
  undo(): Result<ChangeResult, ErrorMessage> {
    return this.#step("undo");
  }

  /** Wiederholen: the state after the latest undone step; nothing to redo is an error. */
  redo(): Result<ChangeResult, ErrorMessage> {
    return this.#step("redo");
  }

  /**
   * Draws the floor plan of `storeyId` with the Pen Set `penSetId` (`null`: the first again),
   * for the session only: no Working Change, no Undo Step (#185).
   */
  choosePlanPenSet(storeyId: string, penSetId: string | null): void {
    if (penSetId === null) {
      this.#planPenSets.delete(storeyId);
    } else {
      this.#planPenSets.set(storeyId, penSetId);
    }
  }

  /** The Umbau-Filter of the session (#326), which the scenes and selections follow. */
  get renovationFilter(): RenovationFilter {
    return this.#renovationFilter;
  }

  /** Shows the components `filter` keeps, for the session only: no Working Change, no Undo Step. */
  chooseRenovationFilter(filter: RenovationFilter): void {
    this.#renovationFilter = filter;
  }

  /**
   * The state of the project for an answer: a copy with the names of its next Undo Steps and
   * the scenes derived from it (see `derivedState`).
   */
  answer(): ProjectState {
    return derivedState(this.#state, this.#planPenSets, this.#renovationFilter, {
      undo: this.#undoSteps.at(-1)?.name ?? null,
      undoSteps: this.#undoSteps.map((step) => step.name).reverse(),
      redo: this.#redoSteps.at(-1)?.name ?? null,
    });
  }

  /**
   * Rückgängig or Wiederholen: the state before or after the next Undo Step that way. Every
   * step is accepted; the mock has no files to change outside it.
   */
  #step(direction: "undo" | "redo"): Result<ChangeResult, ErrorMessage> {
    const [from, to] =
      direction === "undo"
        ? [this.#undoSteps, this.#redoSteps]
        : [this.#redoSteps, this.#undoSteps];
    const step = from.pop();
    if (step === undefined) {
      return {
        status: "error",
        error: {
          message:
            direction === "undo"
              ? "Es gibt nichts rückgängig zu machen."
              : "Es gibt nichts zu wiederholen.",
        },
      };
    }
    to.push(step);
    const [start, end] =
      direction === "undo" ? [step.after, step.before] : [step.before, step.after];
    this.#write(end);
    return accepted(this.answer(), changeEntries(start, end));
  }

  /** `state` becomes the state of the project, written to its folder as Working Changes. */
  #write(state: MockProjectState): void {
    this.#state = state;
    this.#folders.set(this.folder, {
      project: state.project,
      workingChanges: true,
      components: this.components === undefined ? undefined : [...this.components],
    });
  }
}

/**
 * The highest number of `prefix` given out so far, like the kernel counts it: the higher of
 * the counter `counter` and of the highest number among the IDs `ids` of the form
 * `<prefix>-<digits>`; `storey-ground` does not count. The next ID gets one more.
 */
export function highestNumber(ids: readonly string[], prefix: string, counter: number): number {
  const numbered = new RegExp(`^${prefix}-(\\d+)$`);
  return Math.max(counter, ...ids.map((id) => Number(numbered.exec(id)?.[1] ?? 0)));
}

/** The ID `<prefix>-<number>` with three digits at least, e.g. `wall-007`. */
export function numberedId(prefix: string, number: number): string {
  return `${prefix}-${String(number).padStart(3, "0")}`;
}

/**
 * The next wall ID in `project`, whose folder gave out the wall numbers up to `given`, and its
 * number, like `IdAssignment` in the kernel: one more than the highest given out or shown.
 */
export function nextWall(
  project: ProjectState,
  given: number,
): { wallNumber: number; wallId: string } {
  const wallNumber = highestNumber(entityIdsOf(project), "wall", given) + 1;
  return { wallNumber, wallId: numberedId("wall", wallNumber) };
}

/**
 * The IDs of the components of `project` the mock knows: from its scenes, their windows and
 * doors (#331), which have no mesh yet, and its geometry hints.
 */
export function entityIdsOf(project: ProjectState): string[] {
  return [
    ...project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    ...project.scenes.flatMap((scene) => (scene.openings ?? []).map(({ entityId }) => entityId)),
    ...project.geometryHints.map((hint) => hint.entityId),
  ];
}

/** The Project Entities of a project state in the mock, by ID: their record and contents. */
export type MockEntities = Map<string, { recordPath: string; contents: string }>;

/**
 * The Project Entities of `state`, as the kernel indexes them: each 3D Object by its scene
 * data, meshes, Geometry Hints and parameters, each Storey and each CAD Attribute entry.
 */
export function mockEntities({ project, parameters, attributes }: MockProjectState): MockEntities {
  const entities: MockEntities = new Map();
  // A window or door lies in the folder of its wall (#331).
  const hosts = new Map(
    project.scenes.flatMap((scene) =>
      (scene.openings ?? []).map(({ entityId, hostId }) => [entityId, hostId] as const),
    ),
  );
  for (const entityId of entityIdsOf(project)) {
    const host = hosts.get(entityId);
    entities.set(entityId, {
      recordPath:
        host === undefined ? `objects/${entityId}/object.json` : `objects/${host}/${entityId}.json`,
      contents: JSON.stringify([
        project.scenes.map((scene) => [
          scene.walls.filter((wall) => wall.entityId === entityId),
          scene.meshes.filter((mesh) => mesh.entityId === entityId),
          // A slab by its scene data too, e.g. a cut-out the mock's mesh leaves out (#307)
          // or its slope arrows (#314).
          (scene.slabs ?? []).filter((slab) => slab.entityId === entityId),
          // Without its reveal, which follows from its values or those of its type: a change
          // to the type is no change of the window (#345).
          (scene.openings ?? [])
            .filter((opening) => opening.entityId === entityId)
            .map(({ reveal: _reveal, ...opening }) => opening),
        ]),
        project.geometryHints.filter((hint) => hint.entityId === entityId),
        parameters.get(entityId) ?? null,
      ]),
    });
  }
  for (const storey of project.storeys) {
    entities.set(storey.id, { recordPath: "storeys.json", contents: JSON.stringify(storey) });
  }
  for (const kind of Object.keys(attributes) as CadAttributeKind[]) {
    for (const entry of attributes[kind]) {
      entities.set(entry.id, { recordPath: mockRecordPath(kind), contents: JSON.stringify(entry) });
    }
  }
  return entities;
}

/**
 * The Change Entries from the state `from` to `to`, like the kernel's Change Summary: one per
 * entity that is new, different or gone; updated first, then created, then deleted, each by
 * record path and ID.
 */
function changeEntries(from: MockProjectState, to: MockProjectState): ChangeEntry[] {
  const before = mockEntities(from);
  const after = mockEntities(to);
  const entries: ChangeEntry[] = [];
  for (const [entityId, entity] of after) {
    const old = before.get(entityId);
    if (old === undefined) {
      entries.push({ entityId, operation: "created", recordPath: entity.recordPath });
    } else if (old.recordPath !== entity.recordPath || old.contents !== entity.contents) {
      entries.push({ entityId, operation: "updated", recordPath: entity.recordPath });
    }
  }
  for (const [entityId, entity] of before) {
    if (!after.has(entityId)) {
      entries.push({ entityId, operation: "deleted", recordPath: entity.recordPath });
    }
  }
  const rank = { updated: 0, created: 1, deleted: 2 } as const;
  const order = (left: string, right: string) => (left < right ? -1 : left > right ? 1 : 0);
  return entries.sort(
    (left, right) =>
      rank[left.operation] - rank[right.operation] ||
      order(left.recordPath, right.recordPath) ||
      order(left.entityId, right.entityId),
  );
}

/** No Undo Steps, for a state that only gives its diagnostics. */
const NO_HISTORY: Pick<ProjectState, "undo" | "undoSteps" | "redo"> = {
  undo: null,
  undoSteps: [],
  redo: null,
};

/**
 * The report of a blocked change like the kernel's (#302): the diagnostics of the project
 * after it, `diagnostics`, with its Validation Errors `errors`, by record as the kernel
 * validates them, in each record its warnings first.
 */
function reportAfter(
  diagnostics: readonly ProjectDiagnostic[],
  errors: readonly ProjectDiagnostic[],
): ProjectDiagnostic[] {
  const path = ({ recordPath }: ProjectDiagnostic) => recordPath ?? "";
  // An error of `errors` that `diagnostics` hold already, e.g. an opening that does not fit,
  // is one entry of the report.
  const known = (error: ProjectDiagnostic) =>
    diagnostics.some(
      (diagnostic) =>
        path(diagnostic) === path(error) &&
        diagnostic.message === error.message &&
        diagnostic.severity === error.severity,
    );
  return [...diagnostics, ...errors.filter((error) => !known(error))].sort((a, b) =>
    path(a) < path(b) ? -1 : path(a) > path(b) ? 1 : 0,
  );
}

function ok(result: ChangeResult): Result<ChangeResult, ErrorMessage> {
  return { status: "ok", data: result };
}

/**
 * The answer to an accepted change with the Change Entries `entries`, none if it changed
 * nothing, after which the open project has the state `state`.
 */
function accepted(
  state: ProjectState,
  entries: ChangeEntry[],
  notice: string | null = null,
): Result<ChangeResult, ErrorMessage> {
  return ok({
    status: "accepted",
    report: structuredClone(state.diagnostics),
    message: null,
    // Like the core, left out without one.
    ...(notice === null ? {} : { notice }),
    state,
    entries,
  });
}
