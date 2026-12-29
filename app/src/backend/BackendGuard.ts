import type {
  BackendClient,
  BackendProgress,
  ChangeResult,
  ErrorMessage,
  ProgressAction,
  ProjectState,
  Result,
} from "./BackendClient";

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
};

/** Why a change of a part the view names by its place is refused while another one is on its way. */
export const CHANGE_PENDING =
  "Die letzte Änderung wird noch berechnet. Bitte danach noch einmal versuchen.";

/**
 * The methods that are a long action: from their call to their answer, also an error or a
 * crash, the project is locked, and the bar shows the reports of their action. „Von GitHub
 * öffnen“ counts from the start of the clone: the project it opens replaces the open one.
 */
const LONG_ACTIONS: Partial<Record<Method, ProgressAction>> = {
  openProject: "openProject",
  cloneProject: "openProject",
};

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
  choosePlanPenSet: "locked",
  chooseRenovationFilter: "locked",
  createBranchAt: "locked",
  switchBranch: "locked",
  migrateCurrentBranch: "locked",
  mergeFinish: "locked",
};

/**
 * What else must not run beside a long action: it writes commits, branches or the answers of a
 * merge. `sendAiOrder` answers with no `Result`, so the chat asks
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
];

/**
 * The changes that name a part by its place in the scene shown: the number of a point, an edge,
 * a slope arrow or a slope divider. While another change is on its way, the scene shown is the
 * one before it, and the number may mean another part afterwards.
 */
const BY_PLACE: ReadonlySet<Method> = new Set<Method>(["editSlabOutline", "editSlabSlope"]);

/**
 * The methods with a state of the project in their answer that run beside the queue of the
 * backend, because they wait for the network: their answer may overtake one of the queue or
 * come after it.
 */
const BESIDE: ReadonlySet<Method> = new Set<Method>([
  "cloneProject",
  "pullRemote",
  "mergeIntoMainFinish",
  "createIssueFromComment",
]);

/**
 * What waits for the work of {@link BackendActivity.inOrder} sent before it without changing
 * the project. The installing of a new version ends the app (#530): cut in between, the rest of
 * that work would be lost. It is not locked while a long action runs and locks nothing itself:
 * the backend installs only once everything sent to it is done, also an opening or a clone, and
 * until then, e.g. while the version loads, the project stays usable and every change is saved.
 * `appVersion` and `checkForUpdate` have nothing to wait for.
 */
const IN_ORDER_TOO: ReadonlySet<Method> = new Set<Method>(["installUpdate"]);

const LOCKED: ReadonlySet<Method> = new Set<Method>([
  ...(Object.keys(CHANGES) as Method[]),
  ...(Object.keys(STATES) as (keyof typeof STATES)[]).filter((name) => STATES[name] === "locked"),
  ...LOCKED_TOO,
]);

/** What runs in the backend, for the parts of the UI that show it or wait for it. */
export interface BackendActivity {
  readonly subscribe: (listener: () => void) => () => void;
  /** The long action that runs, once it is worth showing (see {@link SHOWN_AFTER_MS}). */
  readonly shown: () => RunningAction | null;
  /** Why the project cannot be changed right now, from the first moment; `null` if it can. */
  readonly refusal: () => string | null;
  /** Whether a change is on its way, so that the scene shown is not the newest one. */
  readonly changePending: () => boolean;
  /**
   * Runs `work`, which reads before it changes or changes several times, as one step in the
   * order of the user: what is sent after it (e.g. Rückgängig) waits until `work` is done.
   * `work` uses the client it gets, whose calls do not wait.
   */
  readonly inOrder: <T>(work: (backend: BackendClient) => Promise<T>) => Promise<T>;
}

/** The activity without a backend: nothing ever runs. */
export const IDLE: BackendActivity = {
  subscribe: () => () => {},
  shown: () => null,
  refusal: () => null,
  changePending: () => false,
  inOrder: () => Promise.reject(new Error("inOrder needs a BackendProvider")),
};

type Call = (...input: unknown[]) => unknown;
type AnyAnswer = Result<unknown, ErrorMessage>;

/**
 * The one place between the UI and the backend that knows what runs (#502). Every component
 * calls `backend` through {@link client}, so no way to a change gets around it:
 *
 * - While a long action runs, what changes the project is refused with the reason, as an error
 *   the caller shows like every other; what only reads goes through. A second opening is
 *   refused too.
 * - What is sent goes in the order of the user, also behind {@link BackendActivity.inOrder}.
 * - A change that names a part by its place waits for no other change; it is refused.
 * - An answer never brings back an older state (see {@link #newest}).
 */
export class BackendGuard implements BackendActivity {
  readonly #backend: BackendClient;
  readonly #listeners = new Set<() => void>();
  /** The long action that runs. */
  #running: RunningAction | null = null;
  #isShown = false;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** How many changes are on their way. */
  #changing = 0;
  /** Settles once the last work of {@link inOrder} is done; `null` without one. */
  #before: Promise<unknown> | null = null;
  /** How many answers with a state came, from the queue of the backend and from beside it. */
  readonly #states = { queue: 0, beside: 0 };

  /** The backend for the components. */
  readonly client: BackendClient;
  /** The backend for the work of {@link inOrder}, which had its turn already. */
  readonly #inTurn: BackendClient;

  constructor(backend: BackendClient) {
    this.#backend = backend;
    this.client = this.#through((name, input) => this.#call(name, input));
    this.#inTurn = this.#through((name, input) => this.#send(name, input));
  }

  /** Listens to the progress of the backend; the result stops it. */
  connect(): () => void {
    const stop = this.#backend.onBackendProgress((progress) => this.#report(progress));
    return () => {
      stop();
      clearTimeout(this.#timer);
    };
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };

  readonly shown = (): RunningAction | null => (this.#isShown ? this.#running : null);

  readonly refusal = (): string | null =>
    this.#running === null ? null : ACTION_TEXTS[this.#running.action].reason;

  readonly changePending = (): boolean => this.#changing > 0 || this.#before !== null;

  readonly inOrder = <T>(work: (backend: BackendClient) => Promise<T>): Promise<T> => {
    if (this.#running !== null) {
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

  /** A client whose methods go to `call`; the method of the backend is looked up with each call. */
  #through(call: (name: Method, input: unknown[]) => unknown): BackendClient {
    const methods = new Map<string | symbol, unknown>();
    return new Proxy(this.#backend, {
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
    const action = LONG_ACTIONS[name];
    if (action === undefined) {
      return this.#behind(() => this.#send(name, input) as Promise<unknown>);
    }
    this.#begin(action);
    return this.#behind(() => this.#send(name, input) as Promise<unknown>).finally(() =>
      this.#end(),
    );
  }

  /** Runs `send` once the work of {@link inOrder} sent before it is done, at once without one. */
  #behind<T>(send: () => Promise<T>): Promise<T> {
    return this.#before === null ? send() : this.#before.then(send);
  }

  /** Sends the call to the backend. */
  #send(name: Method, input: unknown[]): unknown {
    const send = () => (this.#backend[name] as Call)(...input);
    if (BESIDE.has(name) || name in CHANGES || name in STATES) {
      return this.#newest(name, send as () => Promise<AnyAnswer>);
    }
    return send();
  }

  /**
   * The answer of `send`, with the newest state of the project. The queue of the backend answers
   * in its order, but what waits for the network answers beside it (Pull, „In main mergen“): if
   * answers of both came while the other was on its way, nobody knows whose state is older, so
   * the state is read anew. That reading stands in the queue, behind all that was sent before.
   */
  async #newest(name: Method, send: () => Promise<AnyAnswer>): Promise<AnyAnswer> {
    const [own, other] = BESIDE.has(name)
      ? (["beside", "queue"] as const)
      : (["queue", "beside"] as const);
    const before = this.#states[other];
    const changes = name in CHANGES;
    this.#changing += changes ? 1 : 0;
    try {
      const answer = await send();
      const place = placeOfState(answer);
      if (place === null) {
        return answer;
      }
      this.#states[own] += 1;
      if (this.#states[other] === before) {
        return answer;
      }
      const state = await this.#stateNow();
      return state === null ? answer : place(state);
    } finally {
      this.#changing -= changes ? 1 : 0;
    }
  }

  /** The state of the project now; `null` if none is open any more. */
  async #stateNow(): Promise<ProjectState | null> {
    for (;;) {
      const before = this.#states.beside;
      const answer = await this.#backend.projectState();
      if (answer.status !== "ok") {
        return null;
      }
      if (this.#states.beside === before) {
        return answer.data;
      }
    }
  }

  #begin(action: ProgressAction): void {
    this.#running = { action, progress: null };
    this.#timer = setTimeout(() => {
      this.#isShown = true;
      this.#changed();
    }, SHOWN_AFTER_MS);
  }

  #end(): void {
    clearTimeout(this.#timer);
    this.#running = null;
    if (this.#isShown) {
      this.#isShown = false;
      this.#changed();
    }
  }

  /** Takes a report; one that comes after the end of its action counts for nothing. */
  #report({ action, done, total }: BackendProgress): void {
    if (this.#running?.action !== action) {
      return;
    }
    this.#running = { action, progress: { done, total } };
    if (this.#isShown) {
      this.#changed();
    }
  }

  #changed(): void {
    this.#listeners.forEach((listener) => listener());
  }
}

/**
 * How to put another state in the place of the one `answer` holds: alone, as `state` of a
 * {@link ChangeResult}, or as `project`, e.g. of a Pull; `null` for an answer without one.
 */
function placeOfState(answer: AnyAnswer): ((state: ProjectState) => AnyAnswer) | null {
  if (answer?.status !== "ok" || typeof answer.data !== "object" || answer.data === null) {
    return null;
  }
  const { data } = answer;
  if ("scenes" in data) {
    return (state) => ({ status: "ok", data: state });
  }
  for (const field of ["state", "project"]) {
    if (field in data) {
      return (state) => ({ status: "ok", data: { ...data, [field]: state } });
    }
  }
  return null;
}
