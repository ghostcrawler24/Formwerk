import {
  createContext,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";

import type { Action, LayoutContract, Status, StatusField } from "./contract";

/**
 * What a shell decides by itself: which dialog is open and which tab is shown. The rest of
 * the {@link LayoutContract} (status bar, actions) is the same in every shell and comes
 * from {@link LayoutContractProvider}.
 */
export type ShellNavigation = Pick<LayoutContract, "openDialog" | "closeDialog" | "openTab">;

/**
 * What components write for others to show: the fields of the status bar and the offered
 * actions. Kept outside React state, so that writing, e.g. the coordinates on every move
 * of the pointer, renders only the components that show it.
 */
class LayoutContractBoard {
  #status: Status = {
    coordinates: null,
    scale: null,
    live: null,
    hint: null,
    counters: null,
    measurement: null,
  };
  /** By id, in the order they were first offered, with the component that offers each. */
  readonly #actions = new Map<string, { owner: string; action: Action }>();
  #actionList: readonly Action[] = [];
  readonly #listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly status = (): Status => this.#status;

  readonly actions = (): readonly Action[] => this.#actionList;

  setStatus(field: StatusField, text: string | null): void {
    if (this.#status[field] === text) {
      return;
    }
    this.#status = { ...this.#status, [field]: text };
    this.#changed();
  }

  /** Offers `action` for `owner`, or updates it in its place if `owner` offers it already. */
  offerAction(owner: string, action: Action): void {
    const offered = this.#actions.get(action.id);
    if (offered !== undefined && offered.owner !== owner) {
      throw new Error(`Layout contract: the action "${action.id}" is offered twice`);
    }
    this.#actions.set(action.id, { owner, action });
    this.#actionsChanged();
  }

  withdrawAction(owner: string, id: string): void {
    if (this.#actions.get(id)?.owner === owner) {
      this.#actions.delete(id);
      this.#actionsChanged();
    }
  }

  #actionsChanged(): void {
    this.#actionList = [...this.#actions.values()].map((offered) => offered.action);
    this.#changed();
  }

  #changed(): void {
    for (const listener of this.#listeners) {
      listener();
    }
  }
}

/** What the provider gives the components inside. */
interface Provided {
  readonly contract: LayoutContract;
  readonly board: LayoutContractBoard;
}

const LayoutContractContext = createContext<Provided | null>(null);

/**
 * Gives every component inside the layout contract. A shell wraps everything it renders
 * in it and passes what it decides by itself as `navigation`; status bar and actions
 * come from here. The {@link LayoutContract} stays the same object while the provider
 * lives.
 */
export function LayoutContractProvider({
  navigation,
  children,
}: {
  navigation: ShellNavigation;
  children: ReactNode;
}) {
  const [board] = useState(() => new LayoutContractBoard());
  const current = useRef(navigation);
  useLayoutEffect(() => {
    current.current = navigation;
  });
  const value = useMemo((): Provided => {
    const contract: LayoutContract = {
      openDialog: (id) => current.current.openDialog(id),
      closeDialog: (id) => current.current.closeDialog(id),
      openTab: (id) => current.current.openTab(id),
      setStatus: (field, text) => board.setStatus(field, text),
    };
    return { contract, board };
  }, [board]);
  return (
    <LayoutContractContext.Provider value={value}>{children}</LayoutContractContext.Provider>
  );
}

function useLayoutContractContext(): Provided {
  const context = useContext(LayoutContractContext);
  if (context === null) {
    throw new Error("the layout contract needs a shell around the component");
  }
  return context;
}

/** The layout contract for this component: the same wherever the component is. */
export function useLayoutContract(): LayoutContract {
  return useLayoutContractContext().contract;
}

/**
 * Offers `action` while the component is mounted; whatever shows the offered actions
 * ({@link useActions}) keeps it up to date when label, menu, title, `pressed`, `disabled`,
 * group or icon change. Throws if another component offers an action with the same id.
 */
export function useAction(action: Action): void {
  const { board } = useLayoutContractContext();
  const owner = useId();
  // The latest `run`, so a new function on every render does not offer the action anew.
  const run = useRef(action.run);
  const doubleRun = useRef(action.doubleRun);
  useLayoutEffect(() => {
    run.current = action.run;
    doubleRun.current = action.doubleRun;
  });
  const { id, label, menu, title, pressed, disabled, group, icon } = action;
  const hasDoubleRun = action.doubleRun !== undefined;
  useEffect(() => {
    board.offerAction(owner, {
      id,
      label,
      menu,
      title,
      pressed,
      disabled,
      group,
      icon,
      run: () => run.current(),
      doubleRun: hasDoubleRun ? () => doubleRun.current?.() : undefined,
    });
  }, [board, owner, id, label, menu, title, pressed, disabled, group, icon, hasDoubleRun]);
  useEffect(() => () => board.withdrawAction(owner, id), [board, owner, id]);
}

/** The offered actions, in the order they were first offered: for the component that shows them. */
export function useActions(): readonly Action[] {
  const { board } = useLayoutContractContext();
  return useSyncExternalStore(board.subscribe, board.actions);
}

/** What is written into the status bar: for the component that shows it. */
export function useStatus(): Status {
  const { board } = useLayoutContractContext();
  return useSyncExternalStore(board.subscribe, board.status);
}
