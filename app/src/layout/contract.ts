/**
 * The layout contract (Layout-Vertrag): how a component of the UI gets onto the screen
 * without knowing where. A component is registered with an id, a title and the place it
 * would like to be at; the shell arranges what is registered. The component is never told
 * its place. Whatever it wants of the shell goes through {@link useLayoutContract},
 * {@link useAction} and {@link useInfobox}, which work the same at every place. A dialog
 * registers itself with {@link useDialog} or {@link useDialogFor} while the component that
 * opens it is mounted, and keeps what it is opened for (#251).
 *
 * The shell of M4L (`Shell.tsx`, which replaced the fixed shell of M1) fulfils the
 * contract; M4 replaces the shell, not the contract and not the components. A shell checks the
 * registrations with {@link registrationsById} and wraps what it renders in
 * `LayoutContractProvider`. See "Layout-Vertrag" in app/README.md.
 */

import type { ReactElement } from "react";

import type { AttributePreview } from "../preview";

export { useAction, useActions, useLayoutContract, useStatus } from "./LayoutContractProvider";
export { useDialog, useDialogFor, useOpenDialog } from "./LayoutContractProvider";
export { useInfobox, useInfoboxFields } from "./LayoutContractProvider";
export { useStatusChoice, useStatusChoices } from "./LayoutContractProvider";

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
   * For a tab: the ids it may have been registered with before, if it got another one (#579, a
   * view after a merge or whose Storey got its View). A tab active or closed under one of them
   * when it is first registered with it stays so under the new id, with its component mounted;
   * another tab may have the old id from then on.
   */
  readonly formerIds?: readonly string[];
  /**
   * Shown by the shell, not by the component: as the tab, as the head of a panel or
   * dialog; in the topbar and the status bar it names the component for screen readers.
   */
  readonly title: string;
  /** Where the component would like to be. The shell decides; the component never learns. */
  readonly place: Place;
  /**
   * The component as an element with its props, e.g. `<Statusbar counters="…" />`.
   * The shell renders it as it is and adds no props.
   */
  readonly component: ReactElement;
  /**
   * For a tab: called when the user closes it with its ×, e.g. to forget what holds only
   * while the tab is open (the paper scale of a floor plan, #193); not when another tab is
   * shown.
   */
  readonly onClose?: () => void;
  /**
   * For a tab: a CSS colour that marks it beside its title, e.g. the colour of the Model Branch
   * a view on another branch shows (#385); without one the tab has no mark.
   */
  readonly accent?: string;
  /**
   * For a tab: whether it holds something unsaved that closing it discards, e.g. a Saved View
   * shown at another scale than its saved one (#581). The shell marks the tab and says so at
   * its ×.
   */
  readonly unsaved?: boolean;
  /**
   * For a panel (place `left` or `right`): the symbol of its switch in the title bar (#235);
   * without one the switch shows a plain panel symbol.
   */
  readonly icon?: ActionIcon;
  /**
   * For a panel: the tab of its side it stands in, e.g. „KI“ at the right (#235). A side
   * where a panel names a tab gets a tab strip; panels without a tab stand in the tab
   * „Panels“. Panels of the same tab stand one below the other.
   */
  readonly tab?: string;
  /**
   * For a panel: the id of the panel it is hidden and shown together with (#235), e.g. the
   * Bauteil-Liste with the KI-Chat. Hiding or showing that panel does the same to this one;
   * this one alone can still be hidden and shown.
   */
  readonly with?: string;
}

/**
 * A dialog a component registers itself with {@link useDialogFor} while it is mounted, instead
 * of a {@link Registration} of place `dialog` (#251): the component that opens it keeps it and
 * what it is opened for, not the one that gathers the registrations.
 */
export interface DialogRegistration<T> {
  /** Unique among all registrations and dialogs; `openDialog` and `closeDialog` take it. */
  readonly id: string;
  /** Shown by the shell as the head of the dialog. */
  readonly title: string;
  /** The dialog as an element with its props, for what it was opened with. */
  readonly component: (target: T) => ReactElement;
}

/**
 * What a component can do through the layout contract, wherever it is. Every method throws
 * for an id that is not registered for it: that is a mistake in the code, not something a
 * user can cause.
 */
export interface LayoutContract {
  /**
   * Opens the dialog registered as `id`, modally over everything, also one a component
   * registers itself ({@link useDialog}). At most one dialog is open: one that is already
   * open gives way to it.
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
   * Shows the panel registered as `id` (place `left` or `right`), showing its side if it is
   * hidden, and moves the focus to the first field or button in it.
   */
  showPanel(id: string): void;
  /**
   * Hides the panel registered as `id` (place `left` or `right`). It stays mounted and keeps
   * its state; a side without a shown panel takes no space. `showPanel` shows it again.
   */
  hidePanel(id: string): void;
  /**
   * Writes `text` into the field `field` of the status bar, or with `null` gives the field
   * back to what the status bar shows by itself. The last text written stays: whoever
   * writes takes it back with `null` when it no longer holds, e.g. on unmount.
   */
  setStatus(field: StatusField, text: string | null): void;
}

/**
 * The fields of the status bar: the coordinates of the pointer, the zoom of the view in
 * percent of the paper size at its paper scale (e.g. "392 %", #193), the Live-Anzeige
 * (length and angle of the wall being drawn, e.g. "3.50 m · 90.0°"), the hint text, the
 * counters (e.g. "1 Fehler · 0 Warnungen") and the values of a measurement, apart by " · "
 * (e.g. "5.00 m · 53.1° · Δx 3.00 · Δy 4.00"), each of which the status bar copies on a click.
 */
export type StatusField = "coordinates" | "zoom" | "live" | "hint" | "counters" | "measurement";

/**
 * A choice a component offers in the status bar with {@link useStatusChoice} while it is
 * mounted, e.g. the paper scale „Maßstab“ of the floor plan shown (#193). The status bar
 * shows it as a list before the zoom.
 */
export interface StatusChoice {
  /** Names it for screen readers, e.g. „Maßstab“; unique among the choices offered at once. */
  readonly label: string;
  /** The tooltip. */
  readonly title: string;
  /** The value chosen, one of `options`. */
  readonly value: string;
  /** What can be chosen, in this order: the value and how it is shown. */
  readonly options: readonly { readonly value: string; readonly label: string }[];
  /** Chooses `value`, another than the one chosen. */
  readonly onChoose: (value: string) => void;
}

/** What is written into the status bar, by field; `null` where nothing is written. */
export type Status = Readonly<Record<StatusField, string | null>>;

/**
 * A menu an action can belong to: „Projekt“ (`project`), „Bearbeiten“ (`edit`, #325),
 * „Attribute“ (`attributes`) and „Einstellungen“ (`settings`). The topbar shows them in this
 * order, see {@link MENUS}.
 */
export type Menu = "project" | "edit" | "attributes" | "settings";

/** The menus in the order they are shown, each with its label. */
export const MENUS: readonly { readonly menu: Menu; readonly label: string }[] = [
  { menu: "project", label: "Projekt" },
  { menu: "edit", label: "Bearbeiten" },
  { menu: "attributes", label: "Attribute" },
  { menu: "settings", label: "Einstellungen" },
];

/**
 * Something a component offers the user to do, with {@link useAction}, e.g. a tool to
 * switch on or a command. The shell shows the offered actions ({@link useActions}) at the
 * place {@link placeOf} gives each, from its {@link ActionGroup}, {@link Menu} and `panel`;
 * the component that offers one does not know where. How a shell shows each place is told by
 * the shell (see "Shell in M4L" in app/README.md).
 */
export interface Action {
  /** Unique among the actions offered at the same time. */
  readonly id: string;
  /** Text of the button or of the menu entry. */
  readonly label: string;
  /** The menu the action belongs to; without one it is shown on its own. */
  readonly menu?: Menu;
  /** Longer description, e.g. with the key: "Wand (W)". */
  readonly title?: string;
  /** For something that is switched on or off, like a tool: whether it is on. */
  readonly pressed?: boolean;
  /** Whether it cannot be done right now. */
  readonly disabled?: boolean;
  /**
   * Whether it changes the open project or opens a dialog that does. While a long action runs
   * (#502), e.g. the opening of a project, the shell greys it out with the reason as the title.
   */
  readonly changesProject?: boolean;
  /** What kind of action it is (see {@link ActionGroup}). Without it: `command`. */
  readonly group?: ActionGroup;
  /**
   * The key of a symbol from the shell's set ({@link ActionIcon}); the component gives no
   * graphic. Without it, the shell shows the `label`; a command in the topbar must have
   * one (#207), which a test checks.
   */
  readonly icon?: ActionIcon;
  /**
   * Makes the action the switch of the panel registered as this id (place `left` or
   * `right`, #205): it stands among the switches of the panels, which the shell makes from
   * the registrations (#235), so the shell shows no button of its own for it; `run` and
   * `pressed` count for nothing there. In a menu it is an entry like any other.
   */
  readonly panel?: string;
  /**
   * Entries the shell folds out as a list beside the button, e.g. the history of
   * Rückgängig, in this order; with an empty list the fold-out button is greyed out.
   * Without it, there is no fold-out button. Choosing an entry runs it and folds the list
   * in. (Not to be confused with {@link Action.menu}, the topbar menu the action is an
   * entry of.)
   */
  readonly items?: readonly ActionItem[];
  /**
   * The name of the list of {@link items} and of the button that folds it out, e.g.
   * „Rückgängig-Verlauf“. Without it: „‹label›-Liste“.
   */
  readonly itemsLabel?: string;
  /** Does it. */
  readonly run: () => void;
  /**
   * What a double click on its button does, after the two clicks have run it twice, e.g.
   * the Werkzeug-Voreinstellungen of a tool; nothing without.
   */
  readonly doubleRun?: () => void;
}

/** An entry of {@link Action.items}. */
export interface ActionItem {
  /** Unique among the entries of the action. */
  readonly id: string;
  /** Text of the entry. */
  readonly label: string;
  /** Does it. */
  readonly run: () => void;
}

/**
 * What kind of action an {@link Action} is: `tool` a tool to switch on, of which exactly one
 * is on; `snap` an input aid (Eingabehilfe) like snapping or the grid, which helps whatever
 * tool is on; `command` anything else, done once.
 */
export type ActionGroup = "tool" | "snap" | "command";

/**
 * Where an {@link Action} stands, see {@link placeOf}: `toolbar` the toolbar of the tools,
 * `aids` the snap palette of the input aids, `topbar` the commands in the topbar, `menu:‹menu›`
 * the entries of that {@link Menu}, `panel` the switches of the panels.
 */
export type ActionPlace = "toolbar" | "aids" | "topbar" | `menu:${Menu}` | "panel";

/**
 * The place of `action`, the one rule for every shell (#253): a tool (`group` `tool`) in the
 * toolbar and an input aid (`snap`) in the snap palette, whether they name a menu or not; a
 * command in its menu if it names one, otherwise as the switch of its panel if it is one,
 * otherwise in the topbar. Whatever shows actions takes the ones of its place, in the order
 * they were offered.
 */
export function placeOf(action: Action): ActionPlace {
  switch (action.group ?? "command") {
    case "tool":
      return "toolbar";
    case "snap":
      return "aids";
    case "command":
      if (action.menu !== undefined) {
        return `menu:${action.menu}`;
      }
      return action.panel === undefined ? "topbar" : "panel";
  }
}

/** The symbols the shell has for {@link Action.icon}. */
export type ActionIcon =
  | "select"
  | "wall"
  | "measure"
  | "snap"
  | "grid"
  | "grid-snap"
  | "special-snap"
  | "user-origin"
  | "user-origin-reset"
  | "marquee"
  | "undo"
  | "redo"
  | "commit"
  | "three-d"
  | "find-select"
  | "move-storey"
  | "adjust"
  | "split"
  | "intersection"
  | "delete"
  | "reference-side"
  | "component-list"
  | "ai-chat"
  | "history"
  | "ai-rounds"
  | "panel"
  // A view to full screen and back to the splitscreen (Merge, #378).
  | "full-screen"
  | "split-screen"
  | "layers"
  | "git"
  | "validation"
  | "surface-catalog"
  // A plus and a minus on either side of a stroke (panel Änderungen, #386).
  | "changes"
  | "straight"
  | "arc-tangential"
  | "arc-three-points"
  | "arc-centre-radius"
  // The Konstruktionsmethoden of the wall in the infobox (#273).
  | "single-wall"
  | "polywall"
  | "rectangle"
  | "rotated-rectangle"
  // The Edit Actions of the Pet Palette (#271).
  | "corner"
  | "split-wall"
  | "move"
  | "rotate"
  | "mirror"
  | "raise"
  | "offset"
  | "multiply"
  | "curve"
  | "move-along"
  | "rehost"
  // An opening beside its wall, brought in (In Wand einpassen, #347).
  | "fit-to-wall"
  | "flip-hinge"
  | "flip-swing"
  // The tool *Decke* and its method Polygon (#303).
  | "slab"
  | "polygon"
  // The method Kreis of the tool *Decke* (#304).
  | "circle"
  // The Pet Palette at a point and an edge of a slab (#309).
  | "vertex-insert"
  | "vertex-delete"
  // The method Zauberstab of the tool *Decke* (#317).
  | "magic-wand"
  // The Pet Palette at a slab: add a polygon to its outline, take one from it (#310).
  | "polygon-add"
  | "polygon-subtract"
  // „Alle Kanten versetzen“ at an edge of a slab (#311).
  | "offset-all"
  // The Edit Action „Gefälle“ of a slab (#314).
  | "slope"
  // „Kantenwinkel setzen“ at an edge of a slab (#313).
  | "edge-angle"
  // The Edit Action „Teilungslinie“ of a slab (#315).
  | "slope-divider"
  // The tool *Fenster* and the anchor points of its infobox (#331).
  | "window"
  | "window-corner"
  | "anchor-left"
  | "anchor-center"
  | "anchor-right"
  // The tool *Tür* (#335).
  | "door"
  // The values of a type at the field and „Als Typ speichern“ (#345).
  | "take-into-type"
  | "reset-to-type"
  | "save-as-type"
  // The head of the history in the panel Git (#376): Aktualisieren and Neuer Branch.
  | "refresh"
  | "new-branch"
  // Fetch and Push in the same head (#405).
  | "fetch"
  | "push"
  // Pull in the same head (#406).
  | "pull"
  // The panel *Kommentare* (#383).
  | "comments"
  // The panel *Notizblock* and its button *Neue Notiz* (#384).
  | "notes"
  | "new-note"
  // The button *Neues Issue* of the panel *Issues* (#412).
  | "new-issue"
  | "compare"
  | "changed-violet"
  // The hover of a commit in the history (#425): „ID kopieren“ and „Auf GitHub öffnen“.
  | "copy"
  | "open-external"
  // The Auswahlmethode in the topbar (#430): a dashed rectangle across a component (berührt), a
  // solid one around it (vollständig enthalten).
  | "selection-touched"
  | "selection-contained"
  // Closing a notice, e.g. the band after a Pull in which own objects moved up (#463).
  | "close"
  | "ai-directives"
  | "edit"
  | "all-projects"
  | "this-project"
  // „In Block aufnehmen“ and „Aus Block lösen“ (#642).
  | "take-into-block"
  | "release-from-block"
  | "promote-detail"
  | "demote-detail"
  | "select-host"
  // The panel *Navigator* and its button *Saved View anlegen…* (#580).
  | "navigator"
  | "new-saved-view"
  // „Saved View speichern“ and „Saved View zurücksetzen“ (#581).
  | "save"
  | "reset"
  // „Ausschnitt übernehmen“ and „Ganzen Grundriss zeigen“ of a Saved View (#584).
  | "take-region"
  | "whole-plan"
  // The tool Treppe (#609).
  | "stair";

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

/**
 * A field a component offers the infobox with {@link useInfobox}, like the info box of
 * ArchiCAD: a parameter of the active tool or of the selected component, changeable without
 * a dialog. A new kind of field is a further member of this union, with its handling in
 * `infoboxKinds.ts` and its view in the infobox of the shell.
 */
export type InfoboxField =
  | InfoboxLengthField
  | InfoboxCycleField
  | InfoboxChoiceField
  | InfoboxLinksField
  | InfoboxTextField;

/**
 * How a length is shown and typed, in the units of the project: the component that offers
 * the field knows them, the shell does not.
 */
export interface LengthFormat {
  /** The symbol of the unit shown after the field, e.g. „cm“. */
  readonly symbol: string;
  /** `metres` as the field shows it, without the symbol, e.g. „24.0“. */
  readonly text: (metres: number) => string;
  /** The length typed as `text`, in metres; `null` if it is no number. */
  readonly parse: (text: string) => number | null;
}

/**
 * A length, shown and typed as `format` says. Enter or leaving the field commits what was
 * typed, rounded to millimetres, to `onCommit` if it is a number greater than 0 (any number
 * with `signed`, what `allows` says if given) and another than `value`; anything else marks the
 * field and commits nothing. Escape drops what was typed. A field with `readOnly` only shows `value`.
 */
export interface InfoboxLengthField {
  readonly kind: "length";
  /** Unique among the fields offered at the same time. */
  readonly id: string;
  /** Name of the field, e.g. „Dicke“. */
  readonly label: string;
  /** The value of the project, in metres. */
  readonly value: number;
  readonly format: LengthFormat;
  /** Whether it cannot be changed here; `note` then says why, e.g. „Dicke aus dem Aufbau“. */
  readonly readOnly?: boolean;
  readonly note?: string;
  /** Whether it has its value from the type of a window or door (#648): marked; `note` names it. */
  readonly inherited?: boolean;
  /** Whether it takes 0 and less as well, e.g. „Versatz“ to the Storey. */
  readonly signed?: boolean;
  /** Which lengths it takes, in metres, instead of `signed`: the bounds of its parameter (#652). */
  readonly allows?: (metres: number) => boolean;
  /** For a value that overrides the type of a window or door (#345): marked, see {@link InfoboxOverride}. */
  readonly override?: InfoboxOverride;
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
  /** Switches to the next value; until the promise settles, the button sends nothing more. */
  readonly onNext: () => void | Promise<void>;
  /** Whether it cannot be switched here, e.g. in a view on another Model Branch (#385). */
  readonly readOnly?: boolean;
}

/** One of `options` to choose, e.g. the Assembly of a wall. */
export interface InfoboxChoiceField {
  readonly kind: "choice";
  /** Unique among the fields offered at the same time. */
  readonly id: string;
  /** Name of the field, e.g. „Aufbau“. */
  readonly label: string;
  /** The value of the project, one of `options` (or none of them, then nothing is chosen). */
  readonly value: string;
  /**
   * What can be chosen, in this order: the value and how it is shown. With a `preview` (also
   * `null` for none) the field is a choice with preview (`PreviewSelect`, #186), like the same
   * field of the settings dialog. When every option has an `icon`, the field is a group of
   * symbol buttons, the name of the option its accessible name and tooltip (#273).
   */
  readonly options: readonly {
    readonly value: string;
    readonly label: string;
    readonly preview?: AttributePreview | null;
    readonly icon?: ActionIcon;
  }[];
  /**
   * Changes the value to `value`, another than the value of the project. The field shows
   * `value` until the promise settles and sends nothing more, then the value of the project.
   */
  readonly onChoose: (value: string) => void | Promise<void>;
  /**
   * Whether it cannot be changed here, it only shows `value`; `note` then says why, e.g.
   * „Aktive Ebene der Arbeitsumgebung“.
   */
  readonly readOnly?: boolean;
  readonly note?: string;
  /** Whether it has its value from the type of a window or door (#648): marked; `note` names it. */
  readonly inherited?: boolean;
  /** For a value that overrides the type of a window or door (#345): marked, see {@link InfoboxOverride}. */
  readonly override?: InfoboxOverride;
}

/**
 * Links that each lead elsewhere, e.g. the issues that mention the selected component (#413):
 * a group named `label` with a button per link, in this order. A `faded` link is shown faded,
 * its `note` (e.g. „geschlossen“) in its name and tooltip. A click hands its `key` to `onOpen`.
 */
export interface InfoboxLinksField {
  readonly kind: "links";
  /** Unique among the fields offered at the same time. */
  readonly id: string;
  /** Name of the field, e.g. „Issues“. */
  readonly label: string;
  readonly links: readonly InfoboxLink[];
  /** Whether the infobox breaks into rows while it shows the field, instead of scrolling (#648). */
  readonly wraps?: boolean;
  readonly onOpen: (key: string) => void;
}

/**
 * A text the infobox only shows, e.g. the ID a component had before (#461): the label and the
 * `value`, which cannot be changed; `note` is the tooltip.
 */
export interface InfoboxTextField {
  readonly kind: "text";
  /** Unique among the fields offered at the same time. */
  readonly id: string;
  /** Name of the field, e.g. „Früher“. */
  readonly label: string;
  readonly value: string;
  readonly note?: string;
}

/** A link of an {@link InfoboxLinksField}. */
export interface InfoboxLink {
  /** Unique in its field; what `onOpen` gets. */
  readonly key: string;
  /** What it shows, e.g. „#13 Wand zu dünn“. */
  readonly text: string;
  readonly faded?: boolean;
  readonly note?: string;
}

/**
 * A value of a field that overrides the type of a window or door (#345): the field stands in a
 * group named „<label>: überschrieben“ with the buttons „In Typ übernehmen“ and „Auf Typ
 * zurücksetzen“ beside it; until the promise of one settles, neither sends anything more.
 */
export interface InfoboxOverride {
  readonly onTakeIntoType: () => void | Promise<void>;
  readonly onResetToType: () => void | Promise<void>;
}
