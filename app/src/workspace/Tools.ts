import { useEffect, useMemo, useRef, useState } from "react";

import type { SceneMesh, SceneWall } from "../backend/BackendClient";
import { useAction, useInfobox, useLayoutContract } from "../layout/contract";
import { useShortcuts, type Shortcuts } from "../shortcuts/useShortcuts";
import type {
  PreviewShape,
  ProjectPoint,
  ViewportDrag,
  ViewportHotspot,
  ViewportPointer,
} from "../viewport";
import { adjustRefusal, useAdjustMode } from "./AdjustMode";
import type { ChangeHandler } from "./Changes";
import type { ContextMenuItem } from "./ContextMenu";
import { useContextPick } from "./ContextPick";
import { useCornerMode } from "./CornerMode";
import { useCurveMode } from "./CurveMode";
import { drawingAid, snapRadiusAt, snapsToPoints } from "./DrawingAid";
import { intersectionRefusal, useIntersectionAction } from "./CornerJoin";
import { useDeleteAction } from "./Deletion";
import { type EyedropperAction, useEyedropper } from "./Eyedropper";
import {
  offeredActions,
  startHotspotAction,
  type HotspotActions,
} from "./HotspotActions";
import type { InputAids } from "./InputAids";
import { useLayerEntries } from "./LayerEntries";
import { touchedBy, useMarquee } from "./Marquee";
import { useMoveMode } from "./MoveMode";
import { useMultiplyCommand, type MultiplyTarget } from "./MultiplyDialog";
import type { StartRow } from "./Multiplying";
import { useOffsetMode } from "./OffsetMode";
import type { PetPaletteEntry } from "./PetPalette";
import { OBJECT_SETTINGS_DIALOG, type SettingsTarget } from "./ObjectSettingsDialog";
import { useReferenceSideAction } from "./ReferenceSide";
import { useMirrorMode } from "./MirrorMode";
import { useRaiseMode } from "./RaiseMode";
import { useRotateMode } from "./RotateMode";
import { useSelectSame } from "./SelectSame";
import { SELECTION_METHOD, useSelection, type SelectableScene, type Selection } from "./Selection";
import { useSessionSetting } from "./SessionSettings";
import { useStoreyMoveAction, type StoreyMoveTarget } from "./StoreyMoveDialog";
import { useSplitLineMode } from "./SplitLineMode";
import { useSplitMode } from "./SplitMode";
import {
  DEFAULT_TOOL,
  TOOLS,
  type EditMode,
  type SegmentChoice,
  type ToolDescription,
  type ToolEdits,
  type ToolId,
  type ToolInstance,
} from "./ToolRegistry";
import type { PointerField } from "./PointerField";
import { EMPTY_TRACK, keptAt, trackElapsed, trackMoved, wallUnder, type TrackState } from "./Track";
import { useUserOriginMode } from "./UserOriginMode";
import { useWallInfobox } from "./WallInfobox";

export type { SegmentChoice } from "./ToolRegistry";

/** The tools of the Tool Registry, each with what it may say of itself. */
const REGISTRY: readonly ToolDescription[] = TOOLS;

/** The place of the tool `id` in {@link TOOLS}. */
function indexOf(id: ToolId): number {
  return REGISTRY.findIndex((description) => description.id === id);
}

/**
 * The Pet Palette open: the click on the hotspot that opened it, and which of the actions
 * there is on, `null` for none.
 */
interface OpenPalette {
  readonly pointer: ViewportPointer;
  readonly hotspot: ViewportHotspot;
  readonly active: number | null;
}

/** What the tools give the view: what to show besides the scene, and where the pointer goes. */
export interface Tools {
  /** The IDs to show highlighted: the selection, and the walls „Messen“ measures. */
  readonly highlighted: ReadonlySet<string>;
  /** The selection, e.g. for the panel *Suchen & Auswählen* (see `SelectionTarget.ts`). */
  readonly selection: Selection;
  /**
   * Those of `entityIds` that touch the Markierungsbereich, all without one: what Strg+A,
   * *Suchen & Auswählen* and „Alle gleichen auswählen“ may select.
   */
  readonly within: (entityIds: readonly string[]) => readonly string[];
  /**
   * The preview of the tool that is on: the axis of the wall being drawn, the segments and
   * the grey area of „Messen“, the area being drawn with „Markierungsbereich“, or with „Auswahl“
   * the rectangle being dragged, the line and outlines of a move, the walls with the new
   * end of a corner move or the two halves of a wall being split.
   */
  readonly preview: readonly PreviewShape[];
  /**
   * The Eingabefeld am Zeiger of the wall being drawn, of a move or of a corner move, if open
   * (see `useWallTool`, {@link useMoveMode}, {@link useCornerMode}), or the tracker of
   * „Messen“ while it measures (see `useMeasureTool`).
   */
  readonly pointerField: PointerField | null;
  /**
   * The entries of the Pet Palette while it is open, beside the click on a hotspot of the
   * selection that opened it; `null` while it is closed.
   */
  readonly petPalette: readonly PetPaletteEntry[] | null;
  /**
   * The palette „Segment“ while a Polywand is being drawn, from its first point on (#202):
   * the Segmentart of the next piece and how to choose another; `null` otherwise.
   */
  readonly segmentPalette: SegmentChoice | null;
  /**
   * The Pipette or Spritze a click would use now, which the pointer shows (#199); `null`
   * if none.
   */
  readonly pointerTool: EyedropperAction | null;
  /** Hands the tools the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /**
   * Hands the tools the ID of a clicked component, `null` beside every one, the click and
   * the hotspots under the pointer.
   */
  readonly onPick: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /** Hands the tools the IDs of the components under the pointer, on each change. */
  readonly onHover: (entityIds: readonly string[]) => void;
  /** Hands the tools a drag of the viewport. */
  readonly onDrag: (drag: ViewportDrag) => void;
  /** Hands the tools the ID of a double-clicked component, `null` beside every one. */
  readonly onDoublePick: (entityId: string | null) => void;
  /**
   * Hands the tools a right click, like {@link onPick}. Whether the context menu opens,
   * with {@link contextMenu} for the selection.
   */
  readonly onContextPick: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => boolean;
  /**
   * The entries of the context menu: „Löschen“, „Bezugsseite“, „Schnittpunkt“,
   * „Eigenschaften“, „Alle gleichen auswählen“ and the Layer entries (see
   * {@link useContextPick}).
   */
  readonly contextMenu: readonly ContextMenuItem[];
}

/**
 * The tools of the floor plan of the Storey `storeyId`, which shows `scene`: the tool model
 * and the selection, outside the viewport, so that another view (the 3D view of M3) can
 * take them over. The tools are those of the Tool Registry ({@link TOOLS}); exactly one is
 * on, {@link DEFAULT_TOOL} („Auswahl“) at the start. This hook holds which one, calls the
 * `use` of every tool in the order of the list on every render, and hands the pointer, the
 * clicks, the double clicks, the drags and Escape to the instance of the tool on; preview,
 * hint, Live-Anzeige, Eingabefeld am Zeiger, palette, infobox and pointer are those of that
 * instance. It never asks which tool is on by name. The answers of the backend to their
 * changes go to `handleChange`.
 *
 * While the calling component is mounted, the tools offer themselves as their actions (once
 * more on one goes back to „Auswahl“, a double click opens its Werkzeug-Voreinstellungen if it
 * has some) and listen to their keys (see {@link useShortcuts}), e.g. Q „Auswahl“, W „Wand“,
 * M „Messen“. The key of a tool that lies over the tool on (see
 * {@link ToolDescription.liesOver}) lays it over that one instead, e.g. M with „Wand“ on
 * (#164): Escape, its key and action and those of the tool beneath go back to it. Choosing a
 * tool, „Auswahl“ included, cancels a begun Edit Action and „Benutzerursprung setzen“; another
 * tool drops what the one on has begun, and starts itself (see {@link ToolInstance.start}).
 *
 * The Edit Actions of the selection (the modes, a mode of „Auswahl“ each, see
 * {@link EditMode}) start only under a tool that edits the selection
 * ({@link ToolDescription.editsSelection}), from a click on a hotspot of the selection (see
 * {@link HotspotActions}): on the body, any long edge included, the mode „Verschieben“ from
 * that click, whose next click is the target point (see {@link useMoveMode}); on an end point
 * of a wall's axis the mode „Ecke verschieben“, whose next click is the new end (see
 * {@link useCornerMode}); on the reference line of a wall between its ends a new point there,
 * whose next click is its new place, which splits the wall (see {@link useSplitMode}). Beside
 * that click the Pet Palette opens with all actions on the hotspot (see
 * {@link Tools.petPalette}), on the reference line also „Kante krümmen“ (see
 * {@link useCurveMode}); choosing another there cancels the one on and starts it from the
 * same click, its reference point, e.g. „Versetzen“ on the body of one wall (see
 * {@link useOffsetMode}). It closes with the next click in the plan, the end of the action,
 * every Escape and every cancel of the action.
 *
 * With „Auswahl“ on and a selection, Strg+E starts the mode „Drehen“ (see
 * {@link useRotateMode}), whose clicks are the centre, the start and the target direction;
 * the Pet Palette offers it on the body, with the click there as the centre. It is a mode
 * of „Auswahl“ like the others: Escape, Rückgängig and choosing a tool cancel it. Strg+M
 * starts „Spiegeln“ the same way (see {@link useMirrorMode}), whose two clicks are the axis;
 * from the Pet Palette on the body the click there is its first point. Strg while moving,
 * rotating or mirroring makes a copy instead, Strg+Alt one per click until Escape („Kopie
 * mit Strg“, see `Copying.ts`); the copies are selected afterwards.
 *
 * The Pet Palette on the body offers „Erhöhen“ too (see {@link useRaiseMode}), which asks
 * for the height difference in the tracker and raises the selection by it with Enter.
 *
 * Strg+U with „Auswahl“ on and a selection, and „Multiplizieren“ of the Pet Palette on the
 * body, open the dialog „Multiplizieren“ through `onOpenMultiply` (see
 * {@link useMultiplyCommand}); its OK starts the mode of its action with a row of copies
 * (see `Multiplying.ts`), from the click on the body as its first point, after Strg+U from
 * the next click. The copies are selected afterwards.
 *
 * The action „Löschen“, Entf and Backspace delete the selection and cancel such an action
 * (see {@link useDeleteAction}, which hands its answer to `handleChange` as well). The
 * action „Schnittpunkt“ joins two selected walls in their corner and cancels such an
 * action as well (see {@link useIntersectionAction}), also from the Pet Palette at an end
 * and from the context menu; the action „Bezugsseite“ switches the
 * Reference Side of the selected walls, after the same (see {@link useReferenceSideAction}).
 *
 * The action „Benutzerursprung setzen“ makes the next click, with every snap, the user
 * origin (Benutzerursprung), which goes to `onUserOriginChange` (see
 * {@link useUserOriginMode}); until then the clicks set nothing else, and Escape, before
 * every other step, cancels it, like choosing a tool. „Benutzerursprung zurücksetzen“ hands
 * on `null`, the project zero point. Neither goes to the backend nor into the history.
 *
 * The tools hold the track (Spur) of the temporary guide lines for their tab (see
 * `Track.ts`): resting 500 ms on a snap point keeps it (at most two), going over a straight
 * wall marks it; the drawing aid of every tool gets them with `aids` and snaps onto their
 * track lines. Escape clears the kept points first (after cancelling „Benutzerursprung
 * setzen“; ending „Messen“ clears them with it), and so do the end of a tool (a change to the
 * project, a measurement of walls) and choosing a tool; a new tab starts without them. With
 * Alt or „Fang“ off nothing is kept.
 *
 * Escape takes back one step, the first in its order that does something: „Benutzerursprung
 * setzen“; a tool laid over another, back to that one; the steps of the tool on (see
 * {@link ToolInstance.escape}); then that tool back to „Auswahl“. Each new value of
 * `cancelInputSignal` (with each Rückgängig and Wiederholen) drops what every tool has begun
 * and a begun Edit Action, so none goes on on another state. A right click cancels at once
 * all of that and then does nothing else; otherwise, with a tool that edits the selection on
 * a component, it opens the context menu (see {@link useContextPick}).
 *
 * The infobox shows the fields of the tool on, then, with exactly one wall selected, its
 * thickness, height and Reference Side, and a change there cancels a begun mode first; with a
 * tool on that has Werkzeug-Voreinstellungen, those of the next wall instead (see
 * {@link useWallInfobox}). Strg+T opens the settings of the selection, without one the
 * Werkzeug-Voreinstellungen of the tool on, if it has some; with „Auswahl“ on there is nothing
 * to open, as in 3D.
 *
 * Strg+A switches to „Auswahl“ and selects every component of the Storey, only those that
 * touch the Markierungsbereich of the floor plan if there is one (see `useMarquee`); so do
 * *Suchen & Auswählen* and „Alle gleichen auswählen“ (see {@link Tools.within}).
 */
export function useTools({
  storeyId,
  scene,
  cancelInputSignal,
  aids,
  onUserOriginChange,
  handleChange,
  onOpenSettings,
  onOpenStoreyMove,
  onOpenMultiply,
}: {
  storeyId: string;
  scene: SelectableScene & {
    readonly meshes: readonly SceneMesh[];
    readonly walls: readonly SceneWall[];
  };
  cancelInputSignal: number;
  /**
   * The state of the input aids (Eingabehilfen), handed on unchanged to the wall tool,
   * „Messen“ and the modes of „Auswahl“.
   */
  aids: InputAids;
  /** Takes a new user origin (Benutzerursprung), `null` for the project zero point. */
  onUserOriginChange: (userOrigin: ProjectPoint | null) => void;
  handleChange: ChangeHandler;
  onOpenSettings: (target: SettingsTarget) => void;
  /** Takes the selection for the popup „Auf Geschoss“ before it opens. */
  onOpenStoreyMove: (target: StoreyMoveTarget) => void;
  /** Takes what OK in the dialog „Multiplizieren“ starts, before it opens. */
  onOpenMultiply: (target: MultiplyTarget) => void;
}): Tools {
  const contract = useLayoutContract();
  // The tool on, and the one laid over it, e.g. „Messen“ over „Wand“ (#164).
  const [tool, setTool] = useState<ToolId>(DEFAULT_TOOL);
  const [over, setOver] = useState<ToolId | null>(null);
  const shownId = over ?? tool;
  const editable = REGISTRY[indexOf(tool)].editsSelection === true;
  const [selectionMethod] = useSessionSetting(SELECTION_METHOD);
  const selection = useSelection(scene, selectionMethod);
  const [marquee] = useMarquee(storeyId);
  // The track of this tab; the tools get it with the input aids.
  const [track, setTrack] = useState<TrackState>(EMPTY_TRACK);
  const { points: keptPoints, wall: trackWall } = track;
  const tracked = useMemo(
    (): InputAids => ({ ...aids, track: { points: keptPoints, wall: trackWall } }),
    [aids, keptPoints, trackWall],
  );
  /** The end of a tool: its change to the project, which clears the track. */
  const finished: ChangeHandler = (result) => {
    setTrack(EMPTY_TRACK);
    return handleChange(result);
  };
  // What touches the Markierungsbereich, which Strg+A and the searches keep to.
  const marked = useMemo(
    () => (marquee === null ? null : touchedBy(marquee.points, scene.meshes)),
    [marquee, scene.meshes],
  );
  const within = (entityIds: readonly string[]): readonly string[] =>
    marked === null ? entityIds : entityIds.filter((id) => marked.has(id));
  const userOrigin = useUserOriginMode({
    walls: scene.walls,
    aids: tracked,
    onSet: onUserOriginChange,
  });
  const startable = editable && !userOrigin.active;
  const move = useMoveMode({
    selection: selection.ids,
    walls: scene.walls,
    aids: tracked,
    handleChange: finished,
    onCopied: selection.selectNew,
  });
  const corner = useCornerMode({
    selection: selection.ids,
    walls: scene.walls,
    aids: tracked,
    handleChange: finished,
  });
  const split = useSplitMode({ walls: scene.walls, aids: tracked, handleChange: finished });
  const offset = useOffsetMode({ walls: scene.walls, aids: tracked, handleChange: finished });
  const splitLine = useSplitLineMode({
    selection,
    walls: scene.walls,
    aids: tracked,
    onStart: () => cancelEdit(),
    handleChange: finished,
    onSplit: selection.selectNew,
  });
  const curve = useCurveMode({ walls: scene.walls, aids: tracked, handleChange: finished });
  // Strg+E starts „Drehen“ with „Auswahl“ on, after cancelling what is begun.
  const rotate = useRotateMode({
    selection: selection.ids,
    walls: scene.walls,
    aids: tracked,
    startable,
    onStart: () => cancelEdit(),
    handleChange: finished,
    onCopied: selection.selectNew,
  });
  const raise = useRaiseMode({
    selection: selection.ids,
    handleChange: finished,
    onCopied: selection.selectNew,
  });
  // Strg+M starts „Spiegeln“ with „Auswahl“ on, after cancelling what is begun.
  const mirror = useMirrorMode({
    selection: selection.ids,
    walls: scene.walls,
    aids: tracked,
    startable,
    onStart: () => cancelEdit(),
    handleChange: finished,
    onCopied: selection.selectNew,
  });
  // The action „Anpassen“ starts it with „Auswahl“ on, after cancelling what is begun.
  const adjust = useAdjustMode({
    selection: selection.ids,
    walls: scene.walls,
    startable,
    onStart: () => cancelEdit(),
    handleChange: finished,
  });
  // Strg+U and the Pet Palette open „Multiplizieren“ with „Auswahl“ on; OK starts the row
  // in the mode of its action.
  const startRow: StartRow = (multiplication, entityIds, from) =>
    ({ move, rotate, mirror, raise })[multiplication.action].multiply(
      multiplication,
      entityIds,
      from,
    );
  const multiply = useMultiplyCommand({
    startable,
    selection,
    before: () => cancelEdit(),
    onOpen: onOpenMultiply,
    startRow,
  });

  // Once the pointer has rested long enough on its snap point, the track keeps it.
  const keepAt = keptAt(track);
  useEffect(() => {
    if (keepAt === null) {
      return;
    }
    const timer = setTimeout(
      () => setTrack((current) => trackElapsed(current, Date.now())),
      Math.max(0, keepAt - Date.now()),
    );
    return () => clearTimeout(timer);
  }, [keepAt]);

  /** Hands the track the pointer: the snap point under it and the wall it lies over. */
  const trackPointer = (pointer: ViewportPointer) => {
    // Like the drawing aid: with „Fang“ off or Alt, no point snaps and no wall is tracked.
    const pointSnap = snapsToPoints(tracked, pointer);
    const aid = pointSnap
      ? drawingAid({
          pointer: { point: pointer.point, pixelsPerMetre: pointer.pixelsPerMetre },
          walls: scene.walls,
          aids: tracked,
        })
      : null;
    const radius = snapRadiusAt(tracked.environment, pointer.pixelsPerMetre);
    const time = Date.now();
    setTrack((current) =>
      trackMoved(current, {
        snap: aid?.snap == null ? null : { point: aid.point.point, snap: aid.snap },
        wall: pointSnap ? wallUnder(pointer.point, radius, scene.walls) : undefined,
        time,
      }),
    );
  };

  /** Clears the kept points. Whether there were any. */
  const clearTrack = () => {
    setTrack(EMPTY_TRACK);
    return keptPoints.length > 0;
  };
  /**
   * The modes a click on a hotspot of the selection starts; at most one is on, and its
   * clicks are its points.
   */
  const modes: readonly EditMode[] = [
    move,
    rotate,
    mirror,
    corner,
    split,
    raise,
    offset,
    splitLine,
    curve,
    adjust,
  ];
  const editing = modes.find((mode) => mode.active);
  const [palette, setPalette] = useState<OpenPalette | null>(null);
  // The palette goes with the end of the action on, e.g. with Enter in the Eingabefeld.
  const editingOn = editing !== undefined;
  useEffect(() => {
    if (!editingOn) {
      setPalette(null);
    }
  }, [editingOn]);

  /** Cancels a begun mode, the Pet Palette left open. Whether one was on. */
  const cancelModes = () => modes.map((mode) => mode.cancel()).includes(true);

  /** Cancels a begun mode, and closes the Pet Palette. Whether one was on. */
  const cancelEdit = () => {
    setPalette(null);
    return cancelModes();
  };

  /**
   * „Verschieben“ from the click on any hotspot as its reference point: like in ArchiCAD the
   * Pet Palette offers it everywhere, e.g. to move a wall by its end onto another point.
   */
  const moving = {
    name: "Verschieben",
    shortcut: null,
    refusal: () => null,
    start: (pointer: ViewportPointer) => move.start(pointer),
  };

  /**
   * „Schnittpunkt“ at an end of the selection: joins two selected walls at once, through
   * the action below (see {@link useIntersectionAction}), which a choice in the palette runs.
   */
  const intersecting = {
    name: "Schnittpunkt",
    shortcut: null,
    refusal: () => intersectionRefusal(selection.ids, scene.walls),
    start: () => intersection.run(),
  };

  /** „Drehen“ (Strg+E) from the click on the body as its centre. */
  const rotating = {
    name: "Drehen",
    shortcut: "Ctrl+E" as const,
    refusal: () => null,
    start: (pointer: ViewportPointer) => rotate.start(pointer),
  };

  /** „Spiegeln“ (Strg+M) from the click on the body as the first point of its axis. */
  const mirroring = {
    name: "Spiegeln",
    shortcut: "Ctrl+M" as const,
    refusal: () => null,
    start: (pointer: ViewportPointer) => mirror.start(pointer),
  };

  /**
   * „Multiplizieren“ (Strg+U), which opens its dialog; the click on the body is the first
   * point of the row.
   */
  const multiplying = {
    name: "Multiplizieren",
    shortcut: "Ctrl+U" as const,
    refusal: () => null,
    start: (pointer: ViewportPointer) => multiply.open(pointer),
  };

  /** „Erhöhen“, which asks for the height difference at the click on the body. */
  const raising = {
    name: "Erhöhen",
    shortcut: null,
    refusal: () => null,
    start: () => raise.start(),
  };

  /** The actions on each kind of hotspot, the one a click on it starts first. */
  const hotspotActions: HotspotActions = {
    endpoint: [
      {
        name: "Ecke verschieben",
        shortcut: null,
        refusal: () => null,
        start: (_pointer, hotspot) => corner.start(hotspot),
      },
      moving,
      {
        name: "Anpassen",
        shortcut: null,
        refusal: () => adjustRefusal(selection.ids, scene.walls),
        start: () => adjust.start(),
      },
      intersecting,
    ],
    referenceLine: [
      {
        name: "Wand teilen",
        shortcut: null,
        refusal: () => null,
        start: (_pointer, hotspot) => split.start(hotspot),
      },
      moving,
      {
        name: "Teilen",
        shortcut: null,
        refusal: () => null,
        start: (_pointer, hotspot) => splitLine.start(hotspot.point),
      },
      {
        name: "Kante krümmen",
        shortcut: null,
        refusal: () => null,
        start: (_pointer, hotspot) => curve.start(hotspot),
      },
    ],
    body: [
      moving,
      rotating,
      mirroring,
      raising,
      {
        name: "Versetzen",
        shortcut: null,
        refusal: () =>
          selection.ids.size === 1 ? null : "Nur eine Wand auf einmal lässt sich versetzen.",
        start: (pointer, hotspot) => offset.start(pointer, hotspot),
      },
      multiplying,
    ],
  };

  /**
   * The entries of the open Pet Palette: the actions on its hotspot, from the click that
   * opened it; choosing one cancels the one on and starts it from that click.
   */
  const petPalette =
    palette === null
      ? null
      : offeredActions(hotspotActions, palette.pointer, palette.hotspot).map(
          (offered, index): PetPaletteEntry => ({
            name: offered.name,
            shortcut: offered.shortcut,
            possible: offered.possible,
            reason: offered.reason,
            active: index === palette.active,
            choose: () => {
              if (!offered.possible || index === palette.active) {
                return;
              }
              cancelModes();
              // An action done at once, like „Schnittpunkt“, closes the palette on starting.
              setPalette({ ...palette, active: index });
              offered.start();
            },
          }),
        );

  /** The Edit Actions as the tools see them. */
  const edits: ToolEdits = {
    editing,
    onPointer: (pointer) => {
      // The next click closes the Pet Palette; it opens anew if that click starts an action.
      if (pointer.kind === "click") {
        setPalette(null);
      }
      for (const mode of modes) {
        mode.onPointer(pointer);
      }
    },
    cancel: cancelEdit,
    startAt: (pointer, hotspot) => {
      const started = startHotspotAction(hotspotActions, pointer, hotspot);
      setPalette({ pointer, hotspot, active: started ? 0 : null });
    },
  };

  /** Opens the settings dialog for the walls `entityIds`, the only components of M3. */
  const openSettings = (entityIds: readonly string[]) => {
    onOpenSettings({ tool: "wall", entityIds });
    contract.openDialog(OBJECT_SETTINGS_DIALOG);
  };

  // The instances of the last render, and how to switch tools then: the Pipette takes the
  // values into the Werkzeug-Voreinstellungen of the tool that has them and switches it on.
  const latestInstances = useRef<readonly ToolInstance[]>([]);
  const latestSwitchTo = useRef<(next: ToolId) => void>(() => {});
  const pipetteTarget = () =>
    latestInstances.current.findIndex((instance) => instance.presets !== undefined);
  const eyedropper = useEyedropper({
    walls: scene.walls,
    savePresets: (settings) => {
      const presets = latestInstances.current[pipetteTarget()]?.presets;
      if (presets === undefined) {
        return Promise.resolve({ status: "ok", data: null });
      }
      return presets.savePresets(settings);
    },
    onPicked: () => latestSwitchTo.current(REGISTRY[pipetteTarget()].id as ToolId),
    handleChange,
  });
  // The component under the pointer, as the last move reported it (#199).
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  const instances: ToolInstance[] = [];
  for (const description of REGISTRY) {
    const beneath = over === description.id ? instances[indexOf(tool)] : undefined;
    instances.push(
      description.use({
        storeyId,
        scene,
        aids: tracked,
        handleChange: finished,
        selection,
        on: tool === description.id,
        active: shownId === description.id,
        settingOrigin: userOrigin.active,
        beneath:
          beneath === undefined
            ? null
            : {
                name: REGISTRY[indexOf(tool)].action.label,
                takeLength: beneath.takeLength ?? null,
                back: () => endOver(),
              },
        edits,
        eyedropper,
        hovered: hoveredId,
        clearTrack,
        openSettings,
        onOpenSettings,
      }),
    );
  }
  latestInstances.current = instances;
  // The tool on, the one laid over it, and the one that takes the clicks and keys.
  const current = instances[indexOf(tool)];
  const overInstance = over === null ? null : instances[indexOf(over)];
  const shown = overInstance ?? current;
  useInfobox(shown.infobox);

  /** Ends the tool laid over another, back to that one as it was. Whether one lay over it. */
  const endOver = () => {
    if (over === null) {
      return false;
    }
    instances[indexOf(over)].cancel();
    setOver(null);
    return true;
  };

  /**
   * Switches `next` on; what the tool switched off had begun is dropped. A begun mode ends
   * with any choice, also of „Auswahl“ while it is on.
   */
  const switchTo = (next: ToolId) => {
    cancelEdit();
    userOrigin.cancel();
    clearTrack();
    endOver();
    if (next === tool) {
      return;
    }
    for (const instance of instances) {
      instance.cancel();
    }
    instances[indexOf(next)].start?.();
    setTool(next);
  };
  latestSwitchTo.current = switchTo;

  /** The key of `description`: lays it over the tool on if it may, else switches it on. */
  const choose = (description: ToolDescription) => {
    if (description.liesOver?.includes(tool) === true) {
      // „Benutzerursprung setzen“ ends, as with a tool.
      userOrigin.cancel();
      setOver(description.id as ToolId);
    } else {
      switchTo(description.id as ToolId);
    }
  };

  // The list never changes, so the actions are offered in the same order on every render.
  for (const [index, description] of REGISTRY.entries()) {
    const id = description.id as ToolId;
    const { presets } = instances[index];
    useAction({
      ...description.action,
      group: "tool",
      pressed: shownId === id,
      run: () => (over === id ? endOver() : switchTo(shownId === id ? DEFAULT_TOOL : id)),
      // After the two clicks, which switched it on and off again.
      doubleRun:
        presets === undefined
          ? undefined
          : () => {
              switchTo(id);
              presets.open();
            },
    });
  }
  useAction({
    id: "set-user-origin",
    label: "Benutzerursprung setzen",
    title: "Benutzerursprung setzen: der nächste Klick wird zum Nullpunkt",
    group: "snap",
    icon: "user-origin",
    pressed: userOrigin.active,
    run: () => (userOrigin.active ? userOrigin.cancel() : userOrigin.start()),
  });
  useAction({
    id: "reset-user-origin",
    label: "Benutzerursprung zurücksetzen",
    title: "Benutzerursprung zurücksetzen: zurück zum Projekt-Nullpunkt",
    group: "snap",
    icon: "user-origin-reset",
    disabled: tracked.userOrigin === null,
    run: () => {
      userOrigin.cancel();
      onUserOriginChange(null);
    },
  });

  /**
   * What Escape takes back, in this order: „Benutzerursprung setzen“; a tool laid over
   * another, back to that one, with the kept points of the track; the steps of the tool on;
   * that tool, back to „Auswahl“. Each says whether it did something. „Benutzerursprung
   * setzen“ comes first, as a mode that takes every click, so Escape never leaves it on while
   * it clears something else.
   */
  const escapeSteps: (() => boolean)[] = [
    userOrigin.cancel,
    () => {
      if (!endOver()) {
        return false;
      }
      clearTrack();
      return true;
    },
    () => shown.escape(),
    () => {
      if (tool === DEFAULT_TOOL) {
        return false;
      }
      switchTo(DEFAULT_TOOL);
      return true;
    },
  ];
  const toolKeys: Shortcuts = Object.fromEntries(
    REGISTRY.flatMap((description) =>
      description.shortcut === null ? [] : [[description.shortcut, () => choose(description)]],
    ),
  );
  useShortcuts({
    ...toolKeys,
    // Every component of the Storey in the Markierungsbereich, with „Auswahl“, which works
    // on the selection.
    "Ctrl+A": () => {
      switchTo(DEFAULT_TOOL);
      selection.select(within(scene.meshes.map((mesh) => mesh.entityId)));
    },
    // Escape closes the Pet Palette whichever step it takes back.
    Escape: () => {
      setPalette(null);
      escapeSteps.some((step) => step());
    },
    // The settings of the selection; without one the presets of the active tool, which
    // only the wall tool has in M3: with „Auswahl“ on there is nothing to open, as in 3D.
    "Ctrl+T": () => {
      cancelEdit();
      if (selection.ids.size > 0) {
        openSettings([...selection.ids]);
      } else {
        current.presets?.open();
      }
    },
  });
  const deletion = useDeleteAction({ selection, onDelete: cancelEdit, handleChange });
  const intersection = useIntersectionAction({
    selection,
    walls: scene.walls,
    onJoin: cancelEdit,
    handleChange,
  });
  useStoreyMoveAction({ selection, before: cancelEdit, onOpen: onOpenStoreyMove });
  const referenceSide = useReferenceSideAction({
    selection,
    walls: scene.walls,
    onSwitch: cancelEdit,
    handleChange,
  });

  // Runs on each new signal, with the tools of that render.
  useEffect(() => {
    for (const instance of instances) {
      instance.cancel();
    }
    endOver();
    cancelEdit();
    userOrigin.cancel();
  }, [cancelInputSignal]);

  const { comparable, selectSame } = useSelectSame({
    storeyId,
    walls: scene.walls,
    selection,
    within,
    handleChange,
  });
  const layers = useLayerEntries({ walls: scene.walls, handleChange });
  const contextPick = useContextPick({
    cancels: [userOrigin.cancel, endOver, ...instances.map((instance) => instance.cancel)],
    clearTrack,
    selecting: editable,
    selection,
    deletion,
    referenceSide,
    intersection,
    openSettings,
    comparable,
    selectSame,
    layers,
  });

  // The fields of the infobox for the selected wall, or with „Wand“ on for the next wall.
  useWallInfobox({
    selection,
    walls: scene.walls,
    wallTool: current.presets ?? null,
    onChange: cancelEdit,
    switchReferenceSide: referenceSide.run,
    handleChange,
  });

  // With „Messen“ on, the walls it measures are highlighted besides the selection.
  const shownHighlighted = shown.highlighted;
  const highlighted = useMemo(
    (): ReadonlySet<string> =>
      shownHighlighted === undefined || shownHighlighted.size === 0
        ? selection.ids
        : new Set([...selection.ids, ...shownHighlighted]),
    [selection.ids, shownHighlighted],
  );

  const hint = userOrigin.hint ?? shown.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  // The Live-Anzeige of the tool on, also beneath one laid over it; empty without one.
  const live = overInstance?.live ?? current.live ?? null;
  useEffect(() => {
    contract.setStatus("live", live);
    return () => contract.setStatus("live", null);
  }, [contract, live]);

  return {
    highlighted,
    selection,
    within,
    // While „Benutzerursprung setzen“ is on, the pointer and its click go to it alone.
    preview: userOrigin.active ? userOrigin.preview : shown.preview,
    pointerField: shown.field ?? null,
    petPalette,
    segmentPalette: userOrigin.active ? null : (overInstance?.palette ?? current.palette ?? null),
    pointerTool: shown.pointerTool,
    onPointer: (pointer) => {
      if (userOrigin.active) {
        userOrigin.onPointer(pointer);
        return;
      }
      trackPointer(pointer);
      eyedropper.onPointer(pointer);
      shown.onPointer(pointer);
    },
    onPick: (entityId, pointer, hotspots) => {
      if (userOrigin.active) {
        return;
      }
      shown.onPick?.(entityId, pointer, hotspots);
    },
    onDoublePick: (entityId) => shown.onDoublePick?.(entityId),
    onHover: (entityIds) => {
      setHoveredId(entityIds[0] ?? null);
      for (const instance of instances) {
        instance.onHover?.(entityIds);
      }
    },
    onDrag: (drag) => shown.onDrag?.(drag),
    onContextPick: contextPick.onContextPick,
    contextMenu: contextPick.contextMenu,
  };
}
