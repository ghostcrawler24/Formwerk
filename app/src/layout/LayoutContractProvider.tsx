import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactElement,
  type ReactNode,
} from "react";

import type {
  Action,
  DialogRegistration,
  InfoboxField,
  LayoutContract,
  Status,
  StatusChoice,
  StatusField,
} from "./contract";
import { useLockReason } from "../backend/BackendContext";
import { DialogRegistry } from "./DialogRegistry";
import { liveField, shownField } from "./infoboxKinds";

/**
 * What a shell decides by itself: which dialog is open, which tab is shown and whether a
 * side panel is shown. The rest of
 * the {@link LayoutContract} (status bar, actions) is the same in every shell and comes
 * from {@link LayoutContractProvider}.
 */
export type ShellNavigation = Pick<
  LayoutContract,
  "openDialog" | "closeDialog" | "openTab" | "showPanel" | "hidePanel"
>;

/**
 * What components write for others to show: the fields of the status bar and the offered
 * actions. Kept outside React state, so that writing, e.g. the coordinates on every move
 * of the pointer, renders only the components that show it.
 */
class LayoutContractBoard {
  #status: Status = {
    coordinates: null,
    zoom: null,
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
  /** The choices of the status bar by the component that offers them, in the order offered. */
  readonly #choices = new Map<string, StatusChoice>();
  #choiceList: readonly StatusChoice[] = [];
  readonly #listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly status = (): Status => this.#status;

  readonly actions = (): readonly Action[] => this.#actionList;

  readonly infobox = (): readonly InfoboxField[] => this.#infoboxList;

  readonly choices = (): readonly StatusChoice[] => this.#choiceList;

  /** Offers `choice` for `owner` in the status bar, replacing what `owner` offered before. */
  offerChoice(owner: string, choice: StatusChoice): void {
    this.#choices.set(owner, choice);
    this.#choicesChanged();
  }

  withdrawChoice(owner: string): void {
    if (this.#choices.delete(owner)) {
      this.#choicesChanged();
    }
  }

  #choicesChanged(): void {
    this.#choiceList = [...this.#choices.values()];
    this.#changed();
  }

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
  readonly dialogs: DialogRegistry;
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
  dialogs,
  children,
}: {
  navigation: ShellNavigation;
  /**
   * Where the components register their dialogs ({@link useDialog}), which the shell opens
   * and shows; without it the provider's own, which no shell shows.
   */
  dialogs?: DialogRegistry;
  children: ReactNode;
}) {
  const [board] = useState(() => new LayoutContractBoard());
  const [ownDialogs] = useState(() => new DialogRegistry());
  const registry = dialogs ?? ownDialogs;
  const current = useRef(navigation);
  useLayoutEffect(() => {
    current.current = navigation;
  });
  const value = useMemo((): Provided => {
    const contract: LayoutContract = {
      openDialog: (id) => current.current.openDialog(id),
      closeDialog: (id) => current.current.closeDialog(id),
      openTab: (id) => current.current.openTab(id),
      showPanel: (id) => current.current.showPanel(id),
      hidePanel: (id) => current.current.hidePanel(id),
      setStatus: (field, text) => board.setStatus(field, text),
    };
    return { contract, board, dialogs: registry };
  }, [board, registry]);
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
 * `changesProject`, group, icon, `itemsLabel` or the ids and labels of its `items` change.
 * Throws if another component offers an action with the same id.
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
  const { id, label, menu, title, pressed, disabled, group, icon, panel, itemsLabel } = action;
  const { changesProject } = action;
  const hasDoubleRun = action.doubleRun !== undefined;
  const itemsKey =
    action.items === undefined
      ? null
      : JSON.stringify(action.items.map((item) => [item.id, item.label]));
  // Before the paint: a passive effect would show the action as it was for a moment beside a
  // component that is new already, e.g. „Rückgängig“ with the name of the step before.
  useLayoutEffect(() => {
    const entries: [string, string][] | null = itemsKey === null ? null : JSON.parse(itemsKey);
    board.offerAction(owner, {
      id,
      label,
      menu,
      title,
      pressed,
      disabled,
      changesProject,
      group,
      icon,
      panel,
      itemsLabel,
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
    changesProject,
    group,
    icon,
    panel,
    itemsLabel,
    hasDoubleRun,
    itemsKey,
  ]);
  useLayoutEffect(() => () => board.withdrawAction(owner, id), [board, owner, id]);
}

/**
 * The offered actions, in the order they were first offered: for the component that shows them.
 * While a long action runs, those that change the project are greyed out (#502), with the
 * reason as their title and without entries to fold out.
 */
export function useActions(): readonly Action[] {
  const { board } = useLayoutContractContext();
  const actions = useSyncExternalStore(board.subscribe, board.actions);
  const locked = useLockReason();
  return useMemo(
    () =>
      locked === null
        ? actions
        : actions.map((action) =>
            action.changesProject === true
              ? {
                  ...action,
                  disabled: true,
                  title: `${action.label}: ${locked}`,
                  items: action.items === undefined ? undefined : [],
                }
              : action,
          ),
    [actions, locked],
  );
}

/**
 * Registers the dialog `dialog` while the component is mounted (#251), with the element of
 * the latest render: `contract.openDialog(dialog.id)` opens it like a registration of place
 * `dialog`, and while it is open it follows the props the component gives it. Throws if
 * another component registers a dialog with the same id.
 */
export function useDialog(dialog: {
  readonly id: string;
  readonly title: string;
  readonly component: ReactElement;
}): void {
  const { component } = dialog;
  useDialogFor<void>({ id: dialog.id, title: dialog.title, component: () => component });
}

/**
 * Registers the dialog `dialog` while the component is mounted, like {@link useDialog}, for
 * what it is opened with: the function returned opens it for `target`, which the dialog keeps
 * until it is opened for another, e.g. the selection a popup moves (so does
 * {@link useOpenDialog} elsewhere). The component of the latest render counts. Opened by
 * `openDialog` alone, it is shown for the target it was opened with last, `undefined` before
 * the first.
 */
export function useDialogFor<T>(dialog: DialogRegistration<T>): (target: T) => void {
  const { dialogs } = useLayoutContractContext();
  const owner = useId();
  const { id, title, component } = dialog;
  // Anew on every render, so the open dialog shows the latest props.
  useLayoutEffect(() => {
    dialogs.offer(owner, id, title, component as (target: unknown) => ReactElement);
  });
  useLayoutEffect(() => () => dialogs.withdraw(owner, id), [dialogs, owner, id]);
  return useOpenDialog<T>(id);
}

/**
 * Opens the dialog `id`, which another component registers with {@link useDialogFor}, for
 * `target`, e.g. an attribute editor on the entry chosen in a panel. Throws, when called, if
 * no component registers it.
 */
export function useOpenDialog<T>(id: string): (target: T) => void {
  const { contract, dialogs } = useLayoutContractContext();
  return useCallback(
    (target: T) => {
      dialogs.aim(id, target);
      contract.openDialog(id);
    },
    [contract, dialogs, id],
  );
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
  const shown = JSON.stringify(fields.map(shownField));
  useEffect(() => {
    board.offerInfobox(
      owner,
      latest.current.map((field) =>
        liveField(field, () => latest.current.find((now) => now.id === field.id)),
      ),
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

/**
 * Offers `choice` in the status bar while the component is mounted; whatever shows the
 * status bar ({@link useStatusChoices}) keeps it up to date when label, title, value or
 * options change. The `onChoose` of the latest render counts.
 */
export function useStatusChoice(choice: StatusChoice): void {
  const { board } = useLayoutContractContext();
  const owner = useId();
  const onChoose = useRef(choice.onChoose);
  useLayoutEffect(() => {
    onChoose.current = choice.onChoose;
  });
  const { label, title, value } = choice;
  const options = JSON.stringify(choice.options);
  useEffect(() => {
    board.offerChoice(owner, {
      label,
      title,
      value,
      options: JSON.parse(options),
      onChoose: (chosen) => onChoose.current(chosen),
    });
  }, [board, owner, label, title, value, options]);
  useEffect(() => () => board.withdrawChoice(owner), [board, owner]);
}

/** The choices offered to the status bar, in the order first offered: for the status bar. */
export function useStatusChoices(): readonly StatusChoice[] {
  const { board } = useLayoutContractContext();
  return useSyncExternalStore(board.subscribe, board.choices);
}
