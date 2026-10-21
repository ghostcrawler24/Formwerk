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

import type {
  Action,
  InfoboxField,
  LayoutContract,
  Status,
  StatusField,
} from "./contract";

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
  /** The fields of the infobox by the component that offers them, in the order first offered. */
  readonly #infobox = new Map<string, readonly InfoboxField[]>();
  #infoboxList: readonly InfoboxField[] = [];
  readonly #listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly status = (): Status => this.#status;

  readonly actions = (): readonly Action[] => this.#actionList;

  readonly infobox = (): readonly InfoboxField[] => this.#infoboxList;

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

  /** Offers `fields` for `owner` in the infobox, replacing what `owner` offered before. */
  offerInfobox(owner: string, fields: readonly InfoboxField[]): void {
    if (fields.length === 0) {
      this.withdrawInfobox(owner);
      return;
    }
    this.#infobox.set(owner, fields);
    this.#infoboxChanged();
  }

  withdrawInfobox(owner: string): void {
    if (this.#infobox.delete(owner)) {
      this.#infoboxChanged();
    }
  }

  #infoboxChanged(): void {
    this.#infoboxList = [...this.#infobox.values()].flat();
    this.#changed();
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
 * group, icon or the ids and labels of its `items` change. Throws if another component offers an action with the same id.
 */
export function useAction(action: Action): void {
  const { board } = useLayoutContractContext();
  const owner = useId();
  // The latest `run`, so a new function on every render does not offer the action anew.
  const run = useRef(action.run);
  const doubleRun = useRef(action.doubleRun);
  // Likewise the latest entries: offered anew only when their ids or labels change.
  const items = useRef(action.items);
  useLayoutEffect(() => {
    run.current = action.run;
    doubleRun.current = action.doubleRun;
    items.current = action.items;
  });
  const { id, label, menu, title, pressed, disabled, group, icon } = action;
  const hasDoubleRun = action.doubleRun !== undefined;
  const itemsKey =
    action.items === undefined
      ? null
      : JSON.stringify(action.items.map((item) => [item.id, item.label]));
  useEffect(() => {
    const entries: [string, string][] | null = itemsKey === null ? null : JSON.parse(itemsKey);
    board.offerAction(owner, {
      id,
      label,
      menu,
      title,
      pressed,
      disabled,
      group,
      icon,
      items: entries?.map(([itemId, itemLabel]) => ({
        id: itemId,
        label: itemLabel,
        run: () => items.current?.find((item) => item.id === itemId)?.run(),
      })),
      run: () => run.current(),
      doubleRun: hasDoubleRun ? () => doubleRun.current?.() : undefined,
    });
  }, [
    board,
    owner,
    id,
    label,
    menu,
    title,
    pressed,
    disabled,
    group,
    icon,
    hasDoubleRun,
    itemsKey,
  ]);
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

/**
 * Offers `fields` to the infobox while the component is mounted, in this order; whatever
 * shows the infobox ({@link useInfoboxFields}) keeps them up to date when what they show
 * changes (kind, label, value, unit, read-only). Offering no fields takes back what was
 * offered. The functions of the latest render count (`onCommit`, `onNext`, `format`).
 * Several components may offer fields at the same time, e.g. the selected component and a
 * tool; the infobox shows them one after the other.
 */
export function useInfobox(fields: readonly InfoboxField[]): void {
  const { board } = useLayoutContractContext();
  const owner = useId();
  const latest = useRef(fields);
  useLayoutEffect(() => {
    latest.current = fields;
  });
  // What is shown of the fields; their functions come from `latest`.
  const shown = JSON.stringify(
    fields.map((field) =>
      field.kind === "length"
        ? {
            kind: field.kind,
            id: field.id,
            label: field.label,
            value: field.value,
            text: field.format.text(field.value),
            symbol: field.format.symbol,
            readOnly: field.readOnly ?? false,
            note: field.note ?? null,
          }
        : field.kind === "choice"
          ? {
              kind: field.kind,
              id: field.id,
              label: field.label,
              value: field.value,
              options: field.options,
            }
          : { kind: field.kind, id: field.id, label: field.label, value: field.value },
    ),
  );
  useEffect(() => {
    const now = (id: string) => latest.current.find((field) => field.id === id);
    board.offerInfobox(
      owner,
      latest.current.map((field): InfoboxField => {
        if (field.kind === "length") {
          const current = () => {
            const found = now(field.id);
            return found?.kind === "length" ? found : field;
          };
          return {
            ...field,
            format: {
              symbol: field.format.symbol,
              text: (metres) => current().format.text(metres),
              parse: (text) => current().format.parse(text),
            },
            onCommit: (metres) => current().onCommit(metres),
          };
        }
        if (field.kind === "choice") {
          return {
            ...field,
            onChoose: (value) => {
              const found = now(field.id);
              return found?.kind === "choice" ? found.onChoose(value) : undefined;
            },
          };
        }
        return {
          ...field,
          onNext: () => {
            const found = now(field.id);
            return found?.kind === "cycle" ? found.onNext() : undefined;
          },
        };
      }),
    );
  }, [board, owner, shown]);
  useEffect(() => () => board.withdrawInfobox(owner), [board, owner]);
}

/**
 * The fields offered to the infobox, in the order they were first offered: for the
 * component that shows them.
 */
export function useInfoboxFields(): readonly InfoboxField[] {
  const { board } = useLayoutContractContext();
  return useSyncExternalStore(board.subscribe, board.infobox);
}
