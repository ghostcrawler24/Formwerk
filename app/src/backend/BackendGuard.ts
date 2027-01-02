import type {
  BackendClient,
  BackendProgress,
  ChangeResult,
  CoreClient,
  DisplayChange,
  ErrorMessage,
  ModelBranch,
  ProgressAction,
  ProjectState,
  Result,
} from "./BackendClient";
import type { ScenePlace } from "./bindings";
import { LastState, placedScenes, placeName, samePending } from "./DisplayChange";
import { MeshStore } from "./MeshStore";
import type { ShownPlans } from "./ShownPlans";
import { SUBJECTS, subjectsOf, type Subject } from "./Subjects";

/**
 * How long a long action runs before the UI shows it (bar, greyed out tools). A short one, e.g.
 * opening a small project, would only make the window flicker. The lock itself holds from the
 * first moment: what is sent meanwhile is refused with the reason.
 */
export const SHOWN_AFTER_MS = 200;

/** The long action that runs, as the UI shows it. */
export interface RunningAction {
  readonly action: ProgressAction;
  /** How many components are done, and of how many; `null` before the first report. */
  readonly progress: { readonly done: number; readonly total: number } | null;
}

/** What the UI says about each long action: the name of its bar, and why nothing changes. */
export const ACTION_TEXTS: Record<ProgressAction, { label: string; reason: string }> = {
  openProject: {
    label: "Projekt wird geöffnet",
    reason: "Gerade wird ein Projekt geöffnet. Änderungen sind danach wieder möglich.",
  },
  switchBranch: {
    label: "Branch wird gewechselt",
    reason: "Gerade wird der Branch gewechselt. Änderungen sind danach wieder möglich.",
  },
  createBranch: {
    label: "Branch wird angelegt",
    reason: "Gerade wird ein Branch angelegt. Änderungen sind danach wieder möglich.",
  },
  migrateBranch: {
    label: "Branch wird umgestellt",
    reason: "Gerade wird der Branch umgestellt. Änderungen sind danach wieder möglich.",
  },
  pull: {
    label: "Pull läuft",
    reason: "Gerade läuft ein Pull. Änderungen sind danach wieder möglich.",
  },
  updateBranch: {
    label: "Branch wird aktualisiert",
    reason: "Gerade wird der Branch aktualisiert. Änderungen sind danach wieder möglich.",
  },
  startMerge: {
    label: "Merge wird vorbereitet",
    reason: "Gerade wird der Merge vorbereitet. Änderungen sind danach wieder möglich.",
  },
  finishMerge: {
    label: "Merge wird abgeschlossen",
    reason: "Gerade wird der Merge abgeschlossen. Änderungen sind danach wieder möglich.",
  },
  takeOver: {
    label: "Auswahl wird übernommen",
    reason: "Gerade wird eine Auswahl übernommen. Änderungen sind danach wieder möglich.",
  },
};

/** Why a change of a part the view names by its place is refused while another one is on its way. */
export const CHANGE_PENDING =
  "Die letzte Änderung wird noch berechnet. Bitte danach noch einmal versuchen.";

/**
 * From when a long action locks the project, always until its answer:
 *
 * - `always`: from its call.
 * - `computing`: from its first report. Before it, it only waits for the network, and a change
 *   made meanwhile is safe: the core looks again after the Fetch and refuses to go on over
 *   Working Changes, another branch or another commit.
 * - `never`: it is a change like others, which the queue of the backend keeps in the order of
 *   the user, also with a Rückgängig right after it.
 */
type Locks = "always" | "computing" | "never";

/**
 * The methods that are a long action: from their call to their answer, also an error or a
 * crash, the bar shows the reports of their action, and the project is locked as {@link Locks}
 * says. „Von GitHub öffnen“ locks from the start of the clone: the project it opens replaces
 * the open one. So does the finish of „In main mergen“: its first step makes the merge commit,
 * and until the Push is through, the view shows a state that is no longer the one on disk.
 */
const LONG_ACTIONS: Partial<Record<Method, { action: ProgressAction; locks: Locks }>> = {
  openProject: { action: "openProject", locks: "always" },
  cloneProject: { action: "openProject", locks: "always" },
  switchBranch: { action: "switchBranch", locks: "always" },
  createBranch: { action: "createBranch", locks: "always" },
  createBranchAt: { action: "createBranch", locks: "always" },
  migrateCurrentBranch: { action: "migrateBranch", locks: "always" },
  pullRemote: { action: "pull", locks: "computing" },
  updateBranch: { action: "updateBranch", locks: "computing" },
  mergeStart: { action: "startMerge", locks: "always" },
  mergeIntoMainStart: { action: "startMerge", locks: "computing" },
  mergeFinish: { action: "finishMerge", locks: "always" },
  mergeIntoMainFinish: { action: "finishMerge", locks: "always" },
  takeOverFromBranch: { action: "takeOver", locks: "never" },
};

/**
 * The methods whose state is that of another branch. Their answer waits for the Model Branches,
 * so the name of the branch comes with the model (see {@link BackendActivity.branchesOf}).
 */
const SWITCHES: ReadonlySet<Method> = new Set<Method>(["switchBranch", "createBranchAt"]);

/** The methods with a state of the same model, whose views alone are others: as after a change. */
const SAME_MODEL: ReadonlySet<Method> = new Set<Method>([
  "openSavedView",
  "closeSavedView",
  "resetSavedView",
]);

/** What `#drawRest` counts from one step to the next. */
interface DrawingSteps {
  /** Whether the state was read anew for the last step. */
  readAnew: boolean;
  /** How many steps in a row left the same pending. */
  without: number;
}

/** How many components the scenes of `state` show, one maybe several times. */
function partCount(state: ProjectState): number {
  return [state.allStoreysScene, ...placedScenes(state).map(({ scene }) => scene)].reduce(
    (count, { parts }) => count + parts.length,
    0,
  );
}

/** A long action on its way. */
interface Running {
  readonly locks: Locks;
  /** What the UI shows of it; another object with every report. */
  state: RunningAction;
  /** Whether it ran for {@link SHOWN_AFTER_MS}. */
  shown: boolean;
  /** Whether it locks the project now, and whether it did for {@link SHOWN_AFTER_MS}. */
  locking: boolean;
  lockShown: boolean;
  readonly timers: ReturnType<typeof setTimeout>[];
}

type Method = keyof BackendClient;

/** The methods whose answer holds `Data`. */
type AnswersWith<Data> = {
  [Name in Method]: Awaited<ReturnType<BackendClient[Name]>> extends Result<Data, ErrorMessage>
    ? Name
    : never;
}[Method];

/**
 * Every method that changes the open project. The type keeps the list complete: a new method
 * that answers with a {@link ChangeResult} does not compile without its entry here.
 */
const CHANGES: Record<AnswersWith<ChangeResult>, true> = {
  createWall: true,
  moveObjects: true,
  moveCorner: true,
  splitWall: true,
  changeObjectParameters: true,
  changeProjectSettings: true,
  changeCadAttributes: true,
  undo: true,
  redo: true,
  deleteObjects: true,
  joinCorners: true,
  createComment: true,
  replyToComment: true,
  resolveComment: true,
  linkCommentToIssue: true,
  unlinkCommentFromIssue: true,
  createNote: true,
  changeNote: true,
  deleteNote: true,
  createSavedView: true,
  saveSavedView: true,
  useOwnSettings: true,
  saveAsCombination: true,
  takeOverFromBranch: true,
  changeStoreys: true,
  switchReferenceSides: true,
  offsetWall: true,
  moveToStoreys: true,
  pasteFromClipboard: true,
  sprayToolPresets: true,
  transformObjects: true,
  createWalls: true,
  createSlab: true,
  createSlabCutout: true,
  editSlabSlope: true,
  editSlabOutline: true,
  createSlabFromWalls: true,
  createWindow: true,
  moveOpenings: true,
  multiplyOpening: true,
  rehostOpening: true,
  flipOpenings: true,
  createDoor: true,
  fitOpenings: true,
  takeIntoType: true,
  resetToType: true,
  saveAsType: true,
  trimWall: true,
  splitObjects: true,
  curveWall: true,
  adjustWalls: true,
  multiplyObjects: true,
  changeAiAccess: true,
  createIssueFromComment: true,
  decideAiEntries: true,
  answerAiLock: true,
  setViewOverride: true,
  resetViewOverrides: true,
  renameSavedView: true,
  duplicateSavedView: true,
  deleteSavedView: true,
  createStair: true,
  editWalkingLine: true,
};

/**
 * Every method that answers with the state of the project, and whether it is locked while a
 * long action runs; complete like {@link CHANGES}. Locked is what makes another project or
 * state the open one or draws it anew.
 */
const STATES: Record<AnswersWith<ProjectState>, "locked" | "free"> = {
  createProject: "locked",
  openProject: "locked",
  cloneProject: "locked",
  projectState: "free",
  chooseRenovationFilter: "locked",
  changeSavedView: "locked",
  // Draws the Saved View anew, like every other setting of it.
  resetSavedView: "locked",
  // The tabs of the Saved Views work whatever runs (#583).
  openSavedView: "free",
  closeSavedView: "free",
  createBranchAt: "locked",
  switchBranch: "locked",
  migrateCurrentBranch: "locked",
  mergeFinish: "locked",
};

/**
 * What else must not run beside a long action: it writes commits, branches or the answers of a
 * merge, or it keeps something for whatever project is open when it runs (*nur für dieses
 * Projekt* of an AI Directive, #518). The other changes of the AI Memory name what they change
 * by an ID and go through: they change no project. `sendAiOrder` answers with no `Result`, so the chat asks
 * {@link BackendActivity.refusal} itself.
 */
const LOCKED_TOO: readonly Method[] = [
  "modelCommit",
  "createBranch",
  "setBranchCode",
  "deleteBranch",
  "pullRemote",
  "updateBranch",
  "mergeStart",
  "mergeIntoMainStart",
  "mergeIntoMainFinish",
  "mergeAnswer",
  "mergeKeepAll",
  "mergeTakeAllWithoutConflict",
  "mergeFix",
  "moveAiDirective",
];

/**
 * The changes that name a part by its place in the scene shown: the number of a point, an edge,
 * a piece of a Walking Line, a slope arrow or a slope divider. While another change is on its
 * way, the scene shown is the one before it, and the number may mean another part afterwards.
 */
const BY_PLACE: ReadonlySet<Method> = new Set<Method>([
  "editSlabOutline",
  "editSlabSlope",
  "editWalkingLine",
]);

/**
 * The methods with a state of the project in their answer that run beside the queue of the
 * backend, because they wait for the network: their answer may overtake one of the queue or
 * come after it.
 */
const BESIDE: ReadonlySet<Method> = new Set<Method>([
  "cloneProject",
  "pullRemote",
  "mergeIntoMainStart",
  "mergeIntoMainFinish",
  "createIssueFromComment",
]);

/**
 * What waits for the work of {@link BackendActivity.inOrder} sent before it without changing
 * the project. The installing of a new version ends the app (#530): cut in between, the rest of
 * that work would be lost. It is not locked while a long action runs and locks nothing itself:
 * the backend installs only once everything sent to it is done, also an opening or a clone, and
 * until then, e.g. while the version loads, the project stays usable and every change is saved.
 * `appVersion` and `checkForUpdate` have nothing to wait for. Nor has `meshes` (#619): the core
 * reads the meshes beside its queue, and the {@link MeshStore} asks it directly (#620).
 */
const IN_ORDER_TOO: ReadonlySet<Method> = new Set<Method>(["installUpdate"]);

/**
 * What a call changes of the core's answers without a state to tell it: a Fetch the state of the
 * branches, the issues read from GitHub the titles beside the comments. The next state says so.
 * A Model Commit is not among them: the state is asked for after it (`useStateAfterCommit`).
 */
const CHANGED_BESIDE: Partial<Record<Method, Subject>> = {
  createBranch: "repository",
  setBranchCode: "repository",
  deleteBranch: "repository",
  connectRemote: "repository",
  connectNewGithubRepository: "repository",
  fetchRemote: "repository",
  pushRemote: "repository",
  pullRemote: "repository",
  updateBranch: "repository",
  mergeStart: "repository",
  mergeIntoMainStart: "repository",
  mergeIntoMainFinish: "repository",
  githubIssues: "comments",
};

const LOCKED: ReadonlySet<Method> = new Set<Method>([
  ...(Object.keys(CHANGES) as Method[]),
  ...(Object.keys(STATES) as (keyof typeof STATES)[]).filter((name) => STATES[name] === "locked"),
  ...LOCKED_TOO,
]);

/** What runs in the backend, for the parts of the UI that show it or wait for it. */
export interface BackendActivity {
  readonly subscribe: (listener: () => void) => () => void;
  /**
   * The long action that runs, once it is worth showing (see {@link SHOWN_AFTER_MS}); of
   * several the one that locks the project, else the last one.
   */
  readonly shown: () => RunningAction | null;
  /** {@link refusal} once it holds long enough to be worth showing (greyed out tools). */
  readonly lockShown: () => string | null;
  /** Why the project cannot be changed right now, from the first moment; `null` if it can. */
  readonly refusal: () => string | null;
  /** Whether a change is on its way, so that the scene shown is not the newest one. */
  readonly changePending: () => boolean;
  /**
   * The Model Branches that came with the state `project`, after a switch to another branch;
   * `undefined` for every other state, whose branches the caller asks the core for.
   */
  readonly branchesOf: (project: ProjectState) => readonly ModelBranch[] | undefined;
  /** Notes `branches` for {@link branchesOf}, from an answer without a state (a new branch). */
  readonly noteBranches: (project: ProjectState, branches: readonly ModelBranch[]) => void;
  /**
   * What the core may answer otherwise since the last call (#628), for the state that is shown now:
   * what the accepted changes touched (see {@link subjectsOf}), and everything once a state came
   * that names no changes, e.g. of another branch, a Pull or „Aktualisieren“.
   */
  readonly takeChanged: () => ReadonlySet<Subject>;
  /**
   * Runs `work`, which reads before it changes or changes several times, as one step in the
   * order of the user: what is sent after it (e.g. Rückgängig) waits until `work` is done.
   * `work` uses the client it gets, whose calls do not wait.
   */
  readonly inOrder: <T>(work: (backend: BackendClient) => Promise<T>) => Promise<T>;
  /**
   * Tells the core that a view shows `plans` from now on, so that it draws them before all others
   * (#667); the result takes it back. Several views may show something at once.
   */
  readonly show: (plans: ShownPlans) => () => void;
  /**
   * Calls `listener` with the state of the project whenever the core has drawn more of what the
   * state still lacks (`ProjectState.pending`, #667); the result stops it. As long as somebody
   * listens, the rest is drawn one piece after the other, beside all the user does.
   */
  readonly onDrawn: (listener: (state: ProjectState) => void) => () => void;
}

/** The activity without a backend: nothing ever runs. */
export const IDLE: BackendActivity = {
  subscribe: () => () => {},
  shown: () => null,
  lockShown: () => null,
  refusal: () => null,
  changePending: () => false,
  branchesOf: () => undefined,
  noteBranches: () => {},
  takeChanged: () => new Set(SUBJECTS),
  inOrder: () => Promise.reject(new Error("inOrder needs a BackendProvider")),
  show: () => () => {},
  onDrawn: () => () => {},
};

type Call = (...input: unknown[]) => unknown;
type AnyAnswer = Result<unknown, ErrorMessage>;

/**
 * The one place between the UI and the backend that knows what runs (#502). Every component
 * calls `backend` through {@link client}, so no way to a change gets around it:
 *
 * - While a long action locks the project (see {@link Locks}), what changes it is refused with
 *   the reason, as an error the caller shows like every other; what only reads goes through. A
 *   second opening is refused too.
 * - What is sent goes in the order of the user, also behind {@link BackendActivity.inOrder}.
 * - A change that names a part by its place waits for no other change; it is refused.
 * - An answer never brings back an older state (see {@link #newest}).
 * - An answer with a state comes once the meshes of the state are there (see {@link MeshStore}).
 * - What a state still lacks is drawn behind and comes as further states ({@link onDrawn}, #667).
 */
export class BackendGuard implements BackendActivity {
  readonly #backend: CoreClient;
  readonly #listeners = new Set<() => void>();
  /** The long actions that run, in the order they began: one, or more beside the network. */
  #running: readonly Running[] = [];
  /** How many changes are on their way. */
  #changing = 0;
  /** Settles once the last work of {@link inOrder} is done; `null` without one. */
  #before: Promise<unknown> | null = null;
  /** How many answers with a state came, from the queue of the backend and from beside it. */
  readonly #states = { queue: 0, beside: 0 };
  /** The state that came last, into which a {@link DisplayChange} is put. */
  readonly #last = new LastState((key) => this.meshStore.geometry(key) !== undefined);
  /** The Model Branches that came with a state. */
  readonly #branches = new WeakMap<ProjectState, readonly ModelBranch[]>();

  /** What {@link takeChanged} gives next. */
  #outdated = new Set<Subject>();

  /** What the views show, see {@link show}, and whether the core is about to hear of it. */
  readonly #shownPlans = new Set<ShownPlans>();
  #tellingPlans = false;
  /** Who takes what was drawn behind, see {@link onDrawn}. */
  readonly #drawnListeners = new Set<(state: ProjectState) => void>();
  /** The state they got last. */
  #drawn: ProjectState | null = null;
  /** Whether {@link #drawRest} runs, and whether there was a new reason for it meanwhile. */
  #drawing = false;
  #drawAgain = false;
  /** The state drawn behind that did not reach the listeners yet. */
  #undelivered: ProjectState | null = null;
  /** How many answers with a state wait for its meshes, and who waits for them. */
  #settling = 0;
  #afterSettling: (() => void)[] = [];

  /** The geometry of the meshes of the project. */
  readonly meshStore: MeshStore;
  /** The backend for the components. */
  readonly client: BackendClient;
  /** The backend for the work of {@link inOrder}, which had its turn already. */
  readonly #inTurn: BackendClient;

  constructor(backend: CoreClient) {
    this.#backend = backend;
    this.meshStore = new MeshStore((keys) => backend.meshes(keys));
    this.client = this.#through((name, input) => this.#call(name, input));
    this.#inTurn = this.#through((name, input) => this.#send(name, input));
  }

  /** Listens to the progress of the backend; the result stops it. */
  connect(): () => void {
    const stop = this.#backend.onBackendProgress((progress) => this.#report(progress));
    return () => {
      stop();
      this.#running.forEach(({ timers }) => timers.forEach(clearTimeout));
    };
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };

  readonly shown = (): RunningAction | null => {
    const shown = this.#running.filter((running) => running.shown);
    return (shown.find((running) => running.locking) ?? shown.at(-1))?.state ?? null;
  };

  readonly refusal = (): string | null =>
    reasonOf(this.#running.find((running) => running.locking));

  readonly lockShown = (): string | null =>
    reasonOf(this.#running.find((running) => running.lockShown));

  readonly changePending = (): boolean => this.#changing > 0 || this.#before !== null;

  readonly branchesOf = (project: ProjectState): readonly ModelBranch[] | undefined =>
    this.#branches.get(project);

  readonly noteBranches = (project: ProjectState, branches: readonly ModelBranch[]): void =>
    void this.#branches.set(project, branches);

  readonly takeChanged = (): ReadonlySet<Subject> => {
    const changed = this.#outdated;
    this.#outdated = new Set();
    return changed;
  };

  readonly inOrder = <T>(work: (backend: BackendClient) => Promise<T>): Promise<T> => {
    if (this.refusal() !== null) {
      // Its calls get the refusal.
      return work(this.client);
    }
    const done = this.#behind(() => work(this.#inTurn));
    const settled: Promise<unknown> = done
      .catch(() => {})
      .then(() => {
        if (this.#before === settled) {
          this.#before = null;
        }
      });
    this.#before = settled;
    return done;
  };

  readonly show = (plans: ShownPlans): (() => void) => {
    this.#shownPlans.add(plans);
    this.#tellPlans();
    return () => {
      this.#shownPlans.delete(plans);
      this.#tellPlans();
    };
  };

  /** Tells the core what the views show, once for all that changes at the same time (a tab). */
  #tellPlans(): void {
    if (this.#tellingPlans) {
      return;
    }
    this.#tellingPlans = true;
    queueMicrotask(() => {
      this.#tellingPlans = false;
      const views = [...this.#shownPlans];
      const places = new Map<string, ScenePlace>(
        views.flatMap((view) => view.places.map((place) => [placeName(place), place] as const)),
      );
      // Without an open project, e.g. as its views go, there is nobody to tell.
      const model = views.some((view) => view.model);
      this.#backend.showPlans([...places.values()], model).catch(() => {});
      void this.#drawRest();
    });
  }

  readonly onDrawn = (listener: (state: ProjectState) => void): (() => void) => {
    this.#drawnListeners.add(listener);
    // Something may have been drawn while the one who listens now was still on its way.
    if (this.#drawn !== null && this.#drawn === this.#last.shown) {
      listener(this.#drawn);
    }
    void this.#drawRest();
    return () => void this.#drawnListeners.delete(listener);
  };

  /**
   * Draws what the last state still lacks, one piece after the other, and hands each on. It locks
   * nothing and shows no progress. Every answer with a state, every new thing the views show and
   * every new listener starts it. It ends when nothing is missing, and also with an error, meshes
   * that cannot be had or an answer without progress, so that it never asks in a circle: then it
   * tries once more with the next of these reasons.
   */
  async #drawRest(): Promise<void> {
    this.#drawAgain = true;
    if (this.#drawing) {
      return;
    }
    this.#drawing = true;
    const steps: DrawingSteps = { readAnew: false, without: 0 };
    try {
      while (this.#drawAgain) {
        this.#drawAgain = false;
        while (this.#drawnListeners.size > 0 && (await this.#drawNext(steps))) {
          // The next piece.
        }
      }
    } finally {
      this.#drawing = false;
    }
  }

  /** The next step of {@link #drawRest}; whether another one makes sense. */
  async #drawNext(steps: DrawingSteps): Promise<boolean> {
    const isOpen = () =>
      this.#last.shown !== null &&
      (this.#last.shown.pending != null || this.#last.shown === this.#undelivered);
    if (!isOpen()) {
      return false;
    }
    // What the user sees and does goes first.
    await new Promise((resolve) => setTimeout(resolve, 0));
    await this.#settled();
    const before = this.#last.shown;
    if (before === null || !isOpen()) {
      return false;
    }
    if (before === this.#undelivered) {
      return this.#handOn(before);
    }
    const answer = await this.#backend.drawPending().catch(() => null);
    if (answer?.status !== "ok") {
      return false;
    }
    let state = this.#last.after(answer.data);
    if (state !== null) {
      steps.readAnew = false;
      // Bodies come without their scenes until the last one is built. Each step builds one at
      // least, so after more steps than there are components there is no progress.
      steps.without = samePending(before, state) ? steps.without + 1 : 0;
      if (steps.without > partCount(before)) {
        steps.without = 0;
        return false;
      }
      if (state === before) {
        return true;
      }
    } else {
      if (this.#last.shown !== before) {
        // Made for the state before the one that came meanwhile.
        steps.readAnew = false;
        return true;
      }
      // The core is ahead: something between the two states got lost or is still on its way.
      if (steps.readAnew) {
        steps.readAnew = false;
        return false;
      }
      steps.readAnew = true;
      state = await this.#stateNow().catch(() => null);
      if (state === null) {
        return false;
      }
    }
    this.#undelivered = state;
    return this.#handOn(state);
  }

  /**
   * Hands the state `state`, with more drawn in it, to those who listen once its meshes are there;
   * `false` if they cannot be had. A newer state that came meanwhile has all of it and goes its own
   * way.
   */
  async #handOn(state: ProjectState): Promise<boolean> {
    await this.#settled();
    if (this.#last.shown !== state) {
      return true;
    }
    await this.meshStore.ready(state);
    if (this.#last.shown !== state || this.#settling > 0) {
      return true;
    }
    if (!this.meshStore.holds(state)) {
      return false;
    }
    this.#undelivered = null;
    this.#drawn = state;
    this.#drawnListeners.forEach((listener) => listener(state));
    return true;
  }

  /** Waits until no answer with a state waits for its meshes. */
  async #settled(): Promise<void> {
    while (this.#settling > 0) {
      await new Promise<void>((resolve) => this.#afterSettling.push(resolve));
    }
  }

  /**
   * A client whose methods go to `call`; the method of the backend is looked up with each call. For
   * all of them, `call` has the state of the project in the place of a {@link DisplayChange}.
   */
  #through(call: (name: Method, input: unknown[]) => unknown): BackendClient {
    const methods = new Map<string | symbol, unknown>();
    return new Proxy(this.#backend as unknown as BackendClient, {
      get: (backend, name) => {
        if (typeof Reflect.get(backend, name) !== "function") {
          return Reflect.get(backend, name);
        }
        let method = methods.get(name);
        if (method === undefined) {
          method = (...input: unknown[]) => call(name as Method, input);
          methods.set(name, method);
        }
        return method;
      },
    });
  }

  /** A call of a component. */
  #call(name: Method, input: unknown[]): unknown {
    if (IN_ORDER_TOO.has(name)) {
      return this.#behind(() => this.#send(name, input) as Promise<unknown>);
    }
    if (!LOCKED.has(name)) {
      return this.#send(name, input);
    }
    const refusal =
      this.refusal() ?? (BY_PLACE.has(name) && this.changePending() ? CHANGE_PENDING : null);
    if (refusal !== null) {
      const refused: AnyAnswer = { status: "error", error: { message: refusal } };
      return Promise.resolve(refused);
    }
    const long = LONG_ACTIONS[name];
    if (long === undefined) {
      return this.#behind(() => this.#send(name, input) as Promise<unknown>);
    }
    const running = this.#begin(long.action, long.locks);
    return this.#behind(() => this.#send(name, input) as Promise<AnyAnswer>).finally(() =>
      this.#end(running),
    );
  }

  /**
   * Notes the Model Branches for `state`. Asked before the UI has the state, the question stands
   * before all it asks for the state. Without an answer the UI asks again itself.
   */
  async #readBranches(state: ProjectState): Promise<void> {
    const branches = await this.#backend.branches().catch(() => null);
    if (branches?.status === "ok") {
      this.noteBranches(state, branches.data);
    }
  }

  /** Runs `send` once the work of {@link inOrder} sent before it is done, at once without one. */
  #behind<T>(send: () => Promise<T>): Promise<T> {
    return this.#before === null ? send() : this.#before.then(send);
  }

  /** Sends the call to the backend. */
  #send(name: Method, input: unknown[]): unknown {
    const beside = CHANGED_BESIDE[name];
    const send = () => {
      const answer = (this.#backend[name] as Call)(...input);
      return beside === undefined
        ? answer
        : (answer as Promise<unknown>).finally(() => this.#outdated.add(beside));
    };
    if (BESIDE.has(name) || name in CHANGES || name in STATES) {
      return this.#newest(name, send as () => Promise<AnyAnswer>);
    }
    if (name === "closeProject") {
      return (send as () => Promise<void>)().then(() => {
        this.#last.forget();
        this.#drawn = null;
        this.#undelivered = null;
        this.meshStore.release();
      });
    }
    return send();
  }

  /**
   * The answer of `send`, with the newest state of the project. The queue of the backend answers
   * in its order, but what waits for the network answers beside it (Pull, „In main mergen“): if
   * answers of both came while the other was on its way, nobody knows whose state is older, so
   * the state is read anew. That reading stands in the queue, behind all that was sent before.
   *
   * An answer with a {@link DisplayChange} becomes one with the whole state: the last one with the
   * change (#666). If its `sceneRevision` says that it was made for another state, e.g. one whose
   * answer from beside the queue is still on its way, the change is dropped and the state read anew.
   *
   * The answer waits for the meshes of its state (#620), so whoever gets it can show the state at
   * once and drop its preview; if a newer state comes meanwhile, the answer has that one.
   */
  async #newest(name: Method, send: () => Promise<AnyAnswer>): Promise<AnyAnswer> {
    const [own, other] = BESIDE.has(name)
      ? (["beside", "queue"] as const)
      : (["queue", "beside"] as const);
    const before = this.#states[other];
    const changes = name in CHANGES;
    this.#changing += changes ? 1 : 0;
    let settling = false;
    try {
      const answer = await send();
      const display = displayIn(answer);
      const held = display === null ? stateIn(answer) : this.#stateAfter(display);
      if (held === null) {
        return answer;
      }
      settling = true;
      this.#settling += 1;
      // A change that fits is right whatever came meanwhile. A state from before the last one lacks
      // something, e.g. what was drawn behind since (#667).
      const crossed =
        display === null &&
        (this.#states[other] !== before ||
          held.state!.sceneRevision < (this.#last.shown?.sceneRevision ?? 0));
      const shown = display !== null || crossed ? held.state : this.#last.take(held.state!, name in CHANGES || SAME_MODEL.has(name));
      this.#states[own] += 1;
      // Noted now, not with the state: it may never be shown, and the next one has its changes.
      changedBy(answer).forEach((subject) => this.#outdated.add(subject));
      const state = (crossed ? null : shown) ?? (await this.#stateNow());
      if (state === null) {
        return display === null ? answer : NO_STATE;
      }
      const ready = await this.meshStore.ready(state);
      if (SWITCHES.has(name)) {
        await this.#readBranches(ready);
      }
      return ready === held.state && display === null ? answer : held.replacedBy(ready);
    } finally {
      this.#changing -= changes ? 1 : 0;
      if (settling) {
        this.#settling -= 1;
        this.#afterSettling.splice(0).forEach((resolve) => resolve());
        void this.#drawRest();
      }
    }
  }

  /** The state after `change`; `state` is `null` if it has to be read anew. */
  #stateAfter(change: DisplayChange): StateInAnswer {
    return {
      state: this.#last.after(change),
      replacedBy: (state) => ({ status: "ok", data: state }),
    };
  }

  /** The state of the project now; `null` if none is open any more. */
  async #stateNow(): Promise<ProjectState | null> {
    for (;;) {
      const before = this.#states.beside;
      const answer = await this.#backend.projectState();
      if (answer.status !== "ok") {
        return null;
      }
      const state = this.#last.take(answer.data);
      if (this.#states.beside === before) {
        return state;
      }
    }
  }

  #begin(action: ProgressAction, locks: Locks): Running {
    const running: Running = {
      locks,
      state: { action, progress: null },
      shown: false,
      locking: false,
      lockShown: false,
      timers: [],
    };
    this.#running = [...this.#running, running];
    this.#later(running, () => {
      running.shown = true;
    });
    if (locks === "always") {
      this.#lock(running);
    }
    return running;
  }

  /** Locks the project until the end of `running`. */
  #lock(running: Running): void {
    running.locking = true;
    this.#later(running, () => {
      running.lockShown = true;
    });
  }

  /** Does `show` once `running` went on for {@link SHOWN_AFTER_MS}, and tells the UI. */
  #later(running: Running, show: () => void): void {
    running.timers.push(
      setTimeout(() => {
        show();
        this.#changed();
      }, SHOWN_AFTER_MS),
    );
  }

  #end(running: Running): void {
    running.timers.forEach(clearTimeout);
    this.#running = this.#running.filter((other) => other !== running);
    if (running.shown) {
      this.#changed();
    }
  }

  /**
   * Takes a report; one that comes after the end of its action counts for nothing. One without
   * a total only says that the action computes now (see {@link Locks}).
   */
  #report({ action, done, total }: BackendProgress): void {
    for (const running of this.#running.filter(({ state }) => state.action === action)) {
      if (running.locks === "computing" && !running.locking) {
        this.#lock(running);
      }
      if (total > 0) {
        running.state = { action, progress: { done, total } };
      }
    }
    if (this.shown()?.action === action) {
      this.#changed();
    }
  }

  #changed(): void {
    this.#listeners.forEach((listener) => listener());
  }
}

/** Why nothing changes while `running` locks the project; `null` without one. */
function reasonOf(running: Running | undefined): string | null {
  return running === undefined ? null : ACTION_TEXTS[running.state.action].reason;
}

/**
 * What the core may answer otherwise after `answer`, which has a state: what the entries of an
 * accepted change touched; everything if it names none.
 */
function changedBy(answer: AnyAnswer): readonly Subject[] {
  const { status, entries } =
    answer.status === "ok" ? (answer.data as Partial<ChangeResult>) : {};
  return status === "accepted" && entries !== undefined && entries.length > 0
    ? entries.flatMap(subjectsOf)
    : SUBJECTS;
}

/** For a {@link DisplayChange} of a project that is no longer open. */
const NO_STATE: AnyAnswer = {
  status: "error",
  error: { message: "Es ist kein Projekt geöffnet." },
};

/** What is drawn otherwise, if that is all `answer` has; `null` for every other answer. */
function displayIn(answer: AnyAnswer): DisplayChange | null {
  return answer?.status === "ok" &&
    typeof answer.data === "object" &&
    answer.data !== null &&
    "basedOn" in answer.data
    ? (answer.data as DisplayChange)
    : null;
}

/** The state of the project in an answer, and the same answer with another state in its place. */
interface StateInAnswer {
  /** `null` if the answer has not enough to know it. */
  readonly state: ProjectState | null;
  readonly replacedBy: (state: ProjectState) => AnyAnswer;
}

/**
 * The state `answer` holds: alone, as `state` of a {@link ChangeResult}, or as `project`, e.g. of
 * a Pull; `null` for an answer without one.
 */
function stateIn(answer: AnyAnswer): StateInAnswer | null {
  if (answer?.status !== "ok" || typeof answer.data !== "object" || answer.data === null) {
    return null;
  }
  const data = answer.data as Record<string, unknown>;
  if ("scenes" in data) {
    return {
      state: answer.data as ProjectState,
      replacedBy: (state) => ({ status: "ok", data: state }),
    };
  }
  for (const field of ["state", "project"]) {
    if (field in data) {
      return {
        state: data[field] as ProjectState,
        replacedBy: (state) => ({ status: "ok", data: { ...data, [field]: state } }),
      };
    }
  }
  return null;
}
