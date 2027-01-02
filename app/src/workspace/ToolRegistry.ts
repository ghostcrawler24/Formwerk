/**
 * The Tool Registry: the fixed list of the tools of a view ({@link TOOLS}), each a
 * {@link ToolDescription} whose `use` gives its {@link ToolInstance} for a render. The tool
 * hook (`useTools`) holds which tool is on, calls `use` of every tool in the order of the
 * list on every render (the list never changes, so the rules of hooks hold) and hands the
 * pointer, the clicks, the drags and Escape to the instance of the tool on; it never asks
 * which tool that is by name. A new tool is a file with its description and an entry here.
 */

import type {
  ProjectStorey,
  SceneMesh,
  SceneOpening,
  SceneSlab,
  SceneStair,
  SceneWall,
} from "../backend/BackendClient";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import type { KeyCombination } from "../shortcuts/useShortcuts";
import type { PreviewShape, ViewportDrag, ViewportHotspot, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import type { DrawnKind } from "./ComponentKinds";
import type { DetailComponents } from "./ComponentListSource";
import type { Eyedropper, EyedropperAction } from "./Eyedropper";
import type { InputAids } from "./InputAids";
import { MARQUEE_TOOL } from "./Marquee";
import { MEASURE_TOOL, type MeasureOver } from "./MeasureTool";
import type { PointerField } from "./PointerField";
import { SELECTION_TOOL } from "./SelectionTool";
import { SLAB_TOOL } from "./SlabTool";
import type { SelectableScene, Selection } from "./Selection";
import type { ToolMethod } from "./ToolMethod";
import type { ToolPresets } from "./ToolPresets";
import { WALL_TOOL, type WallSegment } from "./WallTool";
import { WINDOW_TOOL } from "./WindowTool";
import { DOOR_TOOL } from "./DoorTool";
import { STAIR_TOOL } from "./StairTool";

/**
 * The tools of a view in the order of the toolbar; exactly one is on, the first at the start
 * („Auswahl“), and Escape goes back to it.
 */
export const TOOLS = [
  SELECTION_TOOL,
  WALL_TOOL,
  SLAB_TOOL,
  WINDOW_TOOL,
  DOOR_TOOL,
  STAIR_TOOL,
  MEASURE_TOOL,
  MARQUEE_TOOL,
] as const;

/** The ID of a tool of {@link TOOLS}, e.g. `"wall"`. */
export type ToolId = (typeof TOOLS)[number]["id"];

/** The tool on at the start, to which Escape goes back: the first of {@link TOOLS}. */
export const DEFAULT_TOOL: ToolId = TOOLS[0].id;

/**
 * The tool that draws components of the Component Kind `kind`, as the core names it (e.g. the
 * `objectType` of the Bauteil-Liste); `undefined` for a kind no tool draws, e.g. the Freiform
 * (`freeform`), which therefore has no settings, no Pipette and no Spritze.
 */
export function toolOfKind(kind: string): DrawingTool | undefined {
  return DRAWING_TOOLS.find((tool) => tool.draws.kind === kind);
}

/** A tool that draws components. */
export type DrawingTool = ToolDescription & { readonly draws: DrawnComponent };

/** Those of {@link TOOLS} that draw components, in their order. */
export const DRAWING_TOOLS: readonly DrawingTool[] = (TOOLS as readonly ToolDescription[]).filter(
  (tool): tool is DrawingTool => tool.draws !== undefined,
);

/** What a tool says of the components it draws, without being on or rendered. */
export interface DrawnComponent {
  /** Their Component Kind, which also names the presets and the parameter list of the tool. */
  readonly kind: DrawnKind;
  /** The page of the tool, a file in `Documentation/zeichenwerkzeuge/`, e.g. `wand.md`. */
  readonly page: string;
  /** Its article and name, as messages name one like the kernel, e.g. „Die Wand“. */
  readonly named: string;
  /**
   * The kinds whose fields of the selected component the infobox leaves out while the tool is
   * on, since it shows the same ones for the next component; missing for none.
   */
  readonly hidesInfoboxOf?: readonly DrawnKind[];
  /**
   * What the settings dialog shows of a single one besides its parameter list, read from its
   * scene: the angles of its edges (#322), or where it reaches beyond its wall (ADR 0018).
   */
  readonly settingsExtra?: "edgeAngles" | "protrusions";
}

/**
 * A tool of the Tool Registry: its ID, its action in the toolbar (name, symbol and title),
 * its key, and `use`, a hook that gives its {@link ToolInstance} with `context` for every
 * render, on or not.
 */
export interface ToolDescription {
  readonly id: string;
  /** The action that switches it on, in the toolbar (`group: "tool"`). */
  readonly action: {
    readonly id: string;
    readonly label: string;
    readonly title: string;
    readonly icon: ActionIcon;
  };
  /** The key that switches it on; `null` without one. */
  readonly shortcut: KeyCombination | null;
  /**
   * The components it draws; missing for a tool that draws none, e.g. „Messen“. One that draws
   * changes the project: while a long action runs (#502), it cannot be switched on, and the one on
   * takes no clicks and keys; what it has begun goes on afterwards.
   */
  readonly draws?: DrawnComponent;
  /**
   * The tools whose {@link shortcut} lays it over them instead of switching them off, e.g.
   * „Messen“ over „Wand“ with M (#164): the one beneath keeps its state, its palette and its
   * Live-Anzeige, but takes no clicks and keys until the one over it goes back (Escape, its
   * key or action, or the key or action of the one beneath). It lies only over tools before it
   * in {@link TOOLS}.
   */
  readonly liesOver?: readonly string[];
  /**
   * Whether the clicks under it work on the selection: the Edit Actions of the selection
   * (see `EditActions.ts`) start only under it, and a right click opens the context menu.
   */
  readonly editsSelection?: boolean;
  readonly use: (context: ToolContext) => ToolInstance;
}

/**
 * What every Edit Action on the selection that a click on a hotspot or a key starts gives the
 * tools while it is on (see `EditActions.ts`): its preview, hint, Live-Anzeige and Eingabefeld
 * am Zeiger are those of the tools, and its clicks are its points.
 */
export interface EditAction {
  readonly active: boolean;
  readonly preview: readonly PreviewShape[];
  readonly hint: string | null;
  /** The Live-Anzeige; `null` or missing without one. */
  readonly live?: string | null;
  /** The Eingabefeld am Zeiger; `null` or missing without one. */
  readonly field?: PointerField | null;
  readonly onPointer: (pointer: ViewportPointer) => void;
  readonly cancel: () => boolean;
}

/**
 * A tool for one render, from {@link ToolDescription.use}: the contract of the Edit Actions
 * ({@link EditAction}, `active` as {@link ToolContext.active}), and what the tool shows besides
 * (infobox, palette, the pointer), the clicks, drags and Escape it takes while it is on.
 */
export interface ToolInstance extends EditAction {
  /**
   * Its methods: while the tool is on, also beneath one laid over it, the infobox shows them as
   * the field „Methode“, first of all fields. Missing for a tool that draws no component.
   */
  readonly method?: ToolMethod;
  /** Its fields of the infobox while it is on, after „Methode“ and before those of the selection. */
  readonly infobox: readonly InfoboxField[];
  /** The palette „Segment“ of a Polywand being drawn (#202); `null` or missing without one. */
  readonly palette?: SegmentChoice | null;
  /** The Pipette or Spritze a click would use now, which the pointer shows (#199). */
  readonly pointerTool: EyedropperAction | null;
  /** IDs to show highlighted besides the selection, e.g. the walls „Messen“ measures. */
  readonly highlighted?: ReadonlySet<string>;
  /** A click on the component `entityId`, `null` beside every one, with the hotspots there. */
  readonly onPick?: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /** A double click on the component `entityId`, `null` beside every one. */
  readonly onDoublePick?: (entityId: string | null) => void;
  readonly onDrag?: (drag: ViewportDrag) => void;
  /**
   * The components under the pointer, the topmost first, on each change; every tool hears
   * them, on or not.
   */
  readonly onHover?: (entityIds: readonly string[]) => void;
  /**
   * Takes back one step of what the tool has begun, the kept points of the track
   * ({@link ToolContext.clearTrack}) where they come in its order. Whether it did something;
   * if not, Escape goes back to {@link DEFAULT_TOOL}.
   */
  readonly escape: () => boolean;
  /** What switching the tool on does first, e.g. „Wand“ clears the selection. */
  readonly start?: () => void;
  /**
   * The Werkzeug-Voreinstellungen of the next component the tool draws (see `useToolPresets`):
   * Strg+T without a selection and a double click on its action open them, and the Pipette on a
   * component of that tool takes its values into them. Missing for a tool that draws none.
   */
  readonly presets?: ToolPresets;
  /**
   * Takes a length in metres measured by a tool laid over it (see
   * {@link ToolDescription.liesOver}); `null` or missing while it takes none.
   */
  readonly takeLength?: ((metres: number) => void) | null;
}

/** The Segmentart of the next piece of a Polywand, and how to choose another (#202). */
export interface SegmentChoice {
  readonly chosen: WallSegment;
  readonly choose: (segment: WallSegment) => void;
}

/** What a tool gets for its {@link ToolDescription.use}. */
export interface ToolContext {
  /** The Storey of the view. */
  readonly storeyId: string;
  /** The Saved View it is, if one, whose Layers say whether a new wall is seen (#593). */
  readonly savedViewId: string | null;
  /** Its elevation in metres; missing for a Storey the project does not list. */
  readonly elevation?: number;
  /** The Storeys of the project, e.g. for the one a stair leads to (#609). */
  readonly storeys: readonly ProjectStorey[];
  /**
   * What the view shows of it: the display meshes, the walls, the slabs (#307), the
   * windows and doors (#331) and the stairs (#609).
   */
  readonly scene: Omit<SelectableScene, "openings"> & {
    readonly meshes: readonly SceneMesh[];
    readonly walls: readonly SceneWall[];
    readonly slabs?: readonly SceneSlab[] | null;
    readonly openings?: readonly SceneOpening[] | null;
    readonly stairs?: readonly SceneStair[] | null;
  };
  /** The input aids (Eingabehilfen) with the track of the view, for the drawing aid. */
  readonly aids: InputAids;
  /** Takes the answer of the backend to a change, the end of a tool, which clears the track. */
  readonly handleChange: ChangeHandler;
  /** The selection of the view. */
  readonly selection: Selection;
  /** Whether the tool is on, also beneath one laid over it and while a long action locks it. */
  readonly on: boolean;
  /**
   * Whether the tool is on, nothing lies over it and no long action locks it (#502, see
   * {@link ToolDescription.draws}): it takes the clicks and keys.
   */
  readonly active: boolean;
  /** Whether „Benutzerursprung setzen“ takes the clicks now, before every tool. */
  readonly settingOrigin: boolean;
  /** The tool this one lies over, while it does (see {@link ToolDescription.liesOver}). */
  readonly beneath: MeasureOver | null;
  /** The Edit Actions of the selection. */
  readonly edits: ToolEdits;
  /** The openings of the project and their promoted details (#647). */
  readonly details?: DetailComponents;
  /** Pipette and Spritze of the view, for a click without a running action. */
  readonly eyedropper: Eyedropper;
  /** The component under the pointer, as the last move reported it; `null` beside every one. */
  readonly hovered: string | null;
  /** Clears the kept points of the track. Whether there were any. */
  readonly clearTrack: () => boolean;
  /** Opens the settings dialog for the components `entityIds`. */
  readonly openSettings: (entityIds: readonly string[]) => void;
}

/** The Edit Actions of the selection as the tools see them (see `useTools`). */
export interface ToolEdits {
  /** The one on; at most one is. */
  readonly editing: EditAction | undefined;
  /** Hands them the pointer; a click closes the Pet Palette. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels the one on and closes the Pet Palette. Whether one was on. */
  readonly cancel: () => boolean;
  /**
   * A click on `hotspot` of the selection: starts the first action there that is possible
   * and opens the Pet Palette beside it.
   */
  readonly startAt: (pointer: ViewportPointer, hotspot: ViewportHotspot) => void;
}
