/**
 * The layout contract (Layout-Vertrag): how a component of the UI gets onto the screen
 * without knowing where. A component is registered with an id, a title and the place it
 * would like to be at; the shell arranges what is registered. The component is never told
 * its place. Whatever it wants of the shell goes through {@link useLayoutContract},
 * {@link useAction} and {@link useInfobox}, which work the same at every place.
 *
 * The shell of M4L (`Shell.tsx`, which replaced the fixed shell of M1) fulfils the
 * contract; M4 replaces the shell, not the contract and not the components. A shell checks the
 * registrations with {@link registrationsById} and wraps what it renders in
 * `LayoutContractProvider`. See "Layout-Vertrag" in app/README.md.
 */

import type { ReactElement } from "react";

export {
  useAction,
  useActions,
  useInfobox,
  useInfoboxFields,
  useLayoutContract,
  useStatus,
} from "./LayoutContractProvider";

/**
 * The places of the layout: the bar at the top, the panels on the left and on the right,
 * the middle with tabs, the status bar at the bottom, and `dialog` for a modal dialog over
 * everything.
 */
export type Place = "topbar" | "left" | "center" | "right" | "statusbar" | "dialog";

/** A component registered with the layout. */
export interface Registration {
  /** Unique among all registrations; dialogs and tabs are opened by it. */
  readonly id: string;
  /**
   * Shown by the shell, not by the component: as the tab, as the head of a panel or
   * dialog; in the topbar and the status bar it names the component for screen readers.
   */
  readonly title: string;
  /** Where the component would like to be. The shell decides; the component never learns. */
  readonly place: Place;
  /**
   * The component as an element with its props, e.g. `<Topbar projectName="Musterhaus" … />`.
   * The shell renders it as it is and adds no props.
   */
  readonly component: ReactElement;
}

/**
 * What a component can do through the layout contract, wherever it is. Every method throws
 * for an id that is not registered for it: that is a mistake in the code, not something a
 * user can cause.
 */
export interface LayoutContract {
  /**
   * Opens the dialog registered as `id`, modally over everything. At most one dialog is
   * open: one that is already open gives way to it.
   */
  openDialog(id: string): void;
  /** Closes the dialog registered as `id` if it is open; otherwise nothing happens. */
  closeDialog(id: string): void;
  /**
   * Shows the tab registered as `id` (place `center`), opening it again if it was closed,
   * and makes it the active one.
   */
  openTab(id: string): void;
  /**
   * Writes `text` into the field `field` of the status bar, or with `null` gives the field
   * back to what the status bar shows by itself. The last text written stays: whoever
   * writes takes it back with `null` when it no longer holds, e.g. on unmount.
   */
  setStatus(field: StatusField, text: string | null): void;
}

/**
 * The fields of the status bar: the coordinates of the pointer, the scale of the view
 * (e.g. "1:76"), the hint text, and the counters (e.g. "1 Fehler · 0 Warnungen").
 */
export type StatusField = "coordinates" | "scale" | "hint" | "counters";

/** What is written into the status bar, by field; `null` where nothing is written. */
export type Status = Readonly<Record<StatusField, string | null>>;

/**
 * Something a component offers the user to do, with {@link useAction}, e.g. a tool to
 * switch on or a command. A registered component shows the offered actions with
 * {@link useActions} (in M1 the topbar, as buttons); the component that offers one does
 * not know where.
 */
export interface Action {
  /** Unique among the actions offered at the same time. */
  readonly id: string;
  /** Text of the button. */
  readonly label: string;
  /** Longer description, e.g. with the key: "Wand (W)". */
  readonly title?: string;
  /** For something that is switched on or off, like a tool: whether it is on. */
  readonly pressed?: boolean;
  /** Whether it cannot be done right now. */
  readonly disabled?: boolean;
  /**
   * `tool` for a tool to switch on (in M4L the shell shows it in the toolbar left of the
   * middle), `command` for anything else (in the topbar). Without it: `command`.
   */
  readonly group?: ActionGroup;
  /**
   * The key of a symbol from the shell's set ({@link ActionIcon}); the component gives no
   * graphic. Without it, the shell shows the `label`.
   */
  readonly icon?: ActionIcon;
  /**
   * Entries the shell folds out as a list beside the button, e.g. the history of
   * Rückgängig, in this order; with an empty list the fold-out button is greyed out.
   * Without it, there is no fold-out button. Choosing an entry runs it and folds the list
   * in.
   */
  readonly menu?: readonly ActionMenuItem[];
  /** Does it. */
  readonly run: () => void;
}

/** An entry of {@link Action.menu}. */
export interface ActionMenuItem {
  /** Unique within the menu. */
  readonly id: string;
  /** Text of the entry. */
  readonly label: string;
  /** Does it. */
  readonly run: () => void;
}

/** Where an {@link Action} belongs: a tool to switch on, or a command. */
export type ActionGroup = "tool" | "command";

/** The symbols the shell has for {@link Action.icon}. */
export type ActionIcon = "select" | "wall";

/**
 * A field a component offers the infobox with {@link useInfobox}: the most important
 * parameters of the selected component, changeable without a dialog. The shell of M4L shows
 * the infobox in the topbar.
 */
export type InfoboxField = InfoboxLengthField | InfoboxCycleField;

/**
 * A length in metres, shown with three decimals and typed with a point or a comma. Enter or
 * leaving the field commits a number greater than 0, rounded to millimetres, to `onCommit`;
 * anything else marks the field and commits nothing. Escape drops what was typed.
 */
export interface InfoboxLengthField {
  readonly kind: "length";
  /** Unique among the fields offered at the same time. */
  readonly id: string;
  /** Name of the field, e.g. „Dicke“. */
  readonly label: string;
  /** The value of the project, in metres. */
  readonly value: number;
  /**
   * Changes the value to `metres`. The field keeps showing what was typed until the promise
   * settles, then the value of the project.
   */
  readonly onCommit: (metres: number) => void | Promise<void>;
}

/** A value with a button that switches it to the next one, e.g. the Reference Side. */
export interface InfoboxCycleField {
  readonly kind: "cycle";
  /** Unique among the fields offered at the same time. */
  readonly id: string;
  /** Name of the field, e.g. „Bezugsseite“. */
  readonly label: string;
  /** The value of the project as shown, e.g. „Mitte“. */
  readonly value: string;
  /** Switches to the next value. */
  readonly onNext: () => void;
}

/**
 * The registrations by id. Throws if two have the same id: every shell checks its
 * registrations with this.
 */
export function registrationsById(
  registrations: readonly Registration[],
): ReadonlyMap<string, Registration> {
  const byId = new Map<string, Registration>();
  for (const registration of registrations) {
    if (byId.has(registration.id)) {
      throw new Error(`Layout contract: the id "${registration.id}" is registered twice`);
    }
    byId.set(registration.id, registration);
  }
  return byId;
}
