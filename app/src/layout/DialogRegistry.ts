import type { ReactElement } from "react";

/** A dialog as the shell shows it: its title and the dialog for what it was opened with. */
export interface ShownDialog {
  readonly title: string;
  readonly component: ReactElement;
}

/** A dialog registered by a component, with the component that registered it. */
interface Entry {
  readonly owner: string;
  readonly render: (target: unknown) => ReactElement;
  /** What it was opened with last; `undefined` until then. */
  readonly target: unknown;
  readonly shown: ShownDialog;
}

/**
 * The dialogs that components register themselves with `useDialog` and `useDialogFor` while
 * they are mounted (#251), by id. Kept outside React state like the actions, so that a
 * component registering its dialog anew on every render (with its latest props) renders
 * only the dialog that is open. The shell makes one and gives it to `LayoutContractProvider`;
 * `openDialog` opens these like the registrations of place `dialog`.
 */
export class DialogRegistry {
  readonly #dialogs = new Map<string, Entry>();
  readonly #listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** Whether a component registers the dialog `id` now. */
  has(id: string): boolean {
    return this.#dialogs.has(id);
  }

  /** The dialog `id` as it is to be shown; `undefined` if no component registers it. */
  readonly dialog = (id: string): ShownDialog | undefined => this.#dialogs.get(id)?.shown;

  /**
   * Registers the dialog `id` for `owner`, or updates it if `owner` registers it already;
   * it keeps what it was opened with. Throws if another component registers the same id.
   */
  offer(
    owner: string,
    id: string,
    title: string,
    render: (target: unknown) => ReactElement,
  ): void {
    const registered = this.#dialogs.get(id);
    if (registered !== undefined && registered.owner !== owner) {
      throw new Error(`Layout contract: the dialog "${id}" is registered twice`);
    }
    const target = registered?.target;
    this.#dialogs.set(id, { owner, render, target, shown: { title, component: render(target) } });
    this.#changed();
  }

  withdraw(owner: string, id: string): void {
    if (this.#dialogs.get(id)?.owner === owner) {
      this.#dialogs.delete(id);
      this.#changed();
    }
  }

  /** Makes `target` what the dialog `id` is shown for, until the next. */
  aim(id: string, target: unknown): void {
    const registered = this.#dialogs.get(id);
    if (registered === undefined) {
      throw new Error(`Layout contract: nothing is registered as "${id}"`);
    }
    this.#dialogs.set(id, {
      ...registered,
      target,
      shown: { title: registered.shown.title, component: registered.render(target) },
    });
    this.#changed();
  }

  #changed(): void {
    for (const listener of this.#listeners) {
      listener();
    }
  }
}
