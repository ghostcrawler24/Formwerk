/*
 * The open project of the mock: its state, its Undo Steps and the Change Entries of each
 * change, like the orchestrator keeps them. A change comes in as a {@link MockChange} with the
 * name of its Undo Step and the reason it was not done, and goes out as the `ChangeResult` the
 * core answers with, the way `Orchestrator::apply` does it.
 */

import type {
  AllStoreysScene,
  CadAttributeKind,
  ChangeEntry,
  ChangeResult,
  CommentThread,
  CompareBase,
  CompareModelScene,
  CompareScene,
  Note,
  ErrorMessage,
  HistoryCommit,
  MergeAnswer,
  MergeFix,
  MergeModelScene,
  MergeSceneSide,
  MergeScenes,
  MergeState,
  ModelBranch,
  MovedId,
  ProjectDiagnostic,
  ProjectIdAlias,
  ProjectRemote,
  PullOutcome,
  ProjectState,
  Result,
  StoreyScene,
  WorkingChanges,
} from "../BackendClient";
import { mockLockedForAi } from "../MockComponents";
import {
  MOCK_ATTRIBUTES,
  mockRecordPath,
  type MockAttributeEntry,
  type MockAttributes,
} from "./Attributes";
import {
  NO_COMMIT_YET,
  branchExists,
  branchIsCurrent,
  branchMissing,
  branchWithoutCommit,
  branchNameError,
  branchNotDeletable,
  switchBlocked,
  storeyMissingOnBranch,
} from "./Branches";
import { commentRecordPath, commentThreads } from "./Comments";
import { branchCodeProblem, suggestBranchCode } from "./BranchCodes";
import { compareModelScene, compareScene } from "./Compare";
import { noteRecordPath, notes } from "./Notes";
import {
  MockViewSessions,
  savedViewRecordPath,
  savedViews,
  savedViewWithoutPlan,
  type MockPlanDisplay,
  type MockPlans,
} from "./SavedViews";
import {
  MockMerge,
  NOT_DONE,
  RECORDS_WITHOUT_HOST_KINDS,
  moveOwnNewIds,
  recognisedByBranchId,
  sameNewId,
  sameNewIdMessage,
  switchToMainIds,
  withTakenOver,
  takeOver,
} from "./Merge";
import { onePartEach } from "./MergeDetails";
import { MockMeshes, mockContent, type MockContent } from "./Meshes";
import { NO_PROJECT_INFO, type MockProjectInfo } from "./ProjectSettings";
import { mockRenovationFilter } from "./RenovationFilter";
import { detachedErrors } from "./Openings";
import { pocketErrors } from "./Pockets";
import { comparedValues, cornerWindowErrors, partErrors } from "./OpeningSettings";
import { findPart, isValueOf, ownWithoutParts, partsOf } from "./PartDetails";
import {
  NO_REMOTE,
  noUpstream,
  PULL_BLOCKED,
  PUSH_NOT_FAST_FORWARD,
  REMOTE_NAME,
  REMOTE_NOT_EMPTY,
  type MockRemote,
} from "./Remote";
import { derivedState } from "./Scene";
import {
  branchIdScheme,
  idForm,
  MockIdRandom,
  nextBranchId,
  type MockBranchIdScheme,
} from "./Ids";
import { objectRecordPath, undrawnAmong, type MockListedComponent } from "./Undrawn";
import { stairRecordPath, stairsOf, type MockStair } from "./Stairs";
import { viewOverrideRecordPath, viewOverrides } from "./ViewOverrides";
import { viewRecordPath, views } from "./Views";
import type { MockWallParameters } from "./WallParameters";
import { mockRecords, workingChanges } from "./WorkingChanges";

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
      components?: MockListedComponent[];
      /** The stairs of the project (#604), which its scenes draw from here (#609); left out, none. */
      stairs?: readonly MockStair[];
      /**
       * The history of the project (#362), the newest commit first, each with the names of the
       * branches at it (`main` at the head if none names it); left out, a project without
       * Working Changes has one commit, from its opening. Every branch holds the opened state.
       */
      history?: HistoryCommit[];
      /**
       * A branch from before the ID system of ADR 0019 (#465) on which the project opens, with
       * Working Changes, so opening asks before it migrates it (`idMigrationPending`); `main`
       * is at the same commit. Left out, the project opens on `main`.
       */
      idMigrationPending?: string;
      /**
       * Why the migration of `idMigrationPending` failed (#678): the state says so until it is
       * tried again, which works in the mock.
       */
      idMigrationFailure?: string;
    }
  | { files: string[] };

/**
 * The state of the open project that an Undo Step restores: the project state, and beside it
 * what the mock keeps of the project that the project state does not hold.
 */
export interface MockProjectState {
  readonly project: MockContent;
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
  /** The geometry of every mesh a scene of the open project named (#620). */
  readonly meshes: MockMeshes;
  /** The Bauteil-Liste the folder gives (see {@link MockFolder}), without what was deleted. */
  readonly components?: readonly MockListedComponent[];
  /** The Comment Threads (#383), by ID; left out, none. */
  readonly comments?: readonly CommentThread[];
  /** The Notes (#384), by ID; left out, none. */
  readonly notes?: readonly Note[];
  /** The stairs (#604), by ID; left out, none. */
  readonly stairs?: readonly MockStair[];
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
  /** Of the stairs of the folder (#604); left out, none were given out. */
  readonly stair?: number;
  /** Of the Freiformen, promoted details and Objekte of the folder (#647); left out, none. */
  readonly freeform?: number;
  readonly part?: number;
  readonly generic?: number;
  /** Of the Storeys of the folder. */
  readonly storey: number;
  /** Of the Comment Threads of the folder (#383); left out, none were given out. */
  readonly comment?: number;
  /** Of the Notes of the folder (#384); left out, none were given out. */
  readonly note?: number;
  /** Of the Views of the folder (#577); left out, none were given out. */
  readonly view?: number;
  /** Of the Saved Views of the folder (#580); left out, none were given out. */
  readonly "saved-view"?: number;
  /** Of the View Overrides of the folder (#591); left out, none were given out. */
  readonly override?: number;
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
  /** The stairs per folder (#604); left out, none were given out. */
  readonly stairs?: Map<string, number>;
  /** The Freiformen, promoted details and Objekte per folder (#647), likewise. */
  readonly freeforms?: Map<string, number>;
  readonly parts?: Map<string, number>;
  readonly generics?: Map<string, number>;
  readonly storeys: Map<string, number>;
  /** The Comment Threads per folder (#383); left out, none were given out. */
  readonly comments?: Map<string, number>;
  /** The Notes per folder (#384); left out, none were given out. */
  readonly notes?: Map<string, number>;
  /** The Views per folder (#577); left out, none were given out. */
  readonly views?: Map<string, number>;
  /** The Saved Views per folder (#580); left out, none were given out. */
  readonly savedViews?: Map<string, number>;
  /** The View Overrides per folder (#591); left out, none were given out. */
  readonly overrides?: Map<string, number>;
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
  state: Omit<MockProjectState, "project"> & { readonly project: ProjectState },
  {
    numbers = {},
    notice = null,
  }: { numbers?: Partial<MockIdNumbers>; notice?: string | null } = {},
): MockOutcome {
  return {
    status: "changed",
    state: { ...state, project: mockContent(state.project) },
    numbers,
    notice,
  };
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

/** The Undo Steps of the changes that may mend an opening that does not touch its wall. */
const MENDING_STEPS: ReadonlySet<string> = new Set([
  "In Wand einpassen",
  "Öffnung verschieben",
  "Löschen",
  "Öffnung in andere Wand verschieben",
]);

/** What names an error, as the kernel compares errors of two states: opening and message. */
function errorKey(error: ProjectDiagnostic): string {
  return `${error.recordPath}
${error.message}`;
}

/** The author the mock gives every Model Commit, as the tests of the core do. */
export const MOCK_AUTHOR = "Erika Mustermann";

/** The time of the commit a folder opens with, in seconds, and the time between two commits. */
const MOCK_START_TIME = 1_700_000_000;
const MOCK_COMMIT_INTERVAL = 60;

/** A Model Commit of the mock on a branch: its ID, the state it holds and its parents. */
export interface MockCommit {
  readonly id: string;
  readonly state: MockProjectState;
  /** The IDs of the commits before it, two for a merge commit (#363). */
  readonly parents: readonly string[];
  /**
   * The highest numbers of the IDs given out up to it, like the `id-counters.json` it holds
   * (#367): a branch counts on from its own commit.
   */
  readonly numbers?: MockIdNumbers;
  /**
   * The Branch Codes of the `branch-codes.json` it holds by branch name (#455); none while the
   * record has no entry.
   */
  readonly codes?: Readonly<Record<string, string>>;
  /**
   * The Zuordnungstabelle it holds (#461): the Branch ID and Main ID of every object that
   * arrived in `main` in it or before it, as `mainIds` of the Provenance files of its merges
   * and take-overs; a later merge recognises the objects by it (#459).
   */
  readonly mainIds?: readonly (readonly [string, string])[];
  /**
   * The take-overs into `main` it holds or holds before it (#453), like the Provenance files
   * `takeOver`: the commit taken from and the Branch IDs that got their Main ID. A later merge
   * takes the objects as that commit has them as its common state.
   */
  readonly takeOvers?: readonly MockTakeOverLog[];
}

/** A take-over into `main` as {@link MockCommit.takeOvers} holds it. */
interface MockTakeOverLog {
  readonly source: string;
  readonly branchIds: readonly string[];
}

/** The kinds of {@link MockIdNumbers} counted per folder, by their ID prefix (#367). */
const FOLDER_NUMBERS = [
  "wall",
  "slab",
  "window",
  "door",
  "stair",
  "freeform",
  "part",
  "generic",
  "storey",
  "comment",
  "note",
  "view",
  "saved-view",
  "override",
] as const;

/** The prefixes of the IDs of the components no scene draws, each with its counter (#647). */
export const UNDRAWN_PREFIXES = ["freeform", "part", "generic"] as const;

/** The branch into which an object arrives with its Main ID (#458, ADR 0019). */
const MAIN_BRANCH = "main";

/** The core's message while a merge runs, for switching or creating a branch (#363). */
export const SWITCH_WHILE_MERGING = "Während eines Merge lässt sich der Branch nicht wechseln.";

/** The core's message without a running merge (#363). */
export const NO_MERGE = "Es läuft kein Merge.";

/** The core's message for a merge or a Pull (#406) while a merge runs. */
export const MERGE_RUNS = "Es läuft schon ein Merge.";

/** The core's message when Working Changes block the start of a merge, also of „In main mergen“. */
export const MERGE_BLOCKED =
  "Ein Merge braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";
/** The core's messages of „Branch aktualisieren“ (#459). */
const UPDATE_ON_MAIN =
  "Branch aktualisieren holt main in einen anderen Branch; main selbst ist schon aktuell.";
const UPDATE_BLOCKED =
  "Branch aktualisieren braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";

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
  readonly #folders: Map<string, MockFolder>;
  readonly #counters: MockIdCounters;
  /** Where the random parts of Branch IDs come from (#456); the client shares it. */
  readonly #idRandom: MockIdRandom;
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
  /**
   * The current branch from before the ID system (#465) whose migration waits for the answer
   * to the question about its Working Changes; `null` without one.
   */
  #idMigrationPending: string | null = null;
  #idMigrationFailure: string | null = null;
  /** The commits of the history (#362), the newest first, without the names of branches. */
  #history: HistoryCommit[] = [];
  /** Every Model Commit by ID, for the common state of two branches (#363). */
  readonly #commits = new Map<string, MockCommit>();
  /** The Remote (#405) with its address; `null` while the project is connected with none. */
  #remote: { readonly address: string; readonly repository: MockRemote<MockCommit> } | null = null;
  /**
   * The remote-tracking branches (#405) by the name of the branch, each with the ID of the
   * commit the Remote had at the last Push or Fetch.
   */
  readonly #tracking = new Map<string, string>();
  /** The branches with an Upstream, set by their first Push (#405). */
  readonly #upstreams = new Set<string>();
  /** The merge that runs (#363), at most one; it lives while the project is open. */
  #merge: MockMerge | null = null;
  /**
   * The Main IDs „Auswahl in main übernehmen“ gave out (Branch ID, Main ID) since the last
   * commit (#460): the next commit holds them as `mainIds`, which a later merge recognises the
   * objects by. One whose object is gone (Rückgängig) does not count, but the number stays used.
   */
  #takenOver: [string, string][] = [];
  /** The take-overs of {@link #takenOver} with the commit taken from (#453). */
  #takeOvers: MockTakeOverLog[] = [];
  /** The Undo Steps, the latest last; like the core, they last as long as the project is open. */
  #undoSteps: MockUndoStep[] = [];
  #redoSteps: MockUndoStep[] = [];
  /** The Umbau-Filter chosen for 3D (#326); `null` for the first. */
  #renovationFilter: string | null = null;
  /** The open Saved Views and what was set of a view and is not saved, for the session (#581, #583). */
  readonly viewSessions = new MockViewSessions();
  /** What has another ID since the merge that gave the state `state` (#463, #579). */
  #moved: { readonly state: MockProjectState; readonly ids: MovedId[] } | null = null;

  constructor(
    folder: string,
    folders: Map<string, MockFolder>,
    {
      attributes = MOCK_ATTRIBUTES,
      counters = { walls: new Map(), storeys: new Map(), attributes: new Map() },
      idRandom = MockIdRandom.seeded(1),
    }: { attributes?: MockAttributes; counters?: MockIdCounters; idRandom?: MockIdRandom } = {},
  ) {
    const contents = folders.get(folder);
    if (contents === undefined || !("project" in contents)) {
      throw new Error(`„${folder}“ holds no project of the mock.`);
    }
    this.folder = folder;
    this.#folders = folders;
    this.#counters = counters;
    this.#idRandom = idRandom;
    this.#state = {
      project: mockContent(contents.project),
      parameters: new Map(),
      projectInfo: NO_PROJECT_INFO,
      attributes,
      lockedForAi: mockLockedForAi(contents.components),
      meshes: new MockMeshes(),
      ...(contents.components === undefined ? {} : { components: contents.components }),
      ...(contents.stairs === undefined ? {} : { stairs: contents.stairs }),
    };
    this.#committed = contents.workingChanges === true ? null : this.#state;
    if (contents.idMigrationPending !== undefined) {
      this.#idMigrationPending = contents.idMigrationPending;
      this.#idMigrationFailure = contents.idMigrationFailure ?? null;
      this.#currentBranch = contents.idMigrationPending;
      // The state opened is the last commit; the Working Changes come on top (below).
      this.#committed = this.#state;
    }
    if (contents.history !== undefined) {
      this.#history = contents.history.map((commit) => ({ ...commit, branches: [] }));
      for (const commit of contents.history) {
        this.#commits.set(commit.id, {
          id: commit.id,
          state: this.#state,
          parents: [...commit.parents],
        });
      }
      for (const commit of contents.history) {
        for (const name of commit.branches) {
          this.#branches.set(name, this.#commits.get(commit.id) ?? null);
        }
      }
      if (!this.#branches.has(this.#currentBranch)) {
        this.#branches.set(this.#currentBranch, this.#commits.get(contents.history[0].id) ?? null);
      }
      this.#committed = this.#state;
    } else {
      const opened =
        this.#committed === null
          ? null
          : { id: OPENED_COMMIT_ID, state: this.#committed, parents: [], numbers: this.numbers };
      this.#branches.set(this.#currentBranch, opened);
      if (opened !== null) {
        this.#commits.set(opened.id, opened);
        this.#history = [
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
    if (this.#idMigrationPending !== null) {
      this.#branches.set("main", this.#branches.get(this.#currentBranch) ?? null);
      // Its Working Changes: the state open differs from the last commit.
      this.#state = { ...this.#state };
      folders.set(folder, { ...contents, workingChanges: true });
    }
  }

  /** The Working Changes since the last Model Commit, see {@link workingChanges}. */
  workingChanges(): WorkingChanges {
    const current = { ...this.#state, project: this.checked };
    // Nothing to compare: every state has them (#629), also of a project with many components.
    return workingChanges(this.#state === this.#committed ? current : this.#committed, current);
  }

  /**
   * The project state now with every diagnostic the core checks it for: on `main` the Validation
   * Errors `branchIdOnMain` too, which block a Model Commit like every other (#544).
   */
  get checked(): MockContent {
    const { project } = this.#state;
    return this.#currentBranch === "main"
      ? { ...project, diagnostics: [...project.diagnostics, ...branchIdsOnMain(this.#state)] }
      : project;
  }

  /**
   * The floor plan of the Storey `storeyId` compared with `base` (#386, #394), see
   * `mock/Compare.ts`; with `branch`, of a view on that branch: the state of its last commit
   * instead of the state now; with `savedView`, as that Saved View is shown (#599). The core's
   * message for a base or branch it cannot read, and for a Saved View that does not exist or,
   * without `branch`, is not open.
   */
  compareScene(
    storeyId: string,
    base: CompareBase,
    branch: string | null,
    savedView: string | null,
  ): CompareScene | string {
    const committed = this.#compareBase(base);
    if (typeof committed === "string") {
      return committed;
    }
    const subject = branch === null ? this.#state : this.branchState(branch);
    if (typeof subject === "string") {
      return subject;
    }
    const plans = this.#storeyPlans(storeyId, savedView);
    if (typeof plans === "string") {
      return plans;
    }
    if (
      branch === null &&
      savedView !== null &&
      !this.plans().open.some(({ viewId }) => viewId === savedView)
    ) {
      return savedViewWithoutPlan(savedView);
    }
    return compareScene(
      storeyId,
      { state: subject, branch },
      committed,
      plans,
    );
  }

  /**
   * The Compare Mode of the 3D view (#390) against `base` (#394), see `mock/Compare.ts`; with
   * `branch`, of a 3D view on that branch (#393): the state of its last commit.
   */
  compareModelScene(base: CompareBase, branch: string | null): CompareModelScene | string {
    const committed = this.#compareBase(base);
    if (typeof committed === "string") {
      return committed;
    }
    const subject = branch === null ? this.#state : this.branchState(branch);
    if (typeof subject === "string") {
      return subject;
    }
    return compareModelScene(
      subject,
      committed,
      this.#storeysAsShown(),
      this.renovation,
    );
  }

  /**
   * The commit the Compare Mode compares with (#394): the last of the current branch (`null`
   * before the first), of the branch named or the commit of the history; the core's message
   * for a branch that does not exist or has no commit and for an unknown commit.
   */
  #compareBase(base: CompareBase): MockCommit | null | string {
    switch (base.kind) {
      case "lastCommit":
        return this.#branches.get(this.#currentBranch) ?? null;
      case "branch":
        if (!this.#branches.has(base.name)) {
          return branchMissing(base.name);
        }
        return this.#branches.get(base.name) ?? branchWithoutCommit(base.name);
      case "commit":
        return this.#commits.get(base.id) ?? `Der Commit ${base.id} ließ sich nicht lesen.`;
    }
  }

  /**
   * A Model Commit `commitId` of the state now on the current branch: the Working Changes
   * start anew from it.
   */
  committed(commitId: string, title: string, description: string): void {
    const parent = this.#branches.get(this.#currentBranch) ?? null;
    this.#record(
      {
        id: commitId,
        state: this.#state,
        parents: parent === null ? [] : [parent.id],
        // The record `branch-codes.json` stays as the last commit has it (#455).
        codes: parent?.codes,
        // The Zuordnungstabelle of the last commit and the Main IDs a take-over gave out
        // since (#460).
        mainIds: [...(parent?.mainIds ?? []), ...this.#taken()],
        takeOvers: [...(parent?.takeOvers ?? []), ...this.#takenSince()],
      },
      title,
      description,
    );
    this.#takenOver = [];
    this.#takeOvers = [];
  }

  /** The take-overs of {@link #takeOvers} with the Branch IDs whose object the state has. */
  #takenSince(): MockTakeOverLog[] {
    const taken = new Set(this.#taken().map(([branchId]) => branchId));
    return this.#takeOvers
      .map(({ source, branchIds }) => ({ source, branchIds: branchIds.filter((id) => taken.has(id)) }))
      .filter(({ branchIds }) => branchIds.length > 0);
  }

  /** The Main IDs of {@link #takenOver} whose object the state has. */
  #taken(): [string, string][] {
    const records = mockRecords(this.#state);
    return this.#takenOver.filter(([, mainId]) => records.has(mainId));
  }

  /**
   * `commit` becomes the last one of the current branch and its state the committed one; it
   * is the newest entry of the history (#362).
   */
  #record(commit: MockCommit, title: string, description: string): void {
    const recorded = { ...commit, numbers: commit.numbers ?? this.numbers };
    this.#committed = recorded.state;
    this.#commits.set(recorded.id, recorded);
    this.#branches.set(this.#currentBranch, recorded);
    this.#history.unshift({
      id: recorded.id,
      parents: [...recorded.parents],
      title: title.trim(),
      description: description.trim(),
      warnings: [],
      author: MOCK_AUTHOR,
      time: MOCK_START_TIME + MOCK_COMMIT_INTERVAL * this.#history.length,
      branches: [],
    });
  }

  /** The numbers counted per folder become those of `numbers`, as a checkout writes them. */
  #restoreNumbers(numbers: MockIdNumbers): void {
    this.#counters.walls.set(this.folder, numbers.wall);
    this.#counters.slabs?.set(this.folder, numbers.slab);
    this.#counters.windows?.set(this.folder, numbers.window ?? 0);
    this.#counters.doors?.set(this.folder, numbers.door ?? 0);
    this.#counters.stairs?.set(this.folder, numbers.stair ?? 0);
    this.#counters.freeforms?.set(this.folder, numbers.freeform ?? 0);
    this.#counters.parts?.set(this.folder, numbers.part ?? 0);
    this.#counters.generics?.set(this.folder, numbers.generic ?? 0);
    this.#counters.storeys.set(this.folder, numbers.storey);
    this.#counters.comments?.set(this.folder, numbers.comment ?? 0);
    this.#counters.notes?.set(this.folder, numbers.note ?? 0);
    this.#counters.views?.set(this.folder, numbers.view ?? 0);
    this.#counters.savedViews?.set(this.folder, numbers["saved-view"] ?? 0);
    this.#counters.overrides?.set(this.folder, numbers.override ?? 0);
  }

  /**
   * The history (#362): `limit` commits after the first `offset` ones, the newest first, with
   * the names of the branches at them, sorted. A commit comes before its parents, as the
   * core's order is topological.
   */
  history(offset: number, limit: number): HistoryCommit[] {
    return this.#history.slice(offset, offset + limit).map((commit) => {
      const remoteBranches = [...this.#tracking]
        .filter(([, id]) => id === commit.id)
        .map(([name]) => `${REMOTE_NAME}/${name}`)
        .sort();
      return {
        ...commit,
        branches: this.branches()
          .filter((branch) => branch.remoteOnly !== true && branch.commitId === commit.id)
          .map((branch) => branch.name),
        // As in the core, left out while there are none (#405).
        ...(remoteBranches.length > 0 ? { remoteBranches } : {}),
      };
    });
  }

  /**
   * „Branch hier anlegen“ (#362): the branch `name` at the commit `commitId`; the current
   * branch and the state stay. The core's message for an invalid or existing name.
   */
  createBranchAt(name: string, code: string | null, commitId: string): ModelBranch[] | string {
    if (this.#merge !== null) {
      return SWITCH_WHILE_MERGING;
    }
    const codeError = this.#newBranchCodeError(code);
    if (codeError !== null) {
      return codeError;
    }
    const nameError = branchNameError(name);
    if (nameError !== null) {
      return nameError;
    }
    if (this.#branches.has(name)) {
      return branchExists(name);
    }
    const commit = this.#commits.get(commitId);
    if (commit === undefined) {
      return `Der Commit ${commitId} ließ sich nicht lesen.`;
    }
    this.#branches.set(name, commit);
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
      stairs: this.#state.stairs,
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

  /** The IDs of the commit `id` and of all that it comes from. */
  #ancestors(id: string): Set<string> {
    const found = new Set<string>();
    const queue = [id];
    while (queue.length > 0) {
      const next = queue.pop()!;
      if (!found.has(next)) {
        found.add(next);
        queue.push(...(this.#commits.get(next)?.parents ?? []));
      }
    }
    return found;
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
      if (other !== name && commit !== null) {
        this.#ancestors(commit.id).forEach((id) => reached.add(id));
      }
    }
    return tip === null ? 0 : [...this.#ancestors(tip.id)].filter((id) => !reached.has(id)).length;
  }

  /** Whether the state of the project is not that of the last Model Commit (#361). */
  hasWorkingChanges(): boolean {
    return this.#state !== this.#committed;
  }

  /**
   * The Model Branches sorted by name, like the core (#360), each with its Upstream, ahead
   * and behind as of the last Push or Fetch (#405).
   */
  branches(): ModelBranch[] {
    const local = [...this.#branches].map(([name, commit]) => {
        const tracked = this.#tracking.get(name);
        const upstream =
          commit === null || tracked === undefined || !this.#upstreams.has(name)
            ? null
            : {
                name: `${REMOTE_NAME}/${name}`,
                ahead: this.#onlyIn(commit.id, tracked),
                behind: this.#onlyIn(tracked, commit.id),
              };
        const branchCode = commit?.codes?.[name];
        return {
          name,
          commitId: commit?.id ?? null,
          current: name === this.#currentBranch,
          // As in the core, left out without one.
          ...(upstream === null ? {} : { upstream }),
          ...(branchCode === undefined ? {} : { branchCode }),
        };
    });
    // The branches only in the Remote (#407), as of the last Fetch, without an Upstream.
    const remoteOnly = [...this.#tracking]
      .filter(([name]) => !this.#branches.has(name))
      .map(([name, commitId]): ModelBranch => {
        const branchCode = this.#commits.get(commitId)?.codes?.[name];
        return {
          name,
          commitId,
          current: false,
          remoteOnly: true,
          ...(branchCode === undefined ? {} : { branchCode }),
        };
      });
    return [...local, ...remoteOnly].sort((left, right) =>
      left.name < right.name ? -1 : left.name > right.name ? 1 : 0,
    );
  }

  /** How many commits `tip` comes from (itself included) that `other` does not. */
  #onlyIn(tip: string, other: string): number {
    const reached = this.#ancestors(other);
    return [...this.#ancestors(tip)].filter((id) => !reached.has(id)).length;
  }

  /**
   * The project opened by cloning `repository` at `address` into its folder (#407): it is the
   * Remote, holds every commit of it and stands on `branch`, its standard branch, with its
   * Upstream; the other branches of the Remote are listed as remote-only. The commits take
   * this folder as their project folder.
   */
  adoptClone(address: string, repository: MockRemote<MockCommit>, branch: string): void {
    this.#remote = { address, repository };
    this.#commits.clear();
    for (const [id, { commit }] of repository.commits) {
      this.#commits.set(id, this.#inThisFolder(commit));
    }
    this.#history = [...repository.commits.values()]
      .map(({ entry }) => ({ ...entry, branches: [] }))
      .sort((left, right) => right.time - left.time);
    const tip = this.#commits.get(repository.branches.get(branch) ?? "") ?? null;
    this.#branches.clear();
    this.#branches.set(branch, tip);
    this.#currentBranch = branch;
    this.#tracking.clear();
    repository.branches.forEach((id, name) => this.#tracking.set(name, id));
    this.#upstreams.add(branch);
    if (tip !== null) {
      this.#state = tip.state;
      this.#committed = tip.state;
      if (tip.numbers !== undefined) {
        this.#restoreNumbers(tip.numbers);
      }
      this.#folders.set(this.folder, {
        project: tip.state.project,
        workingChanges: false,
        stairs: tip.state.stairs,
      });
    }
    this.#undoSteps = [];
    this.#redoSteps = [];
  }

  /** `commit` of a project in another folder as a commit of this project. */
  #inThisFolder(commit: MockCommit): MockCommit {
    const { project } = commit.state;
    return project.folder === this.folder
      ? commit
      : { ...commit, state: { ...commit.state, project: { ...project, folder: this.folder } } };
  }

  /** The Remote of the project (#405); `null` without one. */
  remote(): ProjectRemote | null {
    return this.#remote === null ? null : { address: this.#remote.address };
  }

  /**
   * „Mit Remote verbinden“ (#405): `repository` at `address` becomes the Remote, and the
   * current branch is pushed there if it has a commit; the core's message for a repository
   * that is not empty, and nothing set.
   */
  connectRemote(address: string, repository: MockRemote<MockCommit>): ModelBranch[] | string {
    if (repository.branches.size > 0) {
      return REMOTE_NOT_EMPTY;
    }
    this.#remote = { address, repository };
    return (this.#branches.get(this.#currentBranch) ?? null) === null
      ? this.branches()
      : this.push();
  }

  /**
   * Push (#405): the commits of the current branch go to the Remote, which makes it its
   * Upstream; the core's message without a Remote, and for a Remote with commits the branch
   * does not have, which then stays as it is.
   */
  push(): ModelBranch[] | string {
    if (this.#remote === null) {
      return NO_REMOTE;
    }
    const name = this.#currentBranch;
    const tip = this.#branches.get(name) ?? null;
    if (tip === null) {
      return branchMissing(name);
    }
    const { repository } = this.#remote;
    const theirs = repository.branches.get(name);
    const reached = this.#ancestors(tip.id);
    if (theirs !== undefined && !reached.has(theirs)) {
      return PUSH_NOT_FAST_FORWARD;
    }
    for (const id of reached) {
      const commit = this.#commits.get(id);
      const entry = this.#history.find((each) => each.id === id);
      if (commit !== undefined && entry !== undefined && !repository.commits.has(id)) {
        repository.commits.set(id, { commit, entry });
      }
    }
    repository.branches.set(name, tip.id);
    this.#tracking.set(name, tip.id);
    this.#upstreams.add(name);
    return this.branches();
  }

  /**
   * Fetch (#405): the commits of the Remote the project does not know go into its history,
   * the newest first, and the remote-tracking branches name the commits of the Remote; the
   * branches and the state stay. The core's message without a Remote.
   */
  fetch(): ModelBranch[] | string {
    if (this.#remote === null) {
      return NO_REMOTE;
    }
    const { repository } = this.#remote;
    const fetched = [...repository.commits.values()]
      .filter(({ commit }) => !this.#commits.has(commit.id))
      .sort((left, right) => right.entry.time - left.entry.time);
    for (const { commit } of fetched) {
      this.#commits.set(commit.id, this.#inThisFolder(commit));
    }
    this.#history.unshift(...fetched.map(({ entry }) => entry));
    this.#tracking.clear();
    repository.branches.forEach((id, name) => this.#tracking.set(name, id));
    return this.branches();
  }

  /**
   * Whether the current branch moved on in the Remote since the last Fetch or Push (#464):
   * then a Push of a commit made on what was fetched is refused, as `PushNotFastForward` of
   * the core. `false` without a Remote.
   */
  remoteMovedOn(): boolean {
    if (this.#remote === null) {
      return false;
    }
    const name = this.#currentBranch;
    const theirs = this.#remote.repository.branches.get(name);
    return theirs !== undefined && theirs !== this.#tracking.get(name);
  }

  /**
   * Why a Pull (#406) cannot start, as the core checks before its Fetch: while a merge runs,
   * without a Remote and for a branch without an Upstream; `null` if it can.
   */
  pullRefusal(): string | null {
    if (this.#merge !== null) {
      return MERGE_RUNS;
    }
    if (this.#remote === null) {
      return NO_REMOTE;
    }
    return this.#upstreams.has(this.#currentBranch) ? null : noUpstream(this.#currentBranch);
  }

  /**
   * Pull (#406), like `pull_remote` of the core after {@link pullRefusal}: Working Changes
   * block it; then a Fetch, and without new commits of the Upstream nothing to do, without
   * commits of its own the fast-forward to them, as a switch of branch loads a commit, and
   * otherwise the merge of `origin/<Branch>` into the branch.
   */
  pull(): PullOutcome | string {
    const refusal = this.pullRefusal();
    if (refusal !== null) {
      return refusal;
    }
    if (this.#state !== this.#committed) {
      return PULL_BLOCKED;
    }
    const branches = this.fetch();
    if (typeof branches === "string") {
      return branches;
    }
    const name = this.#currentBranch;
    const upstream = branches.find((branch) => branch.name === name)?.upstream;
    const theirs = this.#commits.get(this.#tracking.get(name) ?? "");
    if (upstream === undefined || upstream === null || theirs === undefined) {
      return noUpstream(name);
    }
    if (upstream.behind === 0) {
      return { kind: "upToDate", branches };
    }
    if (upstream.ahead === 0) {
      this.#checkOut(theirs);
      return { kind: "fastForwarded", project: this.answer() };
    }
    const merge = this.#startMerge(upstream.name, theirs);
    if (typeof merge === "string") {
      return merge;
    }
    // On `main` the own new objects whose Main IDs the Upstream gave out moved up (#463).
    const moved = (this.#merge?.moved ?? []).map(([from, to]) => ({ from, to }));
    return { kind: "merging", merge, moved };
  }

  /**
   * „Neuer Branch“: the branch `name` at the last commit of the current one becomes the
   * current one; the state, its Working Changes and the Undo Steps stay. The core's message
   * for an invalid or existing name or before the first commit.
   */
  createBranch(name: string, code: string | null): ModelBranch[] | string {
    if (this.#merge !== null) {
      return SWITCH_WHILE_MERGING;
    }
    const codeError = this.#newBranchCodeError(code);
    if (codeError !== null) {
      return codeError;
    }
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
   * The first commit of a new branch (#455): "Branch <Name> angelegt (Kürzel <Code>)" adds its
   * entry to `branch-codes.json` on top of the last commit of the current branch `name` and
   * nothing else, so the Working Changes stay. `code` is the one given or, without one, the
   * suggestion.
   */
  recordBranchCode(commitId: string, name: string, code: string | null): void {
    const resolved = code ?? this.suggestBranchCode(name).code;
    this.#commitBranchCode(commitId, name, resolved, `Branch ${name} angelegt (Kürzel ${resolved})`);
  }

  /** "Kürzel ändern" (#455): the commit of the current branch with its new code. */
  changeBranchCode(commitId: string, name: string, code: string): ModelBranch[] | string {
    if (name === "main") {
      return `Der Branch „${name}“ hat kein Kürzel.`;
    }
    if (name !== this.#currentBranch) {
      return "Das Kürzel lässt sich nur für den aktuellen Branch ändern.";
    }
    const problem = this.checkBranchCode(code, name);
    if (problem !== null) {
      return problem;
    }
    const before = this.#branches.get(name)?.codes?.[name];
    if (before === code) {
      return this.branches();
    }
    this.#commitBranchCode(
      commitId,
      name,
      code,
      `Kürzel von ${name} geändert (${before ?? "–"} → ${code})`,
    );
    return this.branches();
  }

  #commitBranchCode(commitId: string, name: string, code: string, title: string): void {
    const parent = this.#branches.get(this.#currentBranch);
    if (parent === null || parent === undefined) {
      return;
    }
    // The state of its parent: only the record changes, the Working Changes stay.
    this.#record(
      {
        id: commitId,
        state: parent.state,
        parents: [parent.id],
        numbers: parent.numbers,
        codes: { ...parent.codes, [name]: code },
        mainIds: parent.mainIds,
      },
      title,
      "",
    );
  }

  /**
   * The migration of the current branch from before the ID system (#465), once its Working
   * Changes are committed or discarded: a commit „ID-System umgestellt“ `commitId` that gives
   * it its Branch Code (the suggestion for its name). The mock renames no IDs: what its
   * branches from before drew is not told apart from `main`. The core's message while Working
   * Changes block it, but after a failure (#678) the state that asks about them.
   */
  migrateCurrentBranch(commitId: string): ProjectState | string {
    const name = this.#idMigrationPending;
    if (name === null) {
      return this.answer();
    }
    const failed = this.#idMigrationFailure !== null;
    this.#idMigrationFailure = null;
    if (this.hasWorkingChanges()) {
      return failed ? this.answer() : switchBlocked(name);
    }
    const code = this.suggestBranchCode(name).code;
    this.#commitBranchCode(commitId, name, code, "ID-System umgestellt");
    this.#idMigrationPending = null;
    return this.answer();
  }

  /** The Branch Code of the current branch (#455); `null` for `main` and without an entry. */
  currentBranchCode(): string | null {
    return this.#branches.get(this.#currentBranch)?.codes?.[this.#currentBranch] ?? null;
  }

  /**
   * Every known Branch Code with its branch, without the entry of `ownBranch`: those of the
   * last commit of every local branch and of every branch of the Remote as of the last Fetch.
   */
  #knownCodes(ownBranch: string | null): Map<string, string> {
    const taken = new Map<string, string>();
    const tips = [
      ...this.#branches.values(),
      ...[...this.#tracking.values()].map((id) => this.#commits.get(id) ?? null),
    ];
    for (const tip of tips) {
      for (const [branch, code] of Object.entries(tip?.codes ?? {})) {
        if (branch !== ownBranch && !taken.has(code)) {
          taken.set(code, branch);
        }
      }
    }
    return taken;
  }

  /** The code suggested for the new branch `name`, see `Orchestrator::suggest_branch_code`. */
  suggestBranchCode(name: string): { code: string; message?: string } {
    const taken = this.#knownCodes(null);
    const code = suggestBranchCode(name, (candidate) => taken.has(candidate));
    const message = branchCodeProblem(code, taken);
    return message === null ? { code } : { code, message };
  }

  /** Why `code` cannot be a Branch Code, see `Orchestrator::check_branch_code`. */
  checkBranchCode(code: string, ownBranch: string | null): string | null {
    return branchCodeProblem(code, this.#knownCodes(ownBranch));
  }

  /** The core's message if `code` (the suggestion without one) cannot be the code of a new branch. */
  #newBranchCodeError(code: string | null): string | null {
    return code === null ? null : this.checkBranchCode(code, null);
  }

  /**
   * „Wechseln“: the state of the last commit of `name` becomes the state of the project,
   * without Undo Steps, as after opening it; the session's Pen Sets and Umbau-Filter stay.
   * Working Changes block it; the core's message then. The current branch changes nothing.
   */
  switchBranch(name: string): ProjectState | string {
    if (this.#merge !== null) {
      return SWITCH_WHILE_MERGING;
    }
    // A branch only in the Remote (#407) becomes a local one, with its Upstream, by the switch.
    const remoteCommit = this.#branches.has(name)
      ? undefined
      : this.#commits.get(this.#tracking.get(name) ?? "");
    if (!this.#branches.has(name) && remoteCommit === undefined) {
      return branchMissing(name);
    }
    if (name === this.#currentBranch) {
      return this.answer();
    }
    // Rückgängig back to the commit gives its state again: no Working Changes, like Git.
    if (this.#state !== this.#committed) {
      return switchBlocked(name);
    }
    if (remoteCommit !== undefined) {
      this.#branches.set(name, remoteCommit);
      this.#upstreams.add(name);
    }
    const commit = this.#branches.get(name) ?? null;
    if (commit === null) {
      return branchMissing(name);
    }
    this.#currentBranch = name;
    this.#checkOut(commit);
    return this.answer();
  }

  /**
   * `commit` becomes the last one of the current branch, and its state the state of the
   * project, without Undo Steps, as after opening it.
   */
  #checkOut(commit: MockCommit): void {
    // As in the core, a checkout drops the question of the migration (#465).
    this.#idMigrationPending = null;
    this.#idMigrationFailure = null;
    this.#branches.set(this.#currentBranch, commit);
    this.#committed = commit.state;
    if (commit.numbers !== undefined) {
      this.#restoreNumbers(commit.numbers);
    }
    this.#undoSteps = [];
    this.#redoSteps = [];
    this.#state = commit.state;
    this.#folders.set(this.folder, {
      project: commit.state.project,
      workingChanges: false,
      components: this.components === undefined ? undefined : [...this.components],
      stairs: this.#state.stairs,
    });
  }

  /**
   * „In <aktuell> mergen“ (#363), like `Orchestrator::merge_start`: the merge of `source` into
   * the current branch, against their common state. The core's message if it is refused.
   */
  mergeStart(source: string): MergeState | string {
    if (this.#merge !== null) {
      return MERGE_RUNS;
    }
    if (this.#state !== this.#committed) {
      return MERGE_BLOCKED;
    }
    if (!this.#branches.has(source)) {
      return branchMissing(source);
    }
    return this.#startMerge(source, this.#branches.get(source) ?? null);
  }

  /**
   * Why „Branch aktualisieren“ (#459) cannot start, as the core checks before its Fetch: on
   * `main`, while a merge runs and with Working Changes; `null` if it can.
   */
  updateRefusal(): string | null {
    if (this.#currentBranch === MAIN_BRANCH) {
      return UPDATE_ON_MAIN;
    }
    if (this.#merge !== null) {
      return MERGE_RUNS;
    }
    return this.#state !== this.#committed ? UPDATE_BLOCKED : null;
  }

  /**
   * „Branch aktualisieren“ (#459), like `update_branch` of the core after
   * {@link updateRefusal}: with a Remote a Fetch, then the merge of `origin/main` (the Upstream
   * of `main`), else of `main`, into the current branch. The core's message if it is refused.
   */
  updateBranch(): MergeState | string {
    const refusal = this.updateRefusal();
    if (refusal !== null) {
      return refusal;
    }
    if (this.#remote !== null) {
      const fetched = this.fetch();
      if (typeof fetched === "string") {
        return fetched;
      }
    }
    const upstream = this.#upstreams.has(MAIN_BRANCH)
      ? this.#commits.get(this.#tracking.get(MAIN_BRANCH) ?? "")
      : undefined;
    return upstream === undefined
      ? this.#startMerge(MAIN_BRANCH, this.#branches.get(MAIN_BRANCH) ?? null)
      : this.#startMerge(`${REMOTE_NAME}/${MAIN_BRANCH}`, upstream);
  }

  /**
   * The merge of `source` at the commit `incoming` into the current branch, after the checks
   * of {@link mergeStart}; also for a Pull (#406), whose `source` is the Upstream. Like the
   * kernel, an object that came into `main` since is recognised first (#459): the sides that
   * still have its Branch ID get its Main ID, from the merge commits both branches come from.
   */
  #startMerge(source: string, incoming: MockCommit | null): MergeState | string {
    const target = this.#currentBranch;
    const nothingToMerge = `Es gibt nichts zu mergen: „${source}“ hat keinen Commit, der nicht schon in „${target}“ ist.`;
    const current = this.#branches.get(target) ?? null;
    if (incoming === null || current === null) {
      return nothingToMerge;
    }
    const base = this.#mergeBase(current.id, incoming.id);
    if (base === null) {
      return `„${source}“ und „${target}“ haben keinen gemeinsamen Stand.`;
    }
    if (base.id === incoming.id) {
      return nothingToMerge;
    }
    const mainIds = new Map(
      [...this.#ancestors(current.id), ...this.#ancestors(incoming.id)].flatMap(
        (id) => this.#commits.get(id)?.mainIds ?? [],
      ),
    );
    // A take-over into `main` since the common state gives it the objects as taken over (#453).
    const before = new Set((base.takeOvers ?? []).map(takeOverKey));
    let common = base.state;
    const since = [...(current.takeOvers ?? []), ...(incoming.takeOvers ?? [])];
    for (const log of since.filter((log, index) => {
      const key = takeOverKey(log);
      return !before.has(key) && since.findIndex((other) => takeOverKey(other) === key) === index;
    })) {
      const source = this.#commits.get(log.source)?.state;
      if (source !== undefined) {
        common = withTakenOver(common, source, log.branchIds);
      }
    }
    // An object both sides have under the Main ID of the same Branch ID is one object (#453).
    const fromBranch = (state: MockProjectState, tip: string) =>
      branchIdsOf(state, [...this.#ancestors(tip)].flatMap((id) => this.#commits.get(id)?.mainIds ?? []), mainIds);
    const ours = fromBranch(this.#state, current.id);
    const theirs = fromBranch(incoming.state, incoming.id);
    const sameEntity = (id: string) => ours.get(id) !== undefined && ours.get(id) === theirs.get(id);
    let sides = recognisedByBranchId(
      { base: common, target: this.#state, incoming: incoming.state },
      mainIds,
    );
    const numbers = new Map<string, number>(
      FOLDER_NUMBERS.map((prefix) => [
        prefix,
        Math.max(
          ...[this.numbers, base.numbers, incoming.numbers].map((side) => side?.[prefix] ?? 0),
        ),
      ]),
    );
    // A detail both sides promoted is one `part` with one ID (#647).
    const onePart = onePartEach(
      sides,
      target === MAIN_BRANCH ? "incoming" : "target",
      numbers,
      sameEntity,
    );
    if (typeof onePart === "string") {
      return sameNewIdMessage(onePart);
    }
    sides = onePart.sides;
    const isSame = (id: string) => sameEntity(id) || onePart.same.has(id);
    // Then into `main` the own new Main IDs the source gave out meanwhile move up (#463).
    let moved = onePart.moved;
    if (target === MAIN_BRANCH) {
      const own = moveOwnNewIds(sides, numbers, isSame);
      sides = own.sides;
      moved = [...moved, ...own.moved];
    }
    // The same new ID on both sides stops the merge otherwise (ADR 0019, no renumbering).
    const same = sameNewId(sides, isSame);
    if (same !== null) {
      return sameNewIdMessage(same);
    }
    this.#merge = new MockMerge(
      source,
      target,
      incoming.id,
      current.id,
      sides,
      moved,
      onePart.mainIds,
    );
    return this.#merge.state();
  }

  /** The merge that runs (#363), `null` without one. */
  mergeState(): MergeState | null {
    return this.#merge?.state() ?? null;
  }

  /** Answers the entry `key` of the merge (#363); the core's message if it is refused. */
  mergeAnswer(key: string, answer: MergeAnswer): MergeState | string {
    if (this.#merge === null) {
      return NO_MERGE;
    }
    return this.#merge.answer(key, answer) ?? this.#merge.state();
  }

  /** „Alle behalten“ (#363). */
  mergeKeepAll(): MergeState | string {
    this.#merge?.keepAll();
    return this.#merge?.state() ?? NO_MERGE;
  }

  /** „Alle ohne Widerspruch übernehmen“ (#363). */
  mergeTakeAllWithoutConflict(): MergeState | string {
    this.#merge?.takeAllWithoutConflict();
    return this.#merge?.state() ?? NO_MERGE;
  }

  /**
   * The state of the last commit of the branch `name`, for a view on it (#385); the core's
   * message for a branch that does not exist or has no commit yet.
   */
  branchState(name: string): MockProjectState | string {
    if (!this.#branches.has(name)) {
      return branchMissing(name);
    }
    return this.#branches.get(name)?.state ?? branchWithoutCommit(name);
  }

  /**
   * The floor plan of the Storey `storeyId` on the branch `name` (#385), like
   * `Orchestrator::branch_scene`: of the state of its last commit, drawn as the View of the
   * Storey, or with `savedView` that Saved View (#599), is shown, without a checkout; the core's
   * message as for {@link branchState}, for a Storey the state lacks and for an ID that is no Saved
   * View.
   */
  branchScene(name: string, storeyId: string, savedView: string | null): StoreyScene | string {
    const state = this.branchState(name);
    if (typeof state === "string") {
      return state;
    }
    const plans = this.#storeyPlans(storeyId, savedView);
    if (typeof plans === "string") {
      return plans;
    }
    const scene = derivedState(state, plans, this.renovation, NO_HISTORY).scenes.find(
      (candidate) => candidate.storeyId === storeyId,
    );
    return scene ?? storeyMissingOnBranch(name, storeyId);
  }

  /**
   * „Aus Branch übernehmen“ (#389), like `Orchestrator::take_over_from_branch`: the components
   * `entityIds` of the last commit of the branch `name` come into the current state, against
   * the common state of both branches (see `takeOver` in `Merge.ts`), as the Undo Step „Aus
   * Branch übernehmen“; the counters take the highest number of both branches. The core's
   * message for the current branch, a branch that does not exist or has no commit, a current
   * branch without a commit and no common state.
   */
  takeOverFromBranch(name: string, entityIds: readonly string[]): Result<ChangeResult, ErrorMessage> {
    const refused = (message: string): Result<ChangeResult, ErrorMessage> => ({
      status: "error",
      error: { message },
    });
    const target = this.#currentBranch;
    if (name === target) {
      return refused(`„${name}“ ist der aktuelle Branch: Es gibt nichts zu übernehmen.`);
    }
    const current = this.#branches.get(target) ?? null;
    if (current === null) {
      return refused(`Der Branch „${target}“ hat noch keinen Commit.`);
    }
    if (!this.#branches.has(name)) {
      return refused(branchMissing(name));
    }
    const other = this.#branches.get(name) ?? null;
    if (other === null) {
      return refused(branchWithoutCommit(name));
    }
    const base = this.#mergeBase(current.id, other.id);
    if (base === null) {
      return refused(`„${name}“ und „${target}“ haben keinen gemeinsamen Stand.`);
    }
    const counters = new Map<string, number>();
    for (const numbers of [this.numbers, other.numbers]) {
      for (const prefix of FOLDER_NUMBERS) {
        counters.set(prefix, Math.max(counters.get(prefix) ?? 0, numbers?.[prefix] ?? 0));
      }
    }
    // What arrived in `main` before has its Main ID there, on the other branch still the
    // Branch ID (#460, like the start of a merge, #459).
    const known = new Map<string, string>([
      ...[...this.#ancestors(current.id), ...this.#ancestors(other.id)].flatMap(
        (id) => this.#commits.get(id)?.mainIds ?? [],
      ),
      ...this.#takenOver.filter(([, mainId]) => mockRecords(this.#state).has(mainId)),
    ]);
    return this.apply(
      (state) => {
        const sides = recognisedByBranchId(
          { base: base.state, target: state, incoming: other.state },
          known,
        );
        // What was taken over before is the same object: its record is replaced (#453).
        const before = new Set(known.values());
        const taken = takeOver(
          sides,
          entityIds.map((id) => known.get(id) ?? id),
          name,
          target,
          (id) => before.has(id),
        );
        if (typeof taken === "string") {
          return invalid(taken);
        }
        let result = taken.state;
        // Into `main` what comes with a Branch ID arrives for the first time and gets its Main
        // ID in the same Undo Step, in the order of its creation on the other branch (#460).
        if (target === MAIN_BRANCH) {
          const switched = switchToMainIds(result, counters, this.#creationOrder(current.id, other.id));
          result = switched.state;
          this.#takenOver.push(...switched.mainIds);
          if (switched.mainIds.length > 0) {
            this.#takeOvers.push({
              source: other.id,
              branchIds: switched.mainIds.map(([branchId]) => branchId),
            });
          }
          for (const [prefix, number] of switched.numbers) {
            counters.set(prefix, number);
          }
        }
        const highest = (prefix: (typeof FOLDER_NUMBERS)[number]) => counters.get(prefix) ?? 0;
        return changedTo(result, {
          numbers: {
            wall: highest("wall"),
            slab: highest("slab"),
            window: highest("window"),
            door: highest("door"),
            stair: highest("stair"),
            freeform: highest("freeform"),
            part: highest("part"),
            generic: highest("generic"),
            storey: highest("storey"),
          },
        });
      },
      "Aus Branch übernehmen",
      "Die Bauteile wurden nicht übernommen",
    );
  }

  /**
   * The 3D view of the branch `name` (#393), like `Orchestrator::branch_model_scene`: all
   * Storeys of the state of its last commit, drawn with the Umbau-Filter of the session; the
   * core's message as for {@link branchState}.
   */
  branchModelScene(name: string): AllStoreysScene | string {
    const state = this.branchState(name);
    if (typeof state === "string") {
      return state;
    }
    return derivedState(state, this.#storeysAsShown(), this.renovation, NO_HISTORY).allStoreysScene;
  }

  /** The floor plans of the Storey `storeyId` in the merge (#368), see {@link MockMerge.scenes}. */
  mergeScene(storeyId: string): MergeScenes | string {
    return this.#merge?.scenes(storeyId) ?? NO_MERGE;
  }

  /** The 3D view of a side of the merge (#379), see {@link MockMerge.modelScene}. */
  mergeModelScene(side: MergeSceneSide): MergeModelScene | null | string {
    return this.#merge === null ? NO_MERGE : this.#merge.modelScene(side);
  }

  /** Repairs a component with an error in the result of the merge (#369), see `MockMerge.fix`. */
  mergeFix(entityId: string, fix: MergeFix): MergeState | string {
    if (this.#merge === null) {
      return NO_MERGE;
    }
    return this.#merge.fix(entityId, fix) ?? this.#merge.state();
  }

  /**
   * „Merge abschließen“ (#363), like `Orchestrator::merge_finish`: the result becomes the state
   * of the project in the merge commit `commitId` with both branches as parents, without Undo
   * Steps, as after switching. The core's message if it is refused; nothing changes then.
   */
  mergeFinish(commitId: string): ProjectState | string {
    const merge = this.#merge;
    if (merge === null) {
      return NO_MERGE;
    }
    const state = merge.state();
    if (state.result === null) {
      return NOT_DONE;
    }
    const errors = state.result.report.filter(({ severity }) => severity === "error").length;
    if (errors > 0) {
      return `Das Ergebnis hat ${errors} Fehler; der Merge lässt sich erst abschließen, wenn sie behoben sind.`;
    }
    if (this.#state !== this.#committed) {
      return "Der Merge wurde nicht abgeschlossen: Es gibt Working Changes, die nicht committet sind.";
    }
    let result = merge.result()!;
    this.#merge = null;
    // `id-counters.json` takes the highest number of both branches.
    const incoming = this.#commits.get(merge.sourceCommit)?.numbers;
    const counters = new Map<string, number>(
      FOLDER_NUMBERS.map((prefix) => [
        prefix,
        Math.max(this.numbers[prefix] ?? 0, incoming?.[prefix] ?? 0),
      ]),
    );
    // The own Main IDs that moved up on the start count (#463).
    for (const [, to] of merge.moved) {
      const form = idForm(to);
      if (form?.kind === "main") {
        counters.set(form.prefix, Math.max(counters.get(form.prefix) ?? 0, form.number));
      }
    }
    // Into `main` every object with a Branch ID gets its Main ID (#458), in the order of the
    // commits of the source that created them; the merge commit names each, then each own Main
    // ID that moved up.
    let description = "";
    let switchedMainIds: [string, string][] = [];
    if (merge.target === MAIN_BRANCH) {
      const created = this.#creationOrder(merge.targetCommit, merge.sourceCommit);
      const switched = switchToMainIds(result, counters, created);
      result = switched.state;
      for (const [prefix, number] of switched.numbers) {
        counters.set(prefix, number);
      }
      switchedMainIds = switched.mainIds;
      description = [...switched.mainIds, ...merge.moved]
        .map(([before, after]) => `- ${before} heißt jetzt ${after}`)
        .join("\n");
    }
    const highest = (prefix: (typeof FOLDER_NUMBERS)[number]) => counters.get(prefix) ?? 0;
    this.#restoreNumbers({
      ...this.numbers,
      wall: highest("wall"),
      slab: highest("slab"),
      window: highest("window"),
      door: highest("door"),
      stair: highest("stair"),
      freeform: highest("freeform"),
      part: highest("part"),
      generic: highest("generic"),
      storey: highest("storey"),
      view: highest("view"),
      ...Object.fromEntries(
        RECORDS_WITHOUT_HOST_KINDS.map(({ prefix }) => [prefix, highest(prefix)] as const),
      ),
    });
    this.#record(
      {
        id: commitId,
        state: result,
        parents: [merge.targetCommit, merge.sourceCommit],
        // The record is united: the target's code stays where both have one (#455).
        codes: {
          ...this.#commits.get(merge.sourceCommit)?.codes,
          ...this.#commits.get(merge.targetCommit)?.codes,
        },
        // The Zuordnungstabelle of both sides, with the own Main IDs that moved up (#463),
        // and, into `main`, the Main IDs given now.
        mainIds: [
          ...(this.#commits.get(merge.targetCommit)?.mainIds ?? []).map(
            ([branchId, mainId]): [string, string] => [
              branchId,
              merge.moved.find(([from]) => from === mainId)?.[1] ?? mainId,
            ],
          ),
          ...(this.#commits.get(merge.sourceCommit)?.mainIds ?? []).filter(
            ([branchId]) =>
              !(this.#commits.get(merge.targetCommit)?.mainIds ?? []).some(
                ([known]) => known === branchId,
              ),
          ),
          ...merge.onePartIds,
          ...switchedMainIds,
        ],
      },
      // The merge of the Upstream is a Pull (#406), of `main` into another branch an update
      // (#459).
      merge.source === `${REMOTE_NAME}/${merge.target}` && this.#upstreams.has(merge.target)
        ? `Pull von ${merge.source}`
        : merge.target !== MAIN_BRANCH &&
            (merge.source === MAIN_BRANCH ||
              (merge.source === `${REMOTE_NAME}/${MAIN_BRANCH}` && this.#upstreams.has(MAIN_BRANCH)))
          ? `main in ${merge.target} aktualisiert`
          : `Merge ${merge.source} in ${merge.target}`,
      description,
    );
    this.#undoSteps = [];
    this.#redoSteps = [];
    this.#state = result;
    this.#folders.set(this.folder, {
      project: result.project,
      workingChanges: false,
      components: this.components === undefined ? undefined : [...this.components],
      stairs: this.#state.stairs,
    });
    const ids = merge.moved.map(([from, to]): MovedId => ({ from, to }));
    this.#moved = { state: result, ids };
    this.viewSessions.rename((id) => ids.find(({ from }) => from === id)?.to ?? id);
    return this.answer();
  }

  /** The Bauteil-Liste of the project as it is, if its folder gives one (see {@link MockFolder}). */
  get components(): readonly MockListedComponent[] | undefined {
    return this.#state.components;
  }

  /** „Abbrechen“ (#363): forgets the merge; nothing was written. */
  mergeAbort(): void {
    this.#merge = null;
  }

  /**
   * When an ID was created on the way from the common state of `target` and `source` to
   * `source`, like `VersionControl::creation_times`: the place of the oldest commit there whose
   * state has it, among all commits in their order (the mock's time); one no commit has last.
   */
  #creationOrder(target: string, source: string): (id: string) => number {
    const base = this.#mergeBase(target, source);
    const before = base === null ? new Set<string>() : this.#ancestors(base.id);
    const after = new Set([...this.#ancestors(source)].filter((id) => !before.has(id)));
    const commits = [...this.#commits.values()].filter(({ id }) => after.has(id));
    return (id) => {
      const index = commits.findIndex(({ state }) => mockRecords(state).has(id));
      return index < 0 ? Number.MAX_SAFE_INTEGER : index;
    };
  }

  /** The newest commit both `left` and `right` come from; `null` without one. */
  #mergeBase(left: string, right: string): MockCommit | null {
    const ancestors = (id: string) => {
      const found: string[] = [];
      const queue = [id];
      while (queue.length > 0) {
        const next = queue.shift()!;
        if (!found.includes(next)) {
          found.push(next);
          queue.push(...(this.#commits.get(next)?.parents ?? []));
        }
      }
      return found;
    };
    const ofRight = new Set(ancestors(right));
    const common = ancestors(left).find((id) => ofRight.has(id));
    return common === undefined ? null : (this.#commits.get(common) ?? null);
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
      stair: this.#counters.stairs?.get(this.folder) ?? 0,
      freeform: this.#counters.freeforms?.get(this.folder) ?? 0,
      part: this.#counters.parts?.get(this.folder) ?? 0,
      generic: this.#counters.generics?.get(this.folder) ?? 0,
      storey: this.#counters.storeys.get(this.folder) ?? 0,
      comment: this.#counters.comments?.get(this.folder) ?? 0,
      note: this.#counters.notes?.get(this.folder) ?? 0,
      view: this.#counters.views?.get(this.folder) ?? 0,
      "saved-view": this.#counters.savedViews?.get(this.folder) ?? 0,
      override: this.#counters.overrides?.get(this.folder) ?? 0,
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
    const scheme = this.#branchIdScheme();
    const outcome = withBranchIds(scheme, before, () => change(before, this.numbers));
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
                  derivedState(
                    outcome.after,
                    this.#storeysAsShown(),
                    this.renovation,
                    NO_HISTORY,
                  ).diagnostics,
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
        // An opening that does not touch its wall is a Validation Error (ADR 0018), which
        // blocks the change like any other. The changes that mend it only refuse a new one.
        // On `main` a Branch ID is a Validation Error (#457), as the orchestrator sets *Main*
        // there (#456): it blocks a change like the others until the merge gives Main IDs (#458).
        const onMain = (state: MockProjectState) =>
          this.#currentBranch === "main" ? branchIdsOnMain(state) : [];
        const known = new Set([...detachedErrors(before), ...onMain(before)].map(errorKey));
        // The errors of the pockets of pocket doors (#443) and of the corners of corner
        // windows (#440) block every change after which they are.
        const detached = [
          ...onMain(outcome.state),
          ...detachedErrors(outcome.state),
          ...pocketErrors(outcome.state),
          ...cornerWindowErrors(outcome.state),
          ...partErrors(outcome.state),
        ].filter(
          (error) => !MENDING_STEPS.has(stepName) || !known.has(errorKey(error)),
        );
        if (detached.length > 0) {
          return this.apply(() => blockedBy(detached, outcome.state), stepName, notDone);
        }
        // In a branch the change gave out Branch IDs: `id-counters.json` stays (#456).
        const {
          wall,
          slab,
          window,
          door,
          stair,
          freeform,
          part,
          generic,
          storey,
          comment,
          note,
          view,
          "saved-view": savedView,
          override,
          attributes,
        } = scheme === null ? outcome.numbers : {};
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
        if (stair !== undefined) {
          this.#counters.stairs?.set(this.folder, stair);
        }
        if (freeform !== undefined) {
          this.#counters.freeforms?.set(this.folder, freeform);
        }
        if (part !== undefined) {
          this.#counters.parts?.set(this.folder, part);
        }
        if (generic !== undefined) {
          this.#counters.generics?.set(this.folder, generic);
        }
        if (storey !== undefined) {
          this.#counters.storeys.set(this.folder, storey);
        }
        if (comment !== undefined) {
          this.#counters.comments?.set(this.folder, comment);
        }
        if (note !== undefined) {
          this.#counters.notes?.set(this.folder, note);
        }
        if (view !== undefined) {
          this.#counters.views?.set(this.folder, view);
        }
        if (savedView !== undefined) {
          this.#counters.savedViews?.set(this.folder, savedView);
        }
        if (override !== undefined) {
          this.#counters.overrides?.set(this.folder, override);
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
        const aborted = this.#write(outcome.state);
        const notices = [outcome.notice, aborted].filter((notice) => notice !== null);
        return accepted(
          this.answer(),
          changeEntries(before, outcome.state),
          notices.length === 0 ? null : notices.join(" "),
        );
      }
    }
  }

  /**
   * The ID-Schema *Branch mit Code* of the current branch, as the orchestrator sets it (#456):
   * `null` on `main` and in a branch without a Branch Code, where changes give out Main IDs.
   */
  #branchIdScheme(): MockBranchIdScheme | null {
    const code = this.#currentBranch === "main" ? null : this.currentBranchCode();
    return code === null ? null : branchIdScheme(code, this.#idRandom);
  }

  /** Rückgängig: the state before the latest Undo Step; nothing to undo is an error. */
  undo(): Result<ChangeResult, ErrorMessage> {
    return this.#step("undo");
  }

  /** Wiederholen: the state after the latest undone step; nothing to redo is an error. */
  redo(): Result<ChangeResult, ErrorMessage> {
    return this.#step("redo");
  }

  /** What the floor plans of the Storeys and the open Saved Views are drawn with (#593). */
  plans(): MockPlans {
    return this.viewSessions.plans(this.#state, this.idAliases());
  }

  /** What the Saved View `id` is drawn with; the core's message for an ID that is none. */
  displayOfSavedView(id: string): MockPlanDisplay | string {
    return this.viewSessions.display(this.#state, id, this.idAliases());
  }

  /** What the floor plan of each Storey is drawn with, for the same Storeys in another state. */
  #storeysAsShown(): MockPlans {
    return { ...this.plans(), open: [] };
  }

  /**
   * As {@link MockProject.#storeysAsShown}, but the Storey `storeyId` as the Saved View
   * `savedView` is shown, if one is given (#599); the core's message for an ID that is none.
   */
  #storeyPlans(storeyId: string, savedView: string | null): MockPlans | string {
    const plans = this.#storeysAsShown();
    if (savedView === null) {
      return plans;
    }
    const display = this.displayOfSavedView(savedView);
    return typeof display === "string"
      ? display
      : { ...plans, storeys: new Map([...plans.storeys, [storeyId, display]]) };
  }

  /** The Umbau-Filter of 3D in the session (#326), which its scenes and selections follow. */
  get renovation(): MockAttributeEntry | undefined {
    return mockRenovationFilter(this.#state.attributes, this.#renovationFilter);
  }

  /** Shows in 3D what the filter `filterId` keeps, for the session only: no Working Change, no Undo Step. */
  chooseRenovationFilter(filterId: string): void {
    this.#renovationFilter = filterId;
  }

  /**
   * The state of the project for an answer: a copy with the names of its next Undo Steps, the
   * scenes derived from it (see `derivedState`) and its Working Changes (#629).
   */
  answer(): ProjectState {
    this.viewSessions.settle(this.#state, this.idAliases());
    const state = derivedState(this.#state, this.plans(), this.renovation, {
      undo: this.#undoSteps.at(-1)?.name ?? null,
      undoSteps: this.#undoSteps.map((step) => step.name).reverse(),
      redo: this.#redoSteps.at(-1)?.name ?? null,
    });
    if (this.#currentBranch === "main") {
      state.diagnostics = [
        ...state.diagnostics,
        ...branchIdsOnMain({ project: state, stairs: this.#state.stairs }),
      ];
    }
    if (this.#idMigrationPending !== null) {
      state.idMigrationPending = this.#idMigrationPending;
      if (this.#idMigrationFailure !== null) {
        state.idMigrationFailure = this.#idMigrationFailure;
      }
    }
    const idAliases = this.idAliases();
    if (idAliases.length > 0) {
      state.idAliases = idAliases;
    }
    state.workingChanges = this.workingChanges();
    if (this.movedIds.length > 0) {
      state.movedIds = [...this.movedIds];
    }
    return this.viewSessions.shownIn(state);
  }

  /**
   * The Saved Views with something unsaved that the state of the commit `commitId` does not have
   * (#579), like the core; its message for an unknown commit.
   */
  unsavedLostAtCommit(commitId: string): string[] | string {
    const commit = this.#commits.get(commitId);
    return commit === undefined
      ? `Es gibt keinen Commit „${commitId}“.`
      : this.viewSessions.lostIn(
          this.#state.project,
          commit.state.project,
          this.#idAliasesOf(commit.state, commit.mainIds ?? [], false),
        );
  }

  /** What has another ID since the merge that gave the state (#463, #579), else nothing. */
  get movedIds(): readonly MovedId[] {
    return this.#moved?.state === this.#state ? this.#moved.ids : [];
  }

  /**
   * The IDs the open state also knows under another one (#461), like the kernel's
   * `id_aliases`: an object of the state whose Branch ID the Zuordnungstabelle of the current
   * branch gives its Main ID is shown under the Main ID; one that still has the Branch ID in
   * a branch not updated since, but whose Main ID `main` (or `origin/main`) knows, is pending.
   */
  idAliases(): ProjectIdAlias[] {
    return this.#idAliasesOf(
      this.#state,
      this.#branches.get(this.#currentBranch)?.mainIds ?? [],
      this.#currentBranch === MAIN_BRANCH,
    );
  }

  /** {@link idAliases} of `state`, whose Zuordnungstabelle is `own`; `isMain` for one of `main`. */
  #idAliasesOf(
    state: MockProjectState,
    own: readonly (readonly [string, string])[],
    isMain: boolean,
  ): ProjectIdAlias[] {
    const ids = new Set([
      ...objectIdsOf(state),
      ...undrawnAmong(state.components).map(({ id }) => id),
      ...state.project.storeys.map(({ id }) => id),
      ...views(state.project).map(({ id }) => id),
      ...savedViews(state.project).map(({ id }) => id),
      ...viewOverrides(state.project).map(({ id }) => id),
      ...commentThreads(state).map(({ id }) => id),
      ...notes(state).map(({ id }) => id),
    ]);
    const aliases = new Map<string, ProjectIdAlias>();
    for (const [earlier, current] of own) {
      if (ids.has(current)) {
        aliases.set(earlier, { earlier, current, pending: false });
      }
    }
    if (!isMain) {
      const main = [
        ...(this.#branches.get(MAIN_BRANCH)?.mainIds ?? []),
        ...(this.#commits.get(this.#tracking.get(MAIN_BRANCH) ?? "")?.mainIds ?? []),
      ];
      for (const [earlier, current] of main) {
        if (ids.has(earlier) && !aliases.has(earlier)) {
          aliases.set(earlier, { earlier, current, pending: true });
        }
      }
    }
    return [...aliases.values()].sort((left, right) =>
      left.earlier < right.earlier ? -1 : left.earlier > right.earlier ? 1 : 0,
    );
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
    const aborted = this.#write(end);
    return accepted(this.answer(), changeEntries(start, end), aborted);
  }

  /**
   * `state` becomes the state of the project, written to its folder as Working Changes. Like
   * the orchestrator, that aborts a merge that runs; the notice that says so, `null` without
   * a merge.
   */
  #write(state: MockProjectState): string | null {
    const merge = this.#merge;
    this.#merge = null;
    this.#state = state;
    this.#folders.set(this.folder, {
      project: state.project,
      workingChanges: true,
      components: this.components === undefined ? undefined : [...this.components],
      stairs: this.#state.stairs,
    });
    return merge === null
      ? null
      : `Der Merge von „${merge.source}“ wurde abgebrochen, weil sich „${merge.target}“ geändert hat.`;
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

/**
 * The Validation Errors `branchIdOnMain` of the 3D Objects of `project` on `main` (#457), as the
 * orchestrator sets *Main* there (#456): walls, slabs and their openings with a Branch ID, until
 * the merge gives them Main IDs (#458).
 */
function branchIdsOnMain(state: ObjectState): ProjectDiagnostic[] {
  const { project } = state;
  const hosts = new Map(
    project.scenes.flatMap((scene) =>
      (scene.openings ?? []).map(({ entityId, hostId }) => [entityId, hostId] as const),
    ),
  );
  return [...new Set(objectIdsOf(state))]
    .filter((id) => idForm(id)?.kind === "branch")
    .map((id) => {
      const host = hosts.get(id);
      return {
        severity: "error",
        entityId: id,
        recordPath: host === undefined ? `objects/${id}/object.json` : `objects/${host}/${id}.json`,
        message: `3D Object id ${id} is a Branch ID, but this is main`,
        code: "branchIdOnMain",
      };
    });
}

/**
 * The Branch IDs of the change that runs in a branch with a Branch Code (#456), by the Main
 * ID the change numbered each new ID as, with the IDs taken; `null` on `main`.
 */
let branchIds: {
  readonly scheme: MockBranchIdScheme;
  readonly byMainId: Map<string, string>;
  readonly taken: Set<string>;
} | null = null;

/**
 * Runs the change `run` on `state` with the ID-Schema `scheme` (`null`: *Main*): in a branch,
 * {@link numberedId} gives the Branch IDs for the Main IDs the change counts out.
 */
function withBranchIds<T>(
  scheme: MockBranchIdScheme | null,
  state: MockProjectState,
  run: () => T,
): T {
  if (scheme === null) {
    return run();
  }
  branchIds = {
    scheme,
    byMainId: new Map(),
    taken: new Set([
      ...objectIdsOf(state),
      ...undrawnAmong(state.components).map(({ id }) => id),
      ...state.project.storeys.map(({ id }) => id),
      ...views(state.project).map(({ id }) => id),
      ...savedViews(state.project).map(({ id }) => id),
      ...viewOverrides(state.project).map(({ id }) => id),
      ...commentThreads(state).map(({ id }) => id),
      ...notes(state).map(({ id }) => id),
    ]),
  };
  try {
    return run();
  } finally {
    branchIds = null;
  }
}

/**
 * The new ID `<prefix>-<number>` with three digits at least, e.g. `wall-007`. In a change in a
 * branch with a Branch Code (#456) it is a Branch ID instead, e.g. `wall~DV-m23ynw`, the same
 * one each time the change asks for the same number.
 */
export function numberedId(prefix: string, number: number): string {
  const id = `${prefix}-${String(number).padStart(3, "0")}`;
  if (branchIds === null) {
    return id;
  }
  let branchId = branchIds.byMainId.get(id);
  if (branchId === undefined) {
    branchId = nextBranchId(prefix, branchIds.scheme, branchIds.taken);
    branchIds.byMainId.set(id, branchId);
  }
  return branchId;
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

/** What names the 3D Objects of a state, also of an answer: its project and the stairs beside it. */
type ObjectState = Pick<MockProjectState, "stairs"> & { readonly project: ProjectState };

/** The IDs of the 3D Objects of `state` the mock knows: those of {@link entityIdsOf} and its stairs. */
export function objectIdsOf(state: ObjectState): string[] {
  return [...entityIdsOf(state.project), ...stairsOf(state).map(({ id }) => id)];
}

/** The Project Entities of a project state in the mock, by ID: their record and contents. */
export type MockEntities = Map<string, { recordPath: string; contents: string }>;

/**
 * The Project Entities of `state`, as the kernel indexes them: each 3D Object by its scene
 * data, meshes, Geometry Hints and parameters, each Storey and each CAD Attribute entry.
 */
export function mockEntities(state: MockProjectState): MockEntities {
  const { project, parameters, attributes } = state;
  const entities: MockEntities = new Map();
  // A window or door lies in the folder of its wall (#331).
  const hosts = new Map(
    project.scenes.flatMap((scene) =>
      (scene.openings ?? []).map(({ entityId, hostId }) => [entityId, hostId] as const),
    ),
  );
  for (const entityId of entityIdsOf(project)) {
    const host = hosts.get(entityId);
    // With an Assembly the body follows its layers: a change to them is none of the 3D Object,
    // whose own change shows in the rest of its scene data and in its parameters.
    const layered = parameters.get(entityId)?.structure === "assembly";
    entities.set(entityId, {
      recordPath:
        host === undefined ? `objects/${entityId}/object.json` : `objects/${host}/${entityId}.json`,
      contents: JSON.stringify([
        project.scenes.flatMap((scene) => {
          const shown = [
            scene.walls
              .filter((wall) => wall.entityId === entityId)
              .map(({ thickness, referenceOffset, ...wall }) =>
                layered ? wall : { ...wall, thickness, referenceOffset },
              ),
            scene.meshes.filter((mesh) => !layered && mesh.entityId === entityId),
            // A slab by its scene data too, e.g. a cut-out the mock's mesh leaves out (#307)
            // or its slope arrows (#314).
            (scene.slabs ?? [])
              .filter((slab) => slab.entityId === entityId)
              .map(({ thickness, top, ...slab }) => (layered ? slab : { ...slab, thickness, top })),
          ];
          // Only its own Storey: another one more or less is no change of the 3D Object (#472).
          return shown.every((part) => part.length === 0) ? [] : [[scene.storeyId, shown]];
        }),
        // A window or door wherever its wall stands: the Storey is that of the wall (#654).
        // Without its reveal, which follows from its values or those of its type: a change to
        // the type is no change of the window (#345); and without its height above the floor of
        // the wall where its values measure it from something else.
        project.scenes
          .flatMap((scene) => scene.openings ?? [])
          .filter((opening) => opening.entityId === entityId)
          .map(({ reveal: _reveal, bottom, top, ...opening }) =>
            (parameters.get(entityId)?.heightReference ?? "wallBase") === "wallBase"
              ? { ...opening, bottom, top }
              : opening,
          ),
        project.geometryHints.filter((hint) => hint.entityId === entityId),
        // The values of a promoted detail are its own (#647).
        host === undefined
          ? (parameters.get(entityId) ?? null)
          : ownWithoutParts(state, entityId, comparedValues(state, entityId)),
      ]),
    });
  }
  // A stair by what its record would hold (#604).
  for (const stair of stairsOf(state)) {
    entities.set(stair.id, {
      recordPath: stairRecordPath(stair.id),
      contents: JSON.stringify(stair),
    });
  }
  // A component no scene draws, by its entry in the Bauteil-Liste (#554), with its mesh if the
  // scene has one: the entry says in which component it sits (#642).
  for (const entry of undrawnAmong(state.components)) {
    entities.set(entry.id, {
      recordPath: objectRecordPath(state, entry.id),
      contents: JSON.stringify([
        entry,
        entities.get(entry.id)?.contents ?? null,
        valuesOfPart(state, entry.id),
      ]),
    });
  }
  for (const storey of project.storeys) {
    entities.set(storey.id, { recordPath: "storeys.json", contents: JSON.stringify(storey) });
  }
  for (const view of views(project)) {
    entities.set(view.id, { recordPath: viewRecordPath(view.id), contents: JSON.stringify(view) });
  }
  // Each View Override a record of its own beside its View (#591).
  for (const override of viewOverrides(project)) {
    entities.set(override.id, {
      recordPath: viewOverrideRecordPath(override),
      contents: JSON.stringify(override),
    });
  }
  for (const kind of Object.keys(attributes) as CadAttributeKind[]) {
    for (const entry of attributes[kind]) {
      entities.set(entry.id, { recordPath: mockRecordPath(kind), contents: JSON.stringify(entry) });
    }
  }
  // Each Comment Thread a record of its own (#383).
  for (const thread of commentThreads(state)) {
    entities.set(thread.id, {
      recordPath: commentRecordPath(thread.id),
      contents: JSON.stringify(thread),
    });
  }
  // Each Note a record of its own (#384).
  for (const note of notes(state)) {
    entities.set(note.id, { recordPath: noteRecordPath(note.id), contents: JSON.stringify(note) });
  }
  // Each Saved View a record of its own (#580).
  for (const savedView of savedViews(project)) {
    entities.set(savedView.id, {
      recordPath: savedViewRecordPath(savedView.id),
      contents: JSON.stringify(savedView),
    });
  }
  return entities;
}

/** The own values of the promoted detail `id` of `state`, which the mock keeps at its opening. */
function valuesOfPart(state: MockProjectState, id: string): MockWallParameters | null {
  const part = findPart(state, id);
  if (part === null || !partsOf(state, part.hostId).some((known) => known.id === id)) {
    return null;
  }
  const values = Object.entries(comparedValues(state, part.hostId)).filter(
    ([key]) => isValueOf(part.detail, key) || key === part.detail.field,
  );
  return { ...Object.fromEntries(values), ...state.parameters.get(id) };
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
  // An error of `errors` that `diagnostics` hold already, e.g. an opening off its wall,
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

/** What identifies a take-over of {@link MockCommit.takeOvers}. */
function takeOverKey({ source, branchIds }: MockTakeOverLog): string {
  return `${source}:${branchIds.join(",")}`;
}

/**
 * The Main IDs of `state` that came from a Branch ID, each with it, like the field `branchId` of
 * the kernel's records (#453): those its history `given` gave out and those it still has under a
 * Branch ID of `mainIds` (Branch ID → Main ID), which the merge renames.
 */
function branchIdsOf(
  state: MockProjectState,
  given: readonly (readonly [string, string])[],
  mainIds: ReadonlyMap<string, string>,
): Map<string, string> {
  const ids = mockRecords(state);
  const out = new Map<string, string>();
  for (const [branchId, mainId] of given) {
    if (ids.has(mainId)) {
      out.set(mainId, branchId);
    }
  }
  for (const id of ids.keys()) {
    const mainId = mainIds.get(id);
    if (mainId !== undefined) {
      out.set(mainId, id);
    }
  }
  return out;
}
