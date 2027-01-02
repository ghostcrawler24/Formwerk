/**
 * The Edit Actions: the actions on the selection of „Auswahl“ (Verschieben, Drehen, Ecke
 * verschieben, Löschen, …), sub-tools of every tool that edits the selection (see
 * `ToolDescription.editsSelection`). Each is an {@link EditActionDescription} in its own
 * file, with an entry in the fixed list {@link EDIT_ACTIONS}; its `use` gives its
 * {@link EditActionInstance} for a render. From the list come the Pet Palette on each kind of
 * hotspot ({@link petPaletteActions}), the entries of the context menu
 * ({@link contextMenuActions}), the keys, the tables of „Multiplizieren“
 * ({@link MULTIPLY_ACTIONS}) and what Escape cancels; {@link useEditActions} is the frame
 * around them for the tool hook: when one may start and how the one on is cancelled. A new
 * Edit Action is a file with its description and an entry here.
 */

import { useEffect, useState } from "react";

import type {
  ProjectState,
  ProjectStorey,
  SceneOpening,
  SceneSlab,
  SceneStair,
  SceneWall,
} from "../backend/BackendClient";
import { useBackendActivity } from "../backend/BackendContext";
import { CHANGE_PENDING } from "../backend/BackendGuard";
import type { ActionIcon } from "../layout/contract";
import { useShortcuts, type KeyCombination, type Shortcuts } from "../shortcuts/useShortcuts";
import type { ViewportHotspot, ViewportPointer } from "../viewport";
import { ADJUST_ACTION } from "./AdjustAction";
import { refused, type ChangeHandler } from "./Changes";
import { RELEASE_FROM_BLOCK_ACTION, TAKE_INTO_BLOCK_ACTION } from "./BlockMoveActions";
import {
  componentOf,
  isOpeningKind,
  isUndrawnKind,
  type DetailKind,
  type DrawnKind,
  type UndrawnKind,
} from "./ComponentKinds";
import type { DetailComponents, NestableComponents } from "./ComponentListSource";
import type { ContextMenuItem } from "./ContextMenu";
import { CORNER_ACTION } from "./CornerAction";
import { INTERSECTION_ACTION } from "./CornerJoin";
import { CURVE_ACTION } from "./CurveAction";
import { DELETE_ACTION } from "./Deletion";
import {
  DEMOTE_DETAIL_ACTION,
  PROMOTE_DETAIL_ACTION,
  SELECT_HOST_ACTION,
} from "./DetailActions";
import { EDGE_ANGLE_ACTION } from "./EdgeAngleAction";
import { EDGE_CURVE_ACTION, EDGE_OFFSET_ACTION, EDGE_OFFSET_ALL_ACTION } from "./EdgeActions";
import { useHostPick } from "./HostPick";
import type { HotspotKind } from "./HotspotActions";
import type { InputAids } from "./InputAids";
import { MIRROR_ACTION } from "./MirrorAction";
import { MOVE_ACTION } from "./MoveAction";
import { MOVE_ALONG_ACTION } from "./MoveAlongAction";
import { MULTIPLY_OPENING_ACTION } from "./MultiplyOpeningAction";
import { MULTIPLY_ACTION } from "./MultiplyAction";
import type { MultiplyAction, MultiplyActionChoice, StartRow } from "./Multiplying";
import { OFFSET_ACTION } from "./OffsetAction";
import { FLIP_HINGE_ACTION, FLIP_SWING_ACTION } from "./FlipOpeningActions";
import { REHOST_ACTION } from "./RehostAction";
import { SAVE_AS_TYPE_ACTION } from "./SaveAsTypeAction";
import type { PetPaletteEntry } from "./PetPalette";
import { RAISE_ACTION } from "./RaiseAction";
import { REFERENCE_SIDE_ACTION } from "./ReferenceSide";
import { ROTATE_ACTION } from "./RotateAction";
import { useSelectionOfHosts, withoutHostedDetails } from "./SelectedDetails";
import type { Selection } from "./Selection";
import { SLOPE_ACTION } from "./SlopeAction";
import {
  SLOPE_DIVIDER_ACTION,
  SLOPE_DIVIDER_DELETE_ACTION,
  SLOPE_DIVIDER_MOVE_ACTION,
  SLOPE_DIVIDER_TURN_ACTION,
} from "./SlopeDividerActions";
import { SLOPE_DELETE_ACTION } from "./SlopeDeleteAction";
import { SLOPE_MOVE_ACTION } from "./SlopeMoveAction";
import { SLOPE_TURN_ACTION } from "./SlopeTurnAction";
import { FIT_ACTION } from "./FitAction";
import { SPLIT_ACTION } from "./SplitAction";
import { SPLIT_LINE_ACTION } from "./SplitLineAction";
import {
  STAIR_POINT_DELETE_ACTION,
  STAIR_POINT_INSERT_ACTION,
  STAIR_POINT_MOVE_ACTION,
  STAIR_WIDTH_ACTION,
} from "./StairActions";
import { STOREY_MOVE_ACTION } from "./StoreyMoveDialog";
import type { EditAction, ToolEdits } from "./ToolRegistry";
import { POLYGON_ADD_ACTION, POLYGON_SUBTRACT_ACTION } from "./SlabPolygonActions";
import { VERTEX_DELETE_ACTION, VERTEX_INSERT_ACTION, VERTEX_MOVE_ACTION } from "./VertexActions";

/** Why an action of a tool is refused on a selection with a component no tool draws. */
const WITHOUT_TOOL = "Nicht möglich mit einem Bauteil ohne Zeichenwerkzeug in der Auswahl.";

/** No slabs, the same list on every render. */
const NO_SLABS: readonly SceneSlab[] = [];

/** No openings, the same list on every render. */
const NO_OPENINGS: readonly SceneOpening[] = [];

/** No stairs, the same list on every render. */
const NO_STAIRS: readonly SceneStair[] = [];

/**
 * The Edit Actions in their order, which is the order of the Pet Palette on each kind of
 * hotspot (the first on a kind is the one a click there starts at once) and of the context
 * menu; their actions among the commands of the topbar keep their own order
 * ({@link EditActionDescription.topbarOrder}).
 */
export const EDIT_ACTIONS: readonly EditActionDescription[] = [
  CORNER_ACTION,
  SPLIT_ACTION,
  MOVE_ACTION,
  ROTATE_ACTION,
  MIRROR_ACTION,
  RAISE_ACTION,
  OFFSET_ACTION,
  MULTIPLY_ACTION,
  SPLIT_LINE_ACTION,
  CURVE_ACTION,
  ADJUST_ACTION,
  DELETE_ACTION,
  REFERENCE_SIDE_ACTION,
  INTERSECTION_ACTION,
  STOREY_MOVE_ACTION,
  VERTEX_MOVE_ACTION,
  VERTEX_DELETE_ACTION,
  VERTEX_INSERT_ACTION,
  POLYGON_ADD_ACTION,
  POLYGON_SUBTRACT_ACTION,
  EDGE_OFFSET_ACTION,
  EDGE_OFFSET_ALL_ACTION,
  EDGE_CURVE_ACTION,
  EDGE_ANGLE_ACTION,
  // #315: before „Gefälle“, which stays the last at the body of a slab.
  SLOPE_DIVIDER_ACTION,
  SLOPE_ACTION,
  SLOPE_MOVE_ACTION,
  SLOPE_TURN_ACTION,
  SLOPE_DELETE_ACTION,
  SLOPE_DIVIDER_MOVE_ACTION,
  SLOPE_DIVIDER_TURN_ACTION,
  SLOPE_DIVIDER_DELETE_ACTION,
  // #337: on a selection of windows and doors only; the others are for walls.
  MOVE_ALONG_ACTION,
  // #339: likewise on a selection of windows and doors only.
  MULTIPLY_OPENING_ACTION,
  // #338
  REHOST_ACTION,
  // #342: likewise on a selection of windows and doors only; the swing only of doors.
  FLIP_HINGE_ACTION,
  FLIP_SWING_ACTION,
  // #347: last among the actions of openings.
  FIT_ACTION,
  // #345: a new type of the values of a window or door.
  SAVE_AS_TYPE_ACTION,
  // #642: of Freiformen and Objekte, which no tool draws.
  TAKE_INTO_BLOCK_ACTION,
  RELEASE_FROM_BLOCK_ACTION,
  // #610: at the Walking Line and the edges of a stair.
  STAIR_POINT_MOVE_ACTION,
  STAIR_POINT_DELETE_ACTION,
  STAIR_POINT_INSERT_ACTION,
  STAIR_WIDTH_ACTION,
  // #647: of a window or door, and of its promoted detail.
  PROMOTE_DETAIL_ACTION,
  DEMOTE_DETAIL_ACTION,
  SELECT_HOST_ACTION,
];

/**
 * An Edit Action of the list: its name and key as the Pet Palette shows them, the kinds of
 * hotspot it starts at, why it is refused for a selection, whether it lays out a row of
 * „Multiplizieren“ and stands in the context menu, and `use`, a hook that gives its
 * {@link EditActionInstance} with `context` for every render.
 */
export interface EditActionDescription {
  readonly id: string;
  /** Its name in the Pet Palette and the context menu, e.g. „Verschieben“. */
  readonly name: string;
  /**
   * Its symbol from the shell's set, which is all the Pet Palette shows of it (#271); its
   * action in the topbar, if it has one, takes the same.
   */
  readonly icon: ActionIcon;
  /**
   * The key that starts it, while it may start (see {@link EditActionContext.startable}),
   * with a selection it does not refuse, e.g. `"Ctrl+E"`; the Pet Palette shows it. `null`
   * without one.
   */
  readonly shortcut: KeyCombination | null;
  /**
   * The Component Kinds it works on. One for windows and doors only (#337) the Pet Palette offers
   * on a selection of openings alone, and only if it is for each of them (#342), e.g.
   * „Aufschlag wechseln“ for doors; there it offers nothing else. Beside other components the
   * others stay, refused with their {@link refusal} where they do not fit. One for kinds no tool
   * draws (#642) is offered at the body and in the context menu of every selection with such a
   * component, and works on those of it, whatever else is selected.
   */
  readonly kinds: readonly (DrawnKind | UndrawnKind | DetailKind)[];
  /**
   * Whether it also works on a component no tool draws, e.g. a Freiform (`freeform`): the
   * kernel makes its change to every kind, without an axis or an outline in plan. On such
   * components alone the Pet Palette at the body offers these actions and nothing else, whatever
   * their {@link hotspots}, and a click starts none of them.
   */
  readonly withoutTool?: boolean;
  /** The kinds of hotspot of a selected component whose Pet Palette offers it. */
  readonly hotspots: readonly HotspotKind[];
  /**
   * Why it is not possible on `selection` among `walls`, e.g. „Nur eine Wand auf einmal lässt
   * sich versetzen.“, and at `place`, the hotspot of the Pet Palette with the slabs of the
   * view (missing from a key or the context menu); `null` or missing if it is.
   */
  readonly refusal?: (
    selection: ReadonlySet<string>,
    walls: readonly SceneWall[],
    place?: RefusalPlace,
  ) => string | null;
  /** The action of „Multiplizieren“ whose row it lays out (see {@link EditActionInstance.multiply}). */
  readonly multiply?: MultiplyAction;
  /** Whether the context menu of the selection offers it, greyed out where it is refused. */
  readonly contextMenu?: boolean;
  /**
   * Where its own action, which its `use` offers among the commands of the topbar, stands
   * there among those of the other Edit Actions, the lowest first; missing without one.
   */
  readonly topbarOrder?: number;
  readonly use: (context: EditActionContext) => EditActionInstance;
}

/**
 * Where the Pet Palette asks an Edit Action whether it is possible (#309): the hotspot it opened
 * at and the slabs of the view, e.g. for the number of points of the ring at a point.
 */
export interface RefusalPlace {
  readonly hotspot: ViewportHotspot;
  readonly slabs: readonly SceneSlab[];
  /** The windows and doors of the view (#337), which decide what the Pet Palette offers. */
  readonly openings?: readonly SceneOpening[];
  /** The Freiformen and Objekte of the project (#642), which decide likewise. */
  readonly nestable?: NestableComponents;
  /** The stairs of the view (#609), which decide it as well. */
  readonly stairs?: readonly SceneStair[];
  /** The openings of the project and their promoted details (#647), likewise. */
  readonly details?: DetailComponents;
}

/** A click on a hotspot of the selection, from which an Edit Action starts. */
export interface HotspotClick {
  readonly pointer: ViewportPointer;
  readonly hotspot: ViewportHotspot;
}

/**
 * An Edit Action for one render, from {@link EditActionDescription.use}: what the tools show
 * of it while it is on ({@link EditAction}), how it starts and how it lays out a row.
 */
export interface EditActionInstance extends EditAction {
  /**
   * Starts it: from a click on a hotspot of the selection (the Pet Palette), or `null` from
   * its key, its entry in the context menu or another place. An action done at once, e.g.
   * „Löschen“, does it here. `false` if it did not start, e.g. with nothing of the selection
   * in the Markierungsbereich.
   */
  readonly start: (from: HotspotClick | null) => void | false;
  /** The row of „Multiplizieren“ of its action (see {@link EditActionDescription.multiply}). */
  readonly multiply?: StartRow;
}

/** What an Edit Action gets for its {@link EditActionDescription.use}. */
export interface EditActionContext {
  /** The selection of the view. */
  readonly selection: Selection;
  /** The walls of the Storey of the view, which the points snap to. */
  readonly walls: readonly SceneWall[];
  /**
   * The slabs of the Storey of the view (#309), e.g. whose points the Pet Palette edits and
   * whose slope arrows (#314) it moves.
   */
  readonly slabs?: readonly SceneSlab[];
  /** The windows and doors of the Storey of the view (#337), e.g. which of the selection move along. */
  readonly openings?: readonly SceneOpening[];
  /** The Freiformen and Objekte of the project (#642), of which no scene has a part. */
  readonly nestable?: NestableComponents;
  /** The stairs of the Storey of the view (#609). */
  readonly stairs?: readonly SceneStair[];
  /** The openings of the project and their promoted details (#647). */
  readonly details?: DetailComponents;
  /** The input aids (Eingabehilfen) with the track of the view, for the drawing aid. */
  readonly aids: InputAids;
  /** Takes the answer of the backend to its change, the end of a tool, which clears the track. */
  readonly handleChange: ChangeHandler;
  /** Takes the answer of the backend to a command done at once, e.g. „Löschen“; the track stays. */
  readonly handleCommand: ChangeHandler;
  /**
   * Whether it may start now from its key or its action: under a tool that edits the
   * selection, without „Benutzerursprung setzen“.
   */
  readonly startable: boolean;
  /**
   * What of the selection „Verschieben“ takes, also along the wall and into another wall: what
   * lies in the Markierungsbereich, `null` for nothing of it (see `useMarqueeSubjects`).
   */
  readonly subjects: () => string[] | null;
  /** Cancels the Edit Action on and closes the Pet Palette, before this one starts. */
  readonly before: () => void;
  /** Starts the row of „Multiplizieren“ in the Edit Action of its action. */
  readonly startRow: StartRow;
  /** The actions of the dialog „Multiplizieren“, {@link MULTIPLY_ACTIONS}. */
  readonly multiplyActions: readonly MultiplyActionChoice[];
  /** The Storeys of the project, e.g. for the popup „Auf Geschoss“. */
  readonly storeys: readonly ProjectStorey[];
  /**
   * Takes the project state of a dialog it opens, e.g. „Auf Geschoss“, which shows the
   * messages of the core itself.
   */
  readonly onChanged: (state: ProjectState) => void;
}

/** An Edit Action of the list offered for a selection, and why it is refused (`null` if not). */
export interface OfferedEditAction {
  readonly action: EditActionDescription;
  readonly reason: string | null;
}

/** `actions` offered for `selection` among `walls`, at `place` if given. */
function offered(
  actions: readonly EditActionDescription[],
  selection: ReadonlySet<string>,
  walls: readonly SceneWall[],
  place?: RefusalPlace,
  mixed: string | null = null,
): readonly OfferedEditAction[] {
  return actions.map((action) => ({
    action,
    reason: mixed ?? action.refusal?.(selection, walls, place) ?? null,
  }));
}

/**
 * How many of `selection` no tool draws, i.e. are none of `walls` and of the slabs, openings and
 * stairs at `place`; none where `place` is not given and so the slabs are not known.
 */
function withoutTool(
  selection: ReadonlySet<string>,
  walls: readonly SceneWall[],
  place: RefusalPlace | undefined,
): "none" | "some" | "all" {
  if (place === undefined) {
    return "none";
  }
  const scene = { walls, slabs: place.slabs, openings: place.openings, stairs: place.stairs };
  const count = [...selection].filter((id) => componentOf(scene, id) === null).length;
  return count === 0 ? "none" : count === selection.size ? "all" : "some";
}

/** The kinds of the openings in `selection` at `place`, and whether it holds `only` them. */
function selectedOpenings(
  selection: ReadonlySet<string>,
  place: RefusalPlace | undefined,
): { readonly kinds: ReadonlySet<DrawnKind>; readonly only: boolean } {
  const kindOf = new Map(
    (place?.openings ?? [])
      .filter(({ entityId }) => selection.has(entityId))
      .map(({ entityId, kind }) => [entityId, kind]),
  );
  return {
    kinds: new Set(kindOf.values()),
    only: selection.size > 0 && kindOf.size === selection.size,
  };
}

/** Whether `selection` holds stairs of `place` and nothing else. */
function onlyStairs(selection: ReadonlySet<string>, place: RefusalPlace | undefined): boolean {
  const stairs = new Set((place?.stairs ?? []).map(({ entityId }) => entityId));
  return selection.size > 0 && [...selection].every((id) => stairs.has(id));
}

/** Whether `action` is for windows or doors only. */
function isForOpenings(action: EditActionDescription): boolean {
  return action.kinds.every(isOpeningKind);
}

/** Whether `action` is only for kinds no tool draws (#642), promoted details among them (#647). */
function isForUndrawn(action: EditActionDescription): boolean {
  return (
    action.kinds.length > 0 && action.kinds.every((kind) => kind === "part" || isUndrawnKind(kind))
  );
}

/**
 * Those of `actions` only for kinds no tool draws, of which `selection` has a component at
 * `place`; they work on these alone, so nothing else of the selection refuses them.
 */
function forUndrawn(
  actions: readonly EditActionDescription[],
  selection: ReadonlySet<string>,
  walls: readonly SceneWall[],
  place: RefusalPlace | undefined,
): readonly OfferedEditAction[] {
  const kinds = [...selection].flatMap((id): (UndrawnKind | DetailKind)[] => {
    const kind =
      place?.details?.parts.has(id) === true ? "part" : place?.nestable?.get(id)?.kind;
    return kind === undefined ? [] : [kind];
  });
  return offered(
    actions.filter(
      (action) => isForUndrawn(action) && kinds.some((kind) => action.kinds.includes(kind)),
    ),
    selection,
    walls,
    place,
  );
}

/** Whether `action` is for components of each of `kinds`. */
function isForAll(action: EditActionDescription, kinds: ReadonlySet<DrawnKind>): boolean {
  return [...kinds].every((kind) => action.kinds.includes(kind));
}

/**
 * What the Pet Palette offers on a hotspot of the kind `kind` of `selection` among `walls`:
 * the Edit Actions of `actions` (default {@link EDIT_ACTIONS}) that start there, in their
 * order, the one a click there starts at once first; refused as at `place`, the hotspot with
 * the slabs of the view, if given. A promoted detail selected with its host (see
 * {@link withoutHostedDetails}) refuses nothing: only the actions for details look at it.
 */
export function petPaletteActions(
  kind: HotspotKind,
  selected: ReadonlySet<string>,
  walls: readonly SceneWall[],
  actions: readonly EditActionDescription[] = EDIT_ACTIONS,
  place?: RefusalPlace,
): readonly OfferedEditAction[] {
  const own = kind === "body" ? forUndrawn(actions, selected, walls, place) : [];
  const selection = withoutHostedDetails(selected, place?.details, place?.openings);
  const others = actions.filter((action) => !isForUndrawn(action));
  const undrawn = withoutTool(selection, walls, place);
  if (undrawn === "all") {
    return [
      ...offered(
        others.filter((action) => kind === "body" && action.withoutTool === true),
        selection,
        walls,
        place,
      ),
      ...own,
    ];
  }
  const openings = selectedOpenings(selection, place);
  const stairs = onlyStairs(selection, place);
  const drawn = offered(
    others.filter(
      (action) =>
        action.hotspots.includes(kind) &&
        // On stairs alone nothing of the walls and slabs, e.g. „Versetzen“ (#609).
        (!stairs || action.kinds.includes("stair")) &&
        (openings.only ? isForAll(action, openings.kinds) : !isForOpenings(action)),
    ),
    selection,
    walls,
    place,
    // A selection of walls and others: the actions of the walls stay, but refused.
    !openings.only && openings.kinds.size > 0
      ? "Nicht möglich mit Fenstern und Türen in der Auswahl."
      : undrawn === "some"
        ? WITHOUT_TOOL
        : null,
  );
  return [...drawn, ...own];
}

/**
 * What the context menu offers for `selection` among `walls`, before its other entries: the
 * Edit Actions of `actions` (default {@link EDIT_ACTIONS}) with
 * {@link EditActionDescription.contextMenu}, in their order; a promoted detail selected with its
 * host counts as in {@link petPaletteActions}.
 */
export function contextMenuActions(
  selected: ReadonlySet<string>,
  walls: readonly SceneWall[],
  actions: readonly EditActionDescription[] = EDIT_ACTIONS,
  place?: RefusalPlace,
): readonly OfferedEditAction[] {
  const selection = withoutHostedDetails(selected, place?.details, place?.openings);
  // The actions for openings (#347) are offered on a selection of openings only.
  const openings = selectedOpenings(selection, place);
  const undrawn = withoutTool(selection, walls, place) === "all";
  const inMenu = actions.filter((action) => action.contextMenu === true);
  return [
    ...offered(
      inMenu.filter(
        (action) =>
          !isForUndrawn(action) &&
          (!undrawn || action.withoutTool === true) &&
          (!isForOpenings(action) || (openings.only && isForAll(action, openings.kinds))),
      ),
      selection,
      walls,
      place,
    ),
    ...forUndrawn(inMenu, selected, walls, place),
  ];
}

/**
 * The actions of the dialog „Multiplizieren“ with their labels, in its order: the Edit Actions
 * that multiply (see {@link EditActionDescription.multiply}), with their names. They reach
 * the dialog through {@link EditActionContext.multiplyActions}, so that it does not import
 * this list, which imports „Multiplizieren“ and with it the dialog.
 */
export const MULTIPLY_ACTIONS: readonly MultiplyActionChoice[] = EDIT_ACTIONS.flatMap((action) =>
  action.multiply === undefined ? [] : [{ value: action.multiply, label: action.name }],
);

/**
 * The order in which {@link useEditActions} calls the `use` of each: that of
 * {@link EDIT_ACTIONS}, but those with an action in the topbar last, by
 * {@link EditActionDescription.topbarOrder}, since actions stand in the order first offered.
 * It never changes, so the rules of hooks hold.
 */
const USE_ORDER: readonly EditActionDescription[] = [...EDIT_ACTIONS].sort(
  (first, second) => (first.topbarOrder ?? 0) - (second.topbarOrder ?? 0),
);

/**
 * The Pet Palette open: the click on the hotspot that opened it, and which of the actions
 * there is on, `null` for none.
 */
interface OpenPalette {
  readonly click: HotspotClick;
  readonly active: number | null;
}

/** What the frame of the Edit Actions gives the tool hook. */
export interface EditActions {
  /** The Edit Actions as the tools see them. */
  readonly edits: ToolEdits;
  /**
   * The entries of the Pet Palette while it is open, beside the click on a hotspot of the
   * selection that opened it; `null` while it is closed.
   */
  readonly petPalette: readonly PetPaletteEntry[] | null;
  /** Closes the Pet Palette, e.g. with every Escape; the Edit Action on goes on. */
  readonly closePetPalette: () => void;
  /** The Edit Actions of the context menu for the selection (see {@link contextMenuActions}). */
  readonly contextMenu: readonly ContextMenuItem[];
  /** Starts `action` without a click, e.g. „Bezugsseite“ from the infobox. */
  readonly run: (action: EditActionDescription) => void;
}

/** The hotspots named by a number in the scene shown. */
const BY_NUMBER: ReadonlySet<HotspotKind> = new Set<HotspotKind>([
  "vertex",
  "edge",
  "slopeArrow",
  "slopeDivider",
  "walkingLinePoint",
  "walkingLine",
]);

/**
 * The frame of the Edit Actions of {@link EDIT_ACTIONS} on `selection` of a view: it calls
 * the `use` of every one on every render, in a fixed order (see {@link USE_ORDER}); at most
 * one is on, and its clicks are its points.
 *
 * When one starts: a click on a hotspot of the selection (see {@link ToolEdits.startAt})
 * starts the first there, unless it is refused or the component is one no tool draws (see
 * {@link EditActionDescription.withoutTool}), and opens the Pet Palette beside it with
 * all there (see {@link petPaletteActions}); choosing another there cancels the one on and
 * starts it from the same click. Its key starts one while `startable` with a selection it
 * does not refuse, after cancelling the one on; so does its entry in the context menu (see
 * {@link contextMenuActions}), greyed out where it is refused. On a component no tool draws the
 * key says why it starts nothing. How they are cancelled:
 * {@link ToolEdits.cancel} cancels every one and closes the Pet Palette, which closes as
 * well with the next click in the plan and the end of the action on. A row of
 * „Multiplizieren“ starts in the Edit Action of its action (see
 * {@link EditActionDescription.multiply}).
 *
 * `handleChange`, `handleCommand`, the walls, the slabs, the input aids, the Storeys and
 * `onChanged` go to every one in its {@link EditActionContext}; the Pet Palette asks each with
 * its hotspot and the slabs whether it is possible there (see {@link RefusalPlace}). Of a promoted
 * detail selected with its host only the actions for details know (see {@link useSelectionOfHosts}).
 */
export function useEditActions({
  selection,
  walls,
  slabs = NO_SLABS,
  openings = NO_OPENINGS,
  nestable,
  stairs = NO_STAIRS,
  details,
  aids,
  handleChange,
  handleCommand,
  startable,
  subjects,
  storeys,
  onChanged,
}: Omit<EditActionContext, "before" | "startRow" | "multiplyActions">): EditActions {
  const activity = useBackendActivity();
  const hostPick = useHostPick();
  const ofHosts = useSelectionOfHosts(selection, details, openings);
  const [palette, setPalette] = useState<OpenPalette | null>(null);

  /**
   * Whether no Edit Action starts now, which `handleCommand` says: while a long action runs
   * (#502), and at a `hotspot` named by its number in the scene shown (a point, an edge, a slope)
   * while a change is on its way, as the number may mean another part afterwards.
   */
  const refusedNow = (hotspot?: ViewportHotspot) =>
    refused(
      activity.refusal() ??
        (hotspot !== undefined && BY_NUMBER.has(hotspot.kind) && activity.changePending()
          ? CHANGE_PENDING
          : null),
      handleCommand,
    );

  // The instances in the order of the list, whatever the order of the calls.
  const instances: EditActionInstance[] = new Array(EDIT_ACTIONS.length);
  const context: EditActionContext = {
    selection,
    walls,
    slabs,
    openings,
    nestable,
    stairs,
    details,
    aids,
    handleChange,
    handleCommand,
    startable,
    subjects,
    before: () => {
      hostPick.cancel();
      cancel();
    },
    startRow: (multiplication, entityIds, from) =>
      instances[
        EDIT_ACTIONS.findIndex((action) => action.multiply === multiplication.action)
      ]?.multiply?.(multiplication, entityIds, from),
    multiplyActions: MULTIPLY_ACTIONS,
    storeys,
    onChanged,
  };
  for (const action of USE_ORDER) {
    instances[EDIT_ACTIONS.indexOf(action)] = action.use(
      isForUndrawn(action) ? context : { ...context, selection: ofHosts },
    );
  }
  const instanceOf = (action: EditActionDescription) => instances[EDIT_ACTIONS.indexOf(action)];

  const editing = instances.find((instance) => instance.active);
  // The palette goes with the end of the action on, e.g. with Enter in the Eingabefeld.
  const editingOn = editing !== undefined;
  useEffect(() => {
    if (!editingOn) {
      setPalette(null);
    }
  }, [editingOn]);

  /** Cancels a begun Edit Action, the Pet Palette left open. Whether one was on. */
  const cancelAll = () => instances.map((instance) => instance.cancel()).includes(true);

  /** Cancels a begun Edit Action, and closes the Pet Palette. Whether one was on. */
  const cancel = () => {
    setPalette(null);
    return cancelAll();
  };

  /** Starts `action` without a click, after cancelling the one on. */
  const startAlone = (action: EditActionDescription) => {
    hostPick.cancel();
    cancel();
    instanceOf(action).start(null);
  };

  // What the keys start transforms the selection, which the kernel refuses for a component
  // without an axis or an outline.
  const body: RefusalPlace = {
    hotspot: { kind: "body", entityId: "" },
    slabs,
    openings,
    nestable,
    stairs,
    details,
  };
  const transformable = withoutTool(ofHosts.ids, walls, body) === "none";
  const keys: Shortcuts = Object.fromEntries(
    EDIT_ACTIONS.flatMap((action) =>
      action.shortcut === null
        ? []
        : [
            [
              action.shortcut,
              () => {
                if (!startable || ofHosts.ids.size === 0) {
                  return;
                }
                if (!transformable && action.withoutTool !== true) {
                  refused(WITHOUT_TOOL, handleCommand);
                } else if (
                  (action.refusal?.(ofHosts.ids, walls) ?? null) === null &&
                  !refusedNow()
                ) {
                  startAlone(action);
                }
              },
            ],
          ],
    ),
  );
  useShortcuts(keys);

  /**
   * The entries of the open Pet Palette: the actions on its hotspot, from the click that
   * opened it; choosing one cancels the one on and starts it from that click.
   */
  const petPalette =
    palette === null
      ? null
      : petPaletteActions(palette.click.hotspot.kind, selection.ids, walls, EDIT_ACTIONS, {
          hotspot: palette.click.hotspot,
          slabs,
          openings,
          nestable,
          stairs,
          details,
        }).map(
          ({ action, reason }, index): PetPaletteEntry => ({
            name: action.name,
            icon: action.icon,
            shortcut: action.shortcut,
            possible: reason === null,
            reason,
            active: index === palette.active,
            choose: () => {
              if (
                reason !== null ||
                index === palette.active ||
                refusedNow(palette.click.hotspot)
              ) {
                return;
              }
              hostPick.cancel();
              cancelAll();
              // An action done at once, like „Schnittpunkt“, closes the palette on starting.
              setPalette({ ...palette, active: index });
              if (instanceOf(action).start(palette.click) === false) {
                setPalette({ ...palette, active: null });
              }
            },
          }),
        );

  const edits: ToolEdits = {
    editing,
    onPointer: (pointer) => {
      // A click of the action on would send its change: it waits, with what it has begun.
      if (pointer.kind === "click" && editingOn && refusedNow()) {
        return;
      }
      // The next click closes the Pet Palette; it opens anew if that click starts an action.
      if (pointer.kind === "click") {
        setPalette(null);
      }
      for (const instance of instances) {
        instance.onPointer(pointer);
      }
    },
    cancel,
    startAt: (pointer, hotspot) => {
      if (refusedNow(hotspot)) {
        return;
      }
      const click = { pointer, hotspot };
      const [first] = petPaletteActions(hotspot.kind, selection.ids, walls, EDIT_ACTIONS, {
        hotspot,
        slabs,
        openings,
        nestable,
        stairs,
        details,
      });
      const started =
        first !== undefined &&
        first.reason === null &&
        first.action.hotspots.includes(hotspot.kind) &&
        instanceOf(first.action).start(click) !== false;
      setPalette({ click, active: started ? 0 : null });
    },
  };

  return {
    edits,
    petPalette,
    closePetPalette: () => setPalette(null),
    contextMenu: contextMenuActions(selection.ids, walls, EDIT_ACTIONS, body).map(({ action, reason }) => ({
      id: action.id,
      label: action.name,
      disabled: reason !== null,
      reason,
      run: () => {
        if (!refusedNow()) {
          startAlone(action);
        }
      },
    })),
    run: (action) => {
      if (!refusedNow()) {
        instanceOf(action).start(null);
      }
    },
  };
}
