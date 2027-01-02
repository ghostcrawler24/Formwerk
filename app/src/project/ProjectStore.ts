import type { BackendClient, ErrorMessage, ProjectState, Result } from "../backend/BackendClient";
import type { BackendActivity } from "../backend/BackendGuard";
import type { MeshStore } from "../backend/MeshStore";
import { SUBJECTS, type Subject } from "../backend/Subjects";
import { keepEqual } from "./keepEqual";
import { BRANCHES } from "./questions";

/** What the store needs of the {@link BackendActivity}. */
type StoreActivity = Pick<BackendActivity, "branchesOf" | "noteBranches" | "takeChanged">;

/** How often each {@link Subject} may have changed; another object with every time. */
export type Revisions = Readonly<Record<Subject, number>>;

/** A question to the core that several parts of the UI ask (see {@link ProjectStore.load}). */
export interface Question<Data> {
  /** Names the question, with all it depends on beside `of`. */
  readonly key: string;
  /** What changes the answer. */
  readonly of: readonly Subject[];
  /**
   * Whether the answer stays until then; otherwise only who asks while it is on its way shares it:
   * for an answer that can change without the UI knowing (a Fetch, the issues on GitHub).
   */
  readonly keep?: boolean;
  readonly ask: (backend: BackendClient) => Promise<Result<Data, ErrorMessage>>;
}

/**
 * The state of one open project, outside of React (#627): the app makes a store when a project is
 * opened and lets go of it when it is closed. Views and panels read their part of it with
 * `useProject` and render only when that part changed, all in the same frame, so none ever shows
 * another state than the others.
 *
 * - {@link project} is another object after each state, also after an equal one: an answer of the
 *   core that is no part of the state (the branches, the comments) may be another one then. The
 *   parts of it that stayed equal are the same objects (see `keepEqual`).
 * - Nobody may change a state or a part of it, neither the one given nor the one read.
 */
export class ProjectStore {
  #project: ProjectState;
  readonly #meshStore: Pick<MeshStore, "holds">;
  readonly #activity: StoreActivity;
  readonly #listeners = new Set<() => void>();
  readonly #shownListeners = new Set<() => void>();
  readonly #answerListeners = new Set<() => void>();
  #revisions: Revisions = Object.fromEntries(
    SUBJECTS.map((subject) => [subject, 0]),
  ) as Record<Subject, number>;
  /** The answers of {@link load}, by the key of their question. */
  readonly #answers = new Map<
    string,
    { readonly revision: string; readonly answer: Promise<Result<unknown, ErrorMessage>> }
  >();

  constructor(
    project: ProjectState,
    meshStore: Pick<MeshStore, "holds">,
    activity: StoreActivity,
  ) {
    this.#project = project;
    this.#meshStore = meshStore;
    this.#activity = activity;
    // What the opening changed is of no answer here: nobody has asked yet.
    activity.takeChanged();
  }

  /** The state shown. */
  get project(): ProjectState {
    return this.#project;
  }

  /**
   * Shows the new state `state`. One of another project changes nothing, nor does one without all
   * its meshes (#620): the last picture stays until the next state. Nor does one from before the
   * state shown: what was drawn behind (#667) may have overtaken it, and has all it has.
   */
  take(state: ProjectState): void {
    if (
      state.folder !== this.#project.folder ||
      state.sceneRevision < this.#project.sceneRevision ||
      !this.#meshStore.holds(state)
    ) {
      return;
    }
    const project = Object.fromEntries(
      Object.entries(state).map(([name, part]) => [
        name,
        keepEqual(this.#project[name as keyof ProjectState], part),
      ]),
    ) as ProjectState;
    // What came with the state as the core sent it belongs to this one.
    const branches = this.#activity.branchesOf(state);
    if (branches !== undefined) {
      this.#activity.noteBranches(project, branches);
    }
    this.#project = project;
    this.#raise(this.#activity.takeChanged());
    if (branches !== undefined) {
      // The answer is here already: nobody has to ask once more for this state.
      this.#answers.set(BRANCHES.key, {
        revision: this.#revisionOf(BRANCHES),
        answer: Promise.resolve({ status: "ok", data: branches }),
      });
    }
    this.#listeners.forEach((listener) => listener());
    // React renders what the listeners asked for in a microtask it queued with them.
    queueMicrotask(() => {
      this.#shownListeners.forEach((listener) => listener());
      this.#answerListeners.forEach((listener) => listener());
      if (branches !== undefined) {
        this.#answers.delete(BRANCHES.key);
      }
    });
  }

  /** Names the state of what `question` depends on. */
  #revisionOf({ of }: Pick<Question<unknown>, "of">): string {
    return of.map((subject) => this.#revisions[subject]).join();
  }

  /** How often what the core answers beside the state may have changed. */
  get revisions(): Revisions {
    return this.#revisions;
  }

  /** The answers on `subjects` may be others now although no state came, e.g. after a commit. */
  readonly outdate = (subjects: readonly Subject[]): void => {
    this.#raise(new Set(subjects));
    this.#answerListeners.forEach((listener) => listener());
  };

  #raise(subjects: ReadonlySet<Subject>): void {
    if (subjects.size > 0) {
      this.#revisions = Object.fromEntries(
        SUBJECTS.map((subject) => [
          subject,
          this.#revisions[subject] + (subjects.has(subject) ? 1 : 0),
        ]),
      ) as Record<Subject, number>;
    }
  }

  /**
   * The answer of the core to `question`, asked of `backend` once for all who need it for the same
   * state (#628), and never one from before a change of what it depends on. An error is not kept:
   * the next one who needs the answer asks again.
   */
  load<Data>(
    backend: BackendClient,
    question: Question<Data>,
  ): Promise<Result<Data, ErrorMessage>> {
    const { key, keep = false, ask } = question;
    const revision = this.#revisionOf(question);
    const known = this.#answers.get(key);
    if (known?.revision === revision) {
      return known.answer as Promise<Result<Data, ErrorMessage>>;
    }
    const forget = () => {
      if (this.#answers.get(key)?.answer === answer) {
        this.#answers.delete(key);
      }
    };
    const answer = ask(backend).then(
      (result) => {
        if (!keep || result.status === "error") {
          forget();
        }
        return result;
      },
      (reason: unknown) => {
        forget();
        throw reason;
      },
    );
    this.#answers.set(key, { revision, answer });
    return answer;
  }

  /** Calls `listener` with every new state, to render; the result stops it. */
  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };

  /**
   * Calls `listener` once the views and panels have rendered a new state, for what follows from it
   * without being shown, e.g. a question to the core; the result stops it.
   */
  readonly onShown = (listener: () => void): (() => void) => {
    this.#shownListeners.add(listener);
    return () => void this.#shownListeners.delete(listener);
  };

  /**
   * Calls `listener` once the views and panels have rendered a new state, and after
   * {@link outdate}: when {@link revisions} may be others; the result stops it.
   */
  readonly onAnswers = (listener: () => void): (() => void) => {
    this.#answerListeners.add(listener);
    return () => void this.#answerListeners.delete(listener);
  };
}
