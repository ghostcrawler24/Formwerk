import { useEffect, useMemo, useRef, useState } from "react";

import type { SceneMesh, SceneWall } from "../backend/BackendClient";
import { useAction, useInfobox, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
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
  actedHotspot,
  offeredActions,
  startHotspotAction,
  type HotspotActions,
} from "./HotspotActions";
import type { InputAids } from "./InputAids";
import { useLayerEntries } from "./LayerEntries";
import {
  MARQUEE_SCOPES,
  MARQUEE_SHAPES,
  touchedBy,
  useMarqueeTool,
  type Marquee,
  type MarqueeScope,
  type MarqueeSettings,
  type MarqueeShape,
} from "./Marquee";
import { useMeasureTool } from "./MeasureTool";
import { useMoveMode } from "./MoveMode";
import { useMultiplyCommand, type MultiplyTarget } from "./MultiplyDialog";
import type { StartRow } from "./Multiplying";
import { useOffsetMode } from "./OffsetMode";
import type { PetPaletteEntry } from "./PetPalette";
import {
  OBJECT_SETTINGS_DIALOG,
  TOOL_PRESETS_DIALOG,
  type SettingsTarget,
} from "./ObjectSettingsDialog";
import { useReferenceSideAction } from "./ReferenceSide";
import { useMirrorMode } from "./MirrorMode";
import { useRaiseMode } from "./RaiseMode";
import { useRotateMode } from "./RotateMode";
import { useSelectSame } from "./SelectSame";
import {
  SELECTION_METHODS,
  useSelection,
  type SelectableScene,
  type Selection,
  type SelectionMethod,
} from "./Selection";
import { useStoreyMoveAction, type StoreyMoveTarget } from "./StoreyMoveDialog";
import { useSplitLineMode } from "./SplitLineMode";
import { useSplitMode } from "./SplitMode";
import { useStepThrough } from "./StepThrough";
import { useTrim } from "./Trim";
import type { PointerField } from "./PointerField";
import { EMPTY_TRACK, keptAt, trackElapsed, trackMoved, wallUnder, type TrackState } from "./Track";
import { useUserOriginMode } from "./UserOriginMode";
import { useWallInfobox } from "./WallInfobox";
import { useWallTool, type WallMethod, type WallSegment } from "./WallTool";

/** The tools of a view; exactly one is on. „Auswahl“ is the default. */
type Tool = "selection" | "wall" | "measure" | "marquee";

/**
 * What every mode of „Auswahl“ that an action on a hotspot starts gives the tools (see
 * {@link useMoveMode}, {@link useCornerMode}, {@link useSplitMode}, {@link useCurveMode}):
 * while it is on, its preview, hint, Live-Anzeige and Eingabefeld am Zeiger are those of the
 * tools, and its
 * clicks are its points.
 */
interface EditMode {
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
 * The Pet Palette open: the click on the hotspot that opened it, and which of the actions
 * there is on, `null` for none.
 */
interface OpenPalette {
  readonly pointer: ViewportPointer;
  readonly hotspot: ViewportHotspot;
  readonly active: number | null;
}

/** The Segmentart of the next piece of a Polywand, and how to choose another (#202). */
export interface SegmentChoice {
  readonly chosen: WallSegment;
  readonly choose: (segment: WallSegment) => void;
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
   * (see {@link useWallTool}, {@link useMoveMode}, {@link useCornerMode}), or the tracker of
   * „Messen“ while it measures (see {@link useMeasureTool}).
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
 * take them over. „Auswahl“ is on until another tool is chosen; with it a click or a
 * rectangle selects (see {@link useSelection}). Like in ArchiCAD, a click without Shift on
 * a selected component starts the first action of the hotspot it hits directly, unless it is
 * not possible there (see {@link actedHotspot} and {@link HotspotActions}): on the body, any
 * long edge included, the mode
 * „Verschieben“ from that click, whose next click is the target point (see
 * {@link useMoveMode}); on an end point of a wall's axis the mode „Ecke verschieben“, whose
 * next click is the new end (see {@link useCornerMode}); on the reference line of a wall
 * between its ends a new point there, whose next click is its new place, which splits the
 * wall (see {@link useSplitMode}). Beside that click the Pet Palette opens with all actions
 * on the hotspot (see {@link Tools.petPalette}), on the reference line also „Kante krümmen“
 * (see {@link useCurveMode}); choosing another there cancels the one on and starts it from
 * the same click, its reference point, e.g. „Versetzen“ on the body of one wall (see
 * {@link useOffsetMode}). It closes with the next click in
 * the plan, the end of the action, every Escape and every cancel of the action. With „Wand“
 * two clicks make a wall (see
 * {@link useWallTool}); switching it on clears the selection. With „Messen“ each click sets a
 * point of a temporary measurement in segments, which ends with Escape or when another tool
 * is chosen, and a click on a wall measures it (see {@link useMeasureTool}); the selection
 * stays, and the walls measured are highlighted besides it. The answers of the backend to their changes
 * go to `handleChange`.
 *
 * With „Auswahl“ on and no mode running, Alt+Klick on a wall is the Pipette, which takes its
 * settings into the Werkzeug-Voreinstellungen and switches „Wand“ on, and Strg+Alt+Klick the
 * Spritze, which gives it the Werkzeug-Voreinstellungen (see {@link useEyedropper}); so are
 * they with „Wand“ on before the first point of a wall, which they do not set. While a mode
 * runs or a wall is being drawn, with „Messen“ on and beside every wall, Alt only turns off
 * the point snap.
 *
 * While the calling component is mounted, the tools offer themselves as the actions
 * „Auswahl“, „Wand“, „Messen“ and „Markierungsbereich“ (once more on one goes back to
 * „Auswahl“) and listen to the keys (see {@link useShortcuts}): Q switches to „Auswahl“, W
 * to „Wand“, M to „Messen“.
 * With „Wand“ on, M lays „Messen“ over the wall tool instead, which keeps its state but takes
 * no clicks and keys while it lies beneath (#164): Enter ends the measurement and goes back to
 * the wall, with its value in the field „Länge“ of the tracker if the wall has a first point
 * (see `MeasureOver` of {@link useMeasureTool}); Escape, W, „Wand“ and „Messen“ go back
 * without it. Q, another tool, Rückgängig and a right click end it as they end the wall.
 * With „Auswahl“ and no mode on, Tab highlights the next of the components under the pointer,
 * which the next click selects instead of starting an action (see {@link useStepThrough}).
 * Choosing a tool, „Auswahl“ included, cancels a begun action (a move, „Ecke verschieben“
 * or „Wand teilen“), which is a mode of „Auswahl“; the selection stays. Escape takes back
 * one step, the first in its order that does something: „Messen“ over „Wand“, the measurement
 * (each with the track at once), then such an action, then the first point of a wall, then
 * „Wand“ or „Messen“ back to „Auswahl“, then the component Tab highlighted, then the
 * selection. Each new value of `cancelInputSignal` (with each Rückgängig and Wiederholen)
 * cancels such an action and
 * drops the first point of a wall, so none goes on on another state, and ends the
 * measurement. The hint text of the status bar shows the hint of the tool or the
 * action that is on, otherwise that of the selection.
 *
 * A double click on „Wand“ switches the wall tool on and opens its Werkzeug-Voreinstellungen,
 * like the action „Werkzeug-Voreinstellungen“ of the menu „Einstellungen“ and Strg+T without
 * a selection while the wall tool is on; with „Auswahl“ on, Strg+T without a selection does
 * nothing, as in 3D. Strg+T with one opens the settings of the selection.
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
 * A right click cancels at once what Escape would take back step by step of a begun action
 * („Benutzerursprung setzen“, the measurement, a mode of „Auswahl“, the first point of a
 * wall) and then does nothing else.
 * Otherwise, with „Auswahl“ on a component, it opens the context menu (see
 * {@link useContextPick}); with „Wand“ or „Messen“ on it opens nothing.
 *
 * With exactly one wall selected, the infobox shows its thickness, height and Reference
 * Side, and a change there cancels a begun mode first; with „Wand“ on, the Konstruktionsmethode
 * `wallMethod` and those of the next wall from the Werkzeug-Voreinstellungen (see
 * {@link useWallInfobox}). A new method from the infobox goes to
 * `onWallMethodChange`, which keeps it for the session (#201: the infobox is the only place).
 * With „Auswahl“ on, it shows first the field „Auswahlmethode“: how a rectangle selects,
 * `selectionMethod`, which the caller keeps for the session and changes on
 * `onSelectionMethodChange`.
 *
 * Strg+A switches to „Auswahl“ and selects every component of the Storey, only those that
 * touch the Markierungsbereich if there is one; so do *Suchen & Auswählen* and „Alle gleichen
 * auswählen“ (see {@link Tools.within}). The tool „Markierungsbereich“ draws it as a
 * rectangle or polygon (see {@link useMarqueeTool}), with the fields „Form“ and „Geltung“ in
 * the infobox, `marqueeSettings`, which the caller keeps for the session and changes on
 * `onMarqueeSettingsChange`; the new area goes as `marquee` of this floor plan to
 * `onMarqueeChange`, a new „Geltung“ to the one there as well. Escape, as its very last step,
 * hands on `null`, which removes it. Neither goes to the backend nor into the history.
 */
export function useTools({
  storeyId,
  scene,
  cancelInputSignal,
  aids,
  onUserOriginChange,
  selectionMethod,
  onSelectionMethodChange,
  handleChange,
  onOpenSettings,
  onOpenStoreyMove,
  onOpenMultiply,
  wallMethod,
  onWallMethodChange,
  marquee,
  onMarqueeChange,
  marqueeSettings,
  onMarqueeSettingsChange,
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
  /** How a rectangle of „Auswahl“ selects (Auswahlmethode). */
  selectionMethod: SelectionMethod;
  onSelectionMethodChange: (method: SelectionMethod) => void;
  handleChange: ChangeHandler;
  onOpenSettings: (target: SettingsTarget) => void;
  /** Takes the selection for the popup „Auf Geschoss“ before it opens. */
  onOpenStoreyMove: (target: StoreyMoveTarget) => void;
  /** Takes what OK in the dialog „Multiplizieren“ starts, before it opens. */
  onOpenMultiply: (target: MultiplyTarget) => void;
  /** The Konstruktionsmethode of the wall tool, which the caller keeps for the session. */
  wallMethod: WallMethod;
  onWallMethodChange: (method: WallMethod) => void;
  /** The Markierungsbereich of this floor plan, which the caller keeps; `null` for none. */
  marquee: Marquee | null;
  onMarqueeChange: (marquee: Marquee | null) => void;
  /** The fields of the tool „Markierungsbereich“, which the caller keeps for the session. */
  marqueeSettings: MarqueeSettings;
  onMarqueeSettingsChange: (settings: MarqueeSettings) => void;
}): Tools {
  const contract = useLayoutContract();
  const [tool, setTool] = useState<Tool>("selection");
  const selection = useSelection(scene, selectionMethod);
  // With „Auswahl“ on, its method is the field „Auswahlmethode“ of the infobox; with
  // „Markierungsbereich“ its shape and scope.
  useInfobox(
    tool === "selection"
      ? [
          {
            kind: "choice",
            id: "selection-method",
            label: "Auswahlmethode",
            value: selectionMethod,
            options: SELECTION_METHODS,
            onChoose: (value) => onSelectionMethodChange(value as SelectionMethod),
          },
        ]
      : tool === "marquee"
        ? [
            {
              kind: "choice",
              id: "marquee-shape",
              label: "Form",
              value: marqueeSettings.shape,
              options: MARQUEE_SHAPES,
              onChoose: (value) =>
                onMarqueeSettingsChange({ ...marqueeSettings, shape: value as MarqueeShape }),
            },
            {
              kind: "choice",
              id: "marquee-scope",
              label: "Geltung",
              value: marqueeSettings.scope,
              options: MARQUEE_SCOPES,
              onChoose: (value) => {
                const scope = value as MarqueeScope;
                onMarqueeSettingsChange({ ...marqueeSettings, scope });
                if (marquee !== null) {
                  onMarqueeChange({ ...marquee, scope });
                }
              },
            },
          ]
        : [],
  );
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
  // M with „Wand“ on lays „Messen“ over the wall tool, which keeps its state (#164).
  const [overWall, setOverWall] = useState(false);
  const measuring = tool === "measure" || overWall;
  const wallTool = useWallTool({
    active: tool === "wall" && !overWall,
    storeyId,
    walls: scene.walls,
    aids: tracked,
    handleChange: finished,
    method: wallMethod,
    onMethodChange: onWallMethodChange,
  });
  const measureTool = useMeasureTool({
    active: measuring,
    walls: scene.walls,
    aids: tracked,
    onMeasured: () => setTrack(EMPTY_TRACK),
    over: overWall
      ? { name: "Wand", takeLength: wallTool.takeLength, back: () => endMeasureOver() }
      : null,
  });
  const marqueeTool = useMarqueeTool({
    active: tool === "marquee",
    shape: marqueeSettings.shape,
    walls: scene.walls,
    aids: tracked,
    onDrawn: (points) => onMarqueeChange({ points, scope: marqueeSettings.scope }),
  });
  // What touches the Markierungsbereich, which Strg+A and the searches keep to.
  const marked = useMemo(
    () => (marquee === null ? null : touchedBy(marquee.points, scene.meshes)),
    [marquee, scene.meshes],
  );
  const within = (entityIds: readonly string[]): readonly string[] =>
    marked === null ? entityIds : entityIds.filter((id) => marked.has(id));
  /** Ends „Messen“ over „Wand“, back to the wall tool as it was. Whether it was on. */
  const endMeasureOver = () => {
    if (!overWall) {
      return false;
    }
    measureTool.cancel();
    setOverWall(false);
    return true;
  };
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
  const userOrigin = useUserOriginMode({
    walls: scene.walls,
    aids: tracked,
    onSet: onUserOriginChange,
  });
  // Strg+E starts „Drehen“ with „Auswahl“ on, after cancelling what is begun.
  const rotate = useRotateMode({
    selection: selection.ids,
    walls: scene.walls,
    aids: tracked,
    startable: tool === "selection" && !userOrigin.active,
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
    startable: tool === "selection" && !userOrigin.active,
    onStart: () => cancelEdit(),
    handleChange: finished,
    onCopied: selection.selectNew,
  });
  // The action „Anpassen“ starts it with „Auswahl“ on, after cancelling what is begun.
  const adjust = useAdjustMode({
    selection: selection.ids,
    walls: scene.walls,
    startable: tool === "selection" && !userOrigin.active,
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
    startable: tool === "selection" && !userOrigin.active,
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

  // Tab steps through the components under the pointer while „Auswahl“ takes the clicks.
  const stepThrough = useStepThrough({
    active: tool === "selection" && editing === undefined && !userOrigin.active,
  });

  // „Stutzen“ with Strg+Klick, with „Auswahl“ on and no mode begun.
  const trim = useTrim({
    active: tool === "selection" && editing === undefined && !userOrigin.active,
    walls: scene.walls,
    handleChange: finished,
    onParts: selection.selectNew,
  });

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

  /** Cancels a begun mode, the Pet Palette left open. Whether one was on. */
  const cancelModes = () => modes.map((mode) => mode.cancel()).includes(true);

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

  /** Opens the settings dialog for the walls `entityIds`, the only components of M3. */
  const openSettings = (entityIds: readonly string[]) => {
    onOpenSettings({ tool: "wall", entityIds });
    contract.openDialog(OBJECT_SETTINGS_DIALOG);
  };

  /**
   * Opens the Werkzeug-Voreinstellungen of the wall, the only tool with presets in M3; once
   * saved, the wall tool loads them anew.
   */
  const openPresets = () => {
    onOpenSettings({ tool: "wall", entityIds: [], onPresetsSaved: () => {
        wallTool.reloadPresets();
        eyedropper.markPickedUp();
      },
    });
    contract.openDialog(TOOL_PRESETS_DIALOG);
  };

  // The Pipette switches „Wand“ on once the presets are saved, with the tools of that render.
  const latestSwitchTo = useRef<(next: Tool) => void>(() => {});
  const eyedropper = useEyedropper({
    walls: scene.walls,
    savePresets: wallTool.savePresets,
    onPicked: () => latestSwitchTo.current("wall"),
    handleChange,
  });
  // What a click would do under the pointer (#199): the keys and the wall as the last move
  // reported them (for the wall tool), the component under it (for „Auswahl“).
  const [pointerKeys, setPointerKeys] = useState<{
    alt: boolean;
    ctrl: boolean;
    wallId: string | null;
  }>({ alt: false, ctrl: false, wallId: null });
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const pointerTool = eyedropper.actionFor(
    tool === "wall" && !overWall && !wallTool.drawing
      ? pointerKeys.wallId
      : tool === "selection" && editing === undefined
        ? hoveredId
        : null,
    pointerKeys,
  );

  /** Cancels a begun mode, and closes the Pet Palette. Whether one was on. */
  const cancelEdit = () => {
    setPalette(null);
    return cancelModes();
  };

  /**
   * Switches `next` on; what the tool switched off had begun is dropped. A begun mode ends
   * with any choice, also of „Auswahl“ while it is on.
   */
  const switchTo = (next: Tool) => {
    cancelEdit();
    userOrigin.cancel();
    clearTrack();
    endMeasureOver();
    if (next === tool) {
      return;
    }
    wallTool.cancel();
    measureTool.cancel();
    marqueeTool.cancel();
    if (next === "wall") {
      selection.clear();
    }
    setTool(next);
  };
  latestSwitchTo.current = switchTo;

  useAction({
    id: "selection-tool",
    label: "Auswahl",
    title: "Auswahl (Q)",
    group: "tool",
    icon: "select",
    pressed: tool === "selection",
    run: () => switchTo("selection"),
  });
  useAction({
    id: "wall-tool",
    label: "Wand",
    title: "Wand (W)",
    group: "tool",
    icon: "wall",
    pressed: tool === "wall" && !overWall,
    run: () => switchTo(tool === "wall" && !overWall ? "selection" : "wall"),
    // After the two clicks, which switched it on and off again.
    doubleRun: () => {
      switchTo("wall");
      openPresets();
    },
  });
  useAction({
    id: "measure-tool",
    label: "Messen",
    title: "Messen (M)",
    group: "tool",
    icon: "measure",
    pressed: measuring,
    run: () =>
      overWall ? endMeasureOver() : switchTo(tool === "measure" ? "selection" : "measure"),
  });
  useAction({
    id: "marquee-tool",
    label: "Markierungsbereich",
    title:
      "Markierungsbereich: begrenzt Strg+A, Suchen & Auswählen und die 3D-View auf einen Ausschnitt",
    group: "tool",
    icon: "marquee",
    pressed: tool === "marquee",
    run: () => switchTo(tool === "marquee" ? "selection" : "marquee"),
  });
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
  useAction({
    id: TOOL_PRESETS_DIALOG,
    label: "Werkzeug-Voreinstellungen",
    menu: "settings",
    title: "Startwerte neuer Wände",
    run: () => {
      cancelEdit();
      openPresets();
    },
  });

  /**
   * `step` of Escape that ends „Messen“, and the track with it, so that Escape ends it at
   * once, also after the pointer rested on a snap point (US 141). Whether it did something.
   */
  const endingMeasure = (step: () => boolean) => () => {
    if (!step()) {
      return false;
    }
    clearTrack();
    return true;
  };

  /**
   * What Escape takes back, in this order: „Benutzerursprung setzen“; „Messen“ over „Wand“,
   * back to the wall; the measurement; each of these with the kept points of the track; then
   * the kept points of the track; a begun mode; the first point of a wall; the area of a
   * Markierungsbereich being drawn; „Wand“, „Messen“ or „Markierungsbereich“, back to
   * „Auswahl“; the component Tab highlighted; the selection; the Markierungsbereich. Each
   * says whether it did something. „Benutzerursprung setzen“ comes first, as a mode that
   * takes every click, so Escape never leaves it on while it clears something else.
   */
  const escapeSteps: (() => boolean)[] = [
    userOrigin.cancel,
    endingMeasure(endMeasureOver),
    endingMeasure(measureTool.cancel),
    clearTrack,
    cancelEdit,
    wallTool.cancel,
    marqueeTool.cancel,
    () => {
      if (tool === "selection") {
        return false;
      }
      switchTo("selection");
      return true;
    },
    stepThrough.clear,
    selection.clear,
    () => {
      if (marquee === null) {
        return false;
      }
      onMarqueeChange(null);
      return true;
    },
  ];
  useShortcuts({
    Q: () => switchTo("selection"),
    W: () => switchTo("wall"),
    // With „Wand“ on, „Messen“ comes over it; „Benutzerursprung setzen“ ends, as with a tool.
    M: () => {
      if (tool === "wall") {
        userOrigin.cancel();
        setOverWall(true);
      } else {
        switchTo("measure");
      }
    },
    // Every component of the Storey in the Markierungsbereich, with „Auswahl“, which works
    // on the selection.
    "Ctrl+A": () => {
      switchTo("selection");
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
      } else if (tool === "wall") {
        openPresets();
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
    wallTool.cancel();
    endMeasureOver();
    measureTool.cancel();
    marqueeTool.cancel();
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
    cancels: [
      userOrigin.cancel,
      endMeasureOver,
      measureTool.cancel,
      cancelEdit,
      wallTool.cancel,
      marqueeTool.cancel,
    ],
    clearTrack,
    selecting: tool === "selection",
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
    wallTool: tool === "wall" ? wallTool : null,
    onChange: cancelEdit,
    switchReferenceSide: referenceSide.run,
    handleChange,
  });

  // With „Messen“ on, the walls it measures are highlighted besides the selection.
  const measured = useMemo(
    (): ReadonlySet<string> =>
      measureTool.highlighted.size === 0
        ? selection.ids
        : new Set([...selection.ids, ...measureTool.highlighted]),
    [selection.ids, measureTool.highlighted],
  );

  // A mode on the selection, the wall tool and the measure tool are never on together.
  const hint =
    userOrigin.hint ??
    editing?.hint ??
    trim.hint ??
    wallTool.hint ??
    measureTool.hint ??
    marqueeTool.hint ??
    stepThrough.hint ??
    selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  // The Live-Anzeige of the wall being drawn, of a move or of a corner move; empty otherwise.
  const live = tool === "wall" ? wallTool.live : (editing?.live ?? null);
  useEffect(() => {
    contract.setStatus("live", live);
    return () => contract.setStatus("live", null);
  }, [contract, live]);

  return {
    highlighted: measured,
    selection,
    within,
    preview: userOrigin.active
      ? userOrigin.preview
      : measuring
        ? measureTool.preview
        : tool === "wall"
          ? wallTool.preview
          : tool === "marquee"
            ? marqueeTool.preview
            : (editing?.preview ??
              (trim.preview.length > 0
                ? trim.preview
                : stepThrough.stepped === null
                  ? selection.preview
                  : stepThrough.preview)),
    pointerField: measuring
      ? measureTool.field
      : tool === "wall"
        ? wallTool.field
        : (editing?.field ?? null),
    petPalette,
    segmentPalette:
      tool === "wall" && wallTool.segment !== null && !userOrigin.active
        ? { chosen: wallTool.segment, choose: wallTool.chooseSegment }
        : null,
    pointerTool,
    // While „Benutzerursprung setzen“ is on, the pointer and its click go to it alone.
    onPointer: (pointer) => {
      if (userOrigin.active) {
        userOrigin.onPointer(pointer);
        return;
      }
      // The next click closes the Pet Palette; it opens anew if that click starts an action.
      if (pointer.kind === "click") {
        setPalette(null);
      }
      trackPointer(pointer);
      if (pointer.kind === "move") {
        const wallId = pointer.alt ? (wallUnder(pointer.point, 0, scene.walls, true) ?? null) : null;
        setPointerKeys((was) =>
          was.alt === pointer.alt && was.ctrl === pointer.ctrl && was.wallId === wallId
            ? was
            : { alt: pointer.alt, ctrl: pointer.ctrl, wallId },
        );
      }
      // Before the first point of a wall, Alt+Klick on a wall is the Pipette (Strg+Alt+Klick
      // the Spritze), as in Archicad, and sets no point; beside every wall and once a wall is
      // being drawn, Alt only turns off the point snap.
      const picksUp =
        tool === "wall" && !overWall && !wallTool.drawing && pointer.kind === "click";
      const picked =
        picksUp && pointer.alt ? (wallUnder(pointer.point, 0, scene.walls, true) ?? null) : null;
      if (picked === null || !eyedropper.onPick(picked, pointer)) {
        wallTool.onPointer(pointer);
      }
      measureTool.onPointer(pointer);
      marqueeTool.onPointer(pointer);
      for (const mode of modes) {
        mode.onPointer(pointer);
      }
      trim.onPointer(pointer);
    },
    // While a mode is on, its clicks are its points; a click on the selection starts one.
    onPick: (entityId, pointer, hotspots) => {
      if (userOrigin.active) {
        return;
      }
      if (measuring) {
        measureTool.onPick(entityId, pointer);
        return;
      }
      if (tool !== "selection" || editing !== undefined) {
        return;
      }
      // Pipette and Spritze (Alt, Strg+Alt) before „Stutzen“ (Strg alone).
      if (eyedropper.onPick(entityId, pointer) || trim.pick(entityId, pointer)) {
        return;
      }
      // The component Tab highlighted is what the click takes, without a hotspot action.
      if (stepThrough.stepped !== null) {
        selection.click(stepThrough.stepped, pointer.shift);
        stepThrough.clear();
        return;
      }
      const hotspot = pointer.shift ? null : actedHotspot(hotspots, selection.ids);
      if (hotspot === null) {
        selection.click(entityId, pointer.shift);
      } else {
        const started = startHotspotAction(hotspotActions, pointer, hotspot);
        setPalette({ pointer, hotspot, active: started ? 0 : null });
      }
    },
    // The two clicks before may have started a mode on the selection; the double click
    // replaces it with the settings of the component, together with the selection it is in.
    onDoublePick: (entityId) => {
      if (tool === "wall") {
        if (!overWall) {
          wallTool.onDoubleClick();
        }
        return;
      }
      if (tool === "marquee") {
        marqueeTool.onDoubleClick();
        return;
      }
      if (tool !== "selection" || entityId === null) {
        return;
      }
      cancelEdit();
      if (selection.ids.has(entityId)) {
        openSettings([...selection.ids]);
      } else if (selection.selectable([entityId]).length > 0) {
        // A component on a locked Layer (#171) gets no settings.
        selection.click(entityId, false);
        openSettings([entityId]);
      }
    },
    // Tab steps through the components a click may select, none on a locked Layer (#171).
    onHover: (entityIds) => {
      setHoveredId(entityIds[0] ?? null);
      stepThrough.onHover(selection.selectable(entityIds));
    },
    // While a mode is on, a drag selects nothing; with „Markierungsbereich“ it draws.
    onDrag: (drag) => {
      if (tool === "selection" && editing === undefined) {
        selection.drag(drag);
      }
      marqueeTool.drag(drag);
    },
    onContextPick: contextPick.onContextPick,
    contextMenu: contextPick.contextMenu,
  };
}
