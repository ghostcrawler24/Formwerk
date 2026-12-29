/**
 * The Tool Registry: the fixed list of the tools of a view ({@link TOOLS}), each a
 * {@link ToolDescription} whose `use` gives its {@link ToolInstance} for a render. The tool
 * hook (`useTools`) holds which tool is on, calls `use` of every tool in the order of the
 * list on every render (the list never changes, so the rules of hooks hold) and hands the
 * pointer, the clicks, the drags and Escape to the instance of the tool on; it never asks
 * which tool that is by name. A new tool is a file with its description and an entry here.
 */

import type {
  ErrorMessage,
  ParameterSetting,
  Result,
  SceneMesh,
  SceneOpening,
  SceneSlab,
  SceneWall,
} from "../backend/BackendClient";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import type { KeyCombination } from "../shortcuts/useShortcuts";
import type { PreviewShape, ViewportDrag, ViewportHotspot, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import type { Eyedropper, EyedropperAction } from "./Eyedropper";
import type { InputAids } from "./InputAids";
import { MARQUEE_TOOL } from "./Marquee";
import { MEASURE_TOOL, type MeasureOver } from "./MeasureTool";
import type { PointerField } from "./PointerField";
import { SELECTION_TOOL } from "./SelectionTool";
import { SLAB_TOOL } from "./SlabTool";
import type { SelectableScene, Selection } from "./Selection";
import { WALL_TOOL, type WallTool, type WallSegment } from "./WallTool";
import { WINDOW_TOOL } from "./WindowTool";
import { DOOR_TOOL } from "./DoorTool";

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
  MEASURE_TOOL,
  MARQUEE_TOOL,
] as const;

/** The ID of a tool of {@link TOOLS}, e.g. `"wall"`. */
export type ToolId = (typeof TOOLS)[number]["id"];

/** The tool on at the start, to which Escape goes back: the first of {@link TOOLS}. */
export const DEFAULT_TOOL: ToolId = TOOLS[0].id;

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
  /**
   * Whether it draws components. While a long action runs (#502), it cannot be switched on, and
   * the one on takes no clicks and keys; what it has begun goes on afterwards.
   */
  readonly changesProject?: boolean;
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
  /** Its fields of the infobox while it is on, before those of the selection. */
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
   * The Werkzeug-Voreinstellungen of the next component the tool draws: the infobox shows
   * their fields instead of those of the selection while the tool is on, Strg+T without a
   * selection and a double click on its action open them, and the Pipette takes values into
   * them. Only „Wand“ has them in M3.
   */
  readonly presets?: ToolPresets;
  /**
   * The Werkzeug-Voreinstellungen of a tool of a component other than the wall, by the name
   * of its tool: *Decke* (#305), *Fenster* (#331). Strg+T without a selection and a double
   * click on its action open them, and the Pipette of that kind takes values into them. Apart
   * from {@link ToolInstance.presets}, which the infobox of the wall and the Pipette of walls
   * hang on.
   */
  readonly componentPresets?: ComponentToolPresets;
  /**
   * Takes a length in metres measured by a tool laid over it (see
   * {@link ToolDescription.liesOver}); `null` or missing while it takes none.
   */
  readonly takeLength?: ((metres: number) => void) | null;
}

/** The Werkzeug-Voreinstellungen of a tool (see {@link ToolInstance.presets}). */
export interface ToolPresets
  extends Pick<WallTool, "presets" | "savePresets" | "method" | "chooseMethod" | "activeLayer"> {
  /** Opens the dialog „Werkzeug-Voreinstellungen“ for them. */
  readonly open: () => void;
}

/**
 * The Werkzeug-Voreinstellungen of the tool of a component other than the wall (see
 * {@link ToolInstance.componentPresets}).
 */
export interface ComponentToolPresets {
  /** The tool whose presets they are, as `toolPresets` names it, e.g. `slab` or `window`. */
  readonly tool: string;
  /** The presets as saved, `null` until loaded. */
  readonly parameters: readonly ParameterSetting[] | null;
  /** Saves `settings` into the presets and loads them anew (no change to the project). */
  readonly savePresets: (settings: ParameterSetting[]) => Promise<Result<null, ErrorMessage>>;
  /** Opens the dialog „Werkzeug-Voreinstellungen“ for them. */
  readonly open: () => void;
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
  /**
   * What the view shows of it: the display meshes, the walls, the slabs (#307) and the
   * windows and doors (#331).
   */
  readonly scene: Omit<SelectableScene, "openings"> & {
    readonly meshes: readonly SceneMesh[];
    readonly walls: readonly SceneWall[];
    readonly slabs?: readonly SceneSlab[] | null;
    readonly openings?: readonly SceneOpening[] | null;
  };
  /** The input aids (Eingabehilfen) with the track of the view, for the drawing aid. */
  readonly aids: InputAids;
  /** Takes the answer of the backend to a change, the end of a tool, which clears the track. */
  readonly handleChange: ChangeHandler;
  /** The selection of the view. */
  readonly selection: Selection;
  /** Whether the tool is on, also beneath one laid over it. */
  readonly on: boolean;
  /** Whether the tool is on and nothing lies over it: it takes the clicks and keys. */
  readonly active: boolean;
  /** Whether „Benutzerursprung setzen“ takes the clicks now, before every tool. */
  readonly settingOrigin: boolean;
  /** The tool this one lies over, while it does (see {@link ToolDescription.liesOver}). */
  readonly beneath: MeasureOver | null;
  /** The Edit Actions of the selection. */
  readonly edits: ToolEdits;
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
