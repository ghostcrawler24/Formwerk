import type { ProjectState } from "../backend/BackendClient";
import type { BackendActivity } from "../backend/BackendGuard";
import type { MeshStore } from "../backend/MeshStore";
import { keepEqual } from "./keepEqual";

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
  readonly #activity: Pick<BackendActivity, "branchesOf" | "noteBranches">;
  readonly #listeners = new Set<() => void>();
  readonly #shownListeners = new Set<() => void>();

  constructor(
    project: ProjectState,
    meshStore: Pick<MeshStore, "holds">,
    activity: Pick<BackendActivity, "branchesOf" | "noteBranches">,
  ) {
    this.#project = project;
    this.#meshStore = meshStore;
    this.#activity = activity;
  }

  /** The state shown. */
  get project(): ProjectState {
    return this.#project;
  }

  /**
   * Shows the new state `state`. One of another project changes nothing, nor does one without all
   * its meshes (#620): the last picture stays until the next state.
   */
  take(state: ProjectState): void {
    if (state.folder !== this.#project.folder || !this.#meshStore.holds(state)) {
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
    this.#listeners.forEach((listener) => listener());
    // React renders what the listeners asked for in a microtask it queued with them.
    queueMicrotask(() => this.#shownListeners.forEach((listener) => listener()));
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
}
