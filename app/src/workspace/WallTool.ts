import { useEffect, useMemo, useRef, useState } from "react";

import type {
  BackendClient,
  ErrorMessage,
  NewWall,
  ParameterDefinition,
  ParameterSetting,
  Result,
  ProjectUnits,
  SceneWall,
} from "../backend/BackendClient";
import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { distance, samePoint } from "../plan/Plane";
import { axisArc } from "../plan/WallPlan";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { activeLayerFallback, newWallLayer } from "./ActiveLayer";
import { refused, type ChangeHandler } from "./Changes";
import { drawingAid, liveValues, snapRadiusAt, type ConnectedPoint } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { TOOL_PRESETS_DIALOG, useToolPresetsDialog } from "./ObjectSettingsDialog";
import { usePointerField, type PointerField } from "./PointerField";
import { useSessionSetting } from "./SessionSettings";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { wallUnder } from "./Track";
import { angleText, lengthSymbol, lengthText, lengthWithSymbol, useUnits } from "./Units";
import {
  WALL_METHOD,
  nextSegmentStep,
  pendingPiece,
  wallMethod,
  type PlannedWall,
  type PlannedWalls,
  type WallMethod,
  type WallMethodContext,
  type WallSegment,
} from "./WallMethods";

export type { PointerField } from "./PointerField";
export type { WallMethod, WallSegment } from "./WallMethods";

/** What the wall tool gives the tools of the floor plan. */
export interface WallTool {
  /**
   * The preview: the axes of the walls being drawn, the last one up to the pointer, e.g.
   * the four of a Rechteck.
   */
  readonly preview: readonly PreviewShape[];
  /** While the tool is on, what the hint text says: the start values and the next step. */
  readonly hint: string | null;
  /**
   * While a wall is being drawn, its length and angle up to the pointer as text for the
   * status bar (Live-Anzeige), e.g. „3.50 m · 90.0°“, or radius and arc angle of an arc,
   * e.g. „2.00 m · -90.0°“; `null` otherwise.
   */
  readonly live: string | null;
  /**
   * While a wall is being drawn and a length is typed, the Eingabefeld am Zeiger (see
   * {@link PointerField}); `null` otherwise.
   */
  readonly field: PointerField | null;
  /**
   * While a wall is being drawn, types a length in metres into the field „Länge“ of its
   * tracker, which opens with it, e.g. the value of „Messen“ laid over the tool (#164); Enter
   * there sets the point as after typing it. `null` without a first point: then the tool takes
   * no value.
   */
  readonly takeLength: ((metres: number) => void) | null;
  /** Whether a wall is being drawn: from its first point until it is created or cancelled. */
  readonly drawing: boolean;
  /** Hands the tool the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Hands the tool a double click in the viewport, which ends a Polywand. */
  readonly onDoubleClick: () => void;
  /** Drops every point of the walls being drawn. Whether there was one. */
  readonly cancel: () => boolean;
  /** The Konstruktionsmethode the next walls are drawn with. */
  readonly method: WallMethod;
  /** Chooses the method of the next walls, for the session; it drops the points set so far. */
  readonly chooseMethod: (method: WallMethod) => void;
  /**
   * While a Polywand is being drawn, the Segmentart of its next piece, which the palette
   * „Segment“ shows (#202): „Gerade“ at its first point, then as chosen; `null` otherwise.
   */
  readonly segment: WallSegment | null;
  /** Chooses the Segmentart of the next pieces of the Polywand being drawn. */
  readonly chooseSegment: (segment: WallSegment) => void;
  /** Loads the Werkzeug-Voreinstellungen anew, e.g. after they were saved. */
  readonly reloadPresets: () => void;
  /** The Werkzeug-Voreinstellungen the next wall takes, once loaded; `null` before. */
  readonly presets: WallPresets | null;
  /**
   * The Layer the next wall takes instead of that of the presets: with the switch „Neue
   * Bauteile auf die aktive Ebene“ on, the active Layer (#177); `null` with it off, or while
   * the presets load.
   */
  readonly activeLayer: string | null;
  /**
   * Saves `settings` into the Werkzeug-Voreinstellungen (`saveToolPresets`, no change to the
   * project and no Undo Step) and, once saved, loads them anew; resolves with the answer of
   * `saveToolPresets` once the new presets are shown.
   */
  readonly savePresets: (settings: ParameterSetting[]) => Promise<Result<null, ErrorMessage>>;
}

/** The presets of the wall and the parameter list, which names their Assemblies. */
export interface WallPresets {
  readonly parameters: readonly ParameterSetting[];
  readonly list: readonly ParameterDefinition[];
}

/**
 * The wall tool of the floor plan of the Storey `storeyId`, outside the viewport: while
 * `active`, it turns clicks into walls through `BackendClient`, by the Konstruktionsmethode
 * `method` (see {@link WALL_METHODS}), which `onMethodChange` changes for the session. Which
 * tool is on, and the keys but Enter and Backspace, are up to the tools of the floor plan
 * (see `useTools`).
 *
 * Its states: ready → first point → … → walls → ready again; it stays on after them. With
 * „Einzeln“ the second click makes one wall, „Wand anlegen“. With „Polywand“ each click sets
 * the next point; a double click or Enter ends the chain at the last point, a click on its
 * first point (within the snap radius, from the third point on) closes it, Backspace takes
 * back the last point and Escape the whole chain; each piece is of the Segmentart chosen for
 * it (see {@link WallTool.segment}, {@link WALL_SEGMENTS}), straight or an arc. With „Rechteck“ the second click is the
 * opposite corner of four walls along the axes of the plan. With „Gedrehtes Rechteck“ two
 * clicks set one side and the third its depth, at right angles to the side as far as the
 * click lies from it (to its left or right); from the side on, the tracker goes out at right
 * angles to it and the live display shows the depth. The arcs make one wall with the arc
 * angle of their method as the parameter `arcAngle`: „Bogen: Mitte und Radius“ from the
 * centre, the start and the end, following the way the pointer goes round the centre, „Bogen:
 * drei Punkte“ through the start, a point on the arc and the end, and „Bogen: tangential“ from
 * a wall end, which it refuses elsewhere with the hint „Tangentialer Bogen beginnt an einem
 * Wandende.“, on in the direction of that wall; the preview shows the arc and the live display
 * radius and arc angle. The hint names the points as the method does („Mittelpunkt
 * klicken.“). Several walls go to the backend
 * as one change, „Wände anlegen“ (`createWalls`), connected end to start; the start of an
 * open chain and its end are connected to the walls there like a single wall. Both points are rounded to millimetres, unless the pointer is within the
 * snap radius of an end of one of `walls` (see {@link drawingAid}): then the point is
 * exactly that end, the preview shows it with the snap marker of the drawing aid, before the
 * first point too, and the new wall is connected there to that end
 * and the ends already connected to it (Verknüpfung). While a wall is being drawn, the
 * drawing aid gives its length and angle up to the point set (Live-Anzeige), as a label at
 * that point in the preview and as {@link WallTool.live} for the status bar. Within the
 * snap radius of the reference line of a wall, between its ends, the point lies exactly on
 * the line, and the new wall is connected there to the body of that wall (T). Beside both,
 * the direction from the first point snaps onto the axes of the plan and onto straight
 * walls, parallel or at right angles, with a guide line, unless Alt is held
 * (Winkel-Einrasten, see {@link drawingAid}). Every wall gets the Storey
 * `storeyId` and the Werkzeug-Voreinstellungen of the wall as its parameters, which the tool loads
 * whenever it is switched on, with {@link WallTool.reloadPresets} and after
 * {@link WallTool.savePresets}; with the switch „Neue Bauteile auf die aktive Ebene“ of `aids`
 * on, the active Layer instead of theirs (#177, see {@link WallTool.activeLayer}), or the
 * first Layer with a notice naming the active one once it is deleted; its hint
 * names their
 * thickness or Assembly and height in the units of the project. The answer of the backend
 * goes to `handleChange`, so the new wall appears at once, and a wall the kernel blocks, a
 * preset that fell back, or an error of the backend, shows its message.
 *
 * While a wall is being drawn, typing a digit, a minus or a bracket outside any input field
 * opens the Eingabefeld am Zeiger ({@link WallTool.field}) with that key as the length; Tab
 * goes to the angle. The end point lies at the typed length from the first point, in the
 * typed angle or, without one, in the direction of the pointer; the preview and the
 * Live-Anzeige show it at once. Lying on a wall end (or the middle or the reference line of a
 * wall) within 1 mm, it snaps there like a click (see {@link usePointerField}). Enter creates
 * the wall like a click, unless a value is no number or the length is 0: then that field is
 * marked and nothing is created. Escape closes the field only, and the wall hangs on at the
 * pointer. A measured length comes into the field the same way ({@link WallTool.takeLength}),
 * e.g. from „Messen“ laid over the tool while it is not `active`, which keeps its points.
 */
export function useWallTool({
  active,
  storeyId,
  walls,
  aids,
  handleChange,
  method,
  onMethodChange,
}: {
  active: boolean;
  storeyId: string;
  /** The walls of the Storey, whose ends the points snap to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  handleChange: ChangeHandler;
  /** The Konstruktionsmethode, which the caller keeps for the session. */
  method: WallMethod;
  onMethodChange: (method: WallMethod) => void;
}): WallTool {
  const backend = useBackend();
  const activity = useBackendActivity();
  const units = useUnits();
  const rule = wallMethod(method);
  // The points of the walls being drawn, the last one the origin of the next, and the
  // pointer since.
  const [points, setPoints] = useState<readonly ConnectedPoint[]>([]);
  const last = points.at(-1) ?? null;
  // For a Polywand, the Segmentart each point was set with (see `WallMethodContext.segments`),
  // so that Backspace takes it back with the point, and the one of the next piece (#202).
  const [segments, setSegments] = useState<readonly WallSegment[]>([]);
  const [segment, setSegment] = useState<WallSegment>("straight");
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The walls the method made for the pointer as it last moved since the last point, which
  // an arc round its centre follows; and why the last first point was refused, until one is
  // set or the pointer is at one the method takes.
  const [pointerWalls, setPointerWalls] = useState<PlannedWalls | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker, and its live display.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  // The last pointer, for the drawing aid once a typed wall is created.
  const lastPointer = useRef<ViewportPointer | null>(null);
  const drawing = last !== null;
  const [reloads, setReloads] = useState(0);
  const [presets, setPresets] = useState<WallPresets | null>(null);
  // The presets being loaded, which the next wall waits for.
  const loading = useRef<Promise<WallPresets> | null>(null);
  // The presets once loaded, until they are loaded anew.
  const loadedPresets = useRef<WallPresets | null>(null);

  useEffect(() => {
    if (!active) {
      return;
    }
    let current = true;
    const load = loadPresets(backend);
    loading.current = load;
    loadedPresets.current = null;
    void load.then((loaded) => {
      if (current) {
        loadedPresets.current = loaded;
        setPresets(loaded);
      }
    });
    return () => {
      current = false;
    };
  }, [active, reloads, backend]);

  const cancel = () => {
    setPoints([]);
    setSegments([]);
    setSegment("straight");
    setPointer(null);
    setPointerWalls(null);
    setRefusal(null);
    typing.close();
    // Without a first point, the angle snap does not show.
    setAidPreview((shapes) => shapes.filter((shape) => shape.kind !== "guideLine"));
    return drawing;
  };

  // Switched off, the tool shows nothing at the pointer.
  useEffect(() => {
    if (!active) {
      setAidPreview([]);
    }
  }, [active]);

  // The tracker; Enter sets the first point or creates the wall like a click at the typed point.
  const typing = usePointerField({
    active,
    origin: active && last !== null ? last.point : null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => add(typed.point),
  });
  const { typed, field } = typing;

  // The point at the pointer is set with the Segmentart chosen now.
  const context: WallMethodContext = {
    walls,
    previous: pointerWalls,
    segments: [...segments, segment],
  };
  // The end point the typed values set stands for the pointer in the preview.
  const at = typed?.point.point ?? pointer;
  // The walls of the method up to the pointer, for the preview and the live display.
  const planned = useMemo(
    () =>
      points.length === 0 || at === null
        ? null
        : rule.walls([...points, { point: at, connections: [] }], false, {
            walls,
            previous: pointerWalls,
            segments: [...segments, segment],
          }),
    [points, at, rule, walls, pointerWalls, segments, segment],
  );
  // Radius and arc angle of the arc up to the pointer, e.g. „2.00 m · -90.0°“; `null` for a
  // straight wall, and for a piece of a chain not complete yet.
  const arcLive = useMemo(() => {
    const wall = planned?.pending ? undefined : planned?.walls.at(-1);
    if (wall?.arcAngle === undefined) {
      return null;
    }
    const arc = axisArc({
      axis: [
        [wall.start.point.x, wall.start.point.y],
        [wall.end.point.x, wall.end.point.y],
      ],
      arcAngle: wall.arcAngle,
    });
    return arc === null
      ? null
      : `${lengthWithSymbol(arc.radius, units)} · ${angleText(wall.arcAngle, units)}°`;
  }, [planned, units]);

  const startValues = presets === null ? "Wand" : `Wand: ${startValuesText(presets, units)}`;
  // A chain (Polywand) has no last point; the other methods end with their number of points.
  const chain = rule.points === null;
  const ends = rule.points !== null && points.length + 1 >= rule.points;
  // What to click first, and next: as the method says, e.g. „Mittelpunkt“, else the end
  // point or the next one.
  const first = rule.first ?? "Anfangspunkt";
  const next = rule.steps?.[points.length - 1] ?? (ends ? "Endpunkt" : "Nächsten Punkt");
  const enter = !drawing
    ? `Enter setzt den ${first}`
    : !ends
      ? "Enter setzt den nächsten Punkt"
      : planned?.walls.length === 1
        ? "Enter legt die Wand an"
        : "Enter legt die Wände an";
  const step = chain
    ? `${nextSegmentStep(segments, segment)} klicken; Doppelklick oder Enter beendet, Klick auf den ersten Punkt schließt, Backspace nimmt den letzten Punkt zurück, Escape bricht ab.`
    : method === "rectangle"
      ? "Gegenüberliegende Ecke klicken, Escape bricht ab."
      : `${next} klicken, Escape bricht ab.`;
  const hint = !active
    ? null
    : field !== null
      ? `${startValues}. ${enter}, Tab wechselt das Feld, Escape schließt das Feld.`
      : drawing
        ? `${startValues}. ${step}`
        : refusal !== null
          ? `${startValues}. ${refusal}.`
          : `${startValues}. ${first} klicken.`;

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    lastPointer.current = event;
    const aid = drawingAid({ pointer: event, walls, origin: last?.point, aids, units });
    // Back on the first point, a Polywand of three points or more closes.
    const closing = closesOn(event);
    // Where the method moves the point, e.g. the depth of a Gedrehtes Rechteck, with length
    // and angle up to there.
    const moved =
      last === null ? null : (rule.nextPoint?.(points, aid.point.point, context) ?? null);
    const movedLive = moved === null || last === null ? null : liveValues(last.point, moved, units);
    const point = closing ?? (moved === null ? aid.point : { point: moved, connections: [] });
    setAidPreview(
      closing !== null
        ? [{ kind: "snapMarker", snap: "endpoint", point: closing.point, text: "Zug schließen" }]
        : moved === null || movedLive === null
          ? aid.preview
          : [
              ...aid.preview.filter((shape) => shape.kind !== "label"),
              { kind: "label", point: moved, text: movedLive.text },
            ],
    );
    setLive(movedLive?.text ?? aid.live?.text ?? null);
    if (event.kind === "move") {
      setPointer(point.point);
      if (points.length === 0) {
        // At a point the method takes as its first, its refusal goes.
        if ((rule.refusesStart?.(point) ?? null) === null) {
          setRefusal(null);
        }
      } else {
        setPointerWalls(rule.walls([...points, point], false, context));
      }
      return;
    }
    if (closing !== null) {
      finish(points, true);
      return;
    }
    add(point);
  };

  /**
   * The first point, if the Polywand has three points or more and `event` lies on it,
   * within the snap radius; `null` otherwise.
   */
  const closesOn = (event: ViewportPointer): ConnectedPoint | null => {
    const first = points[0];
    if (!chain || points.length < 3 || first === undefined) {
      return null;
    }
    const radius = snapRadiusAt(aids.environment, event.pixelsPerMetre);
    return distance(event.point, first.point) <= radius ? first : null;
  };

  /**
   * Sets `point` as the next point; the tracker closes. With as many points as the method
   * takes, its walls go to the backend. A point of a chain on the last one adds nothing, as
   * the clicks of a double click; a first point the method refuses neither, and the hint
   * says why.
   */
  const add = (point: ConnectedPoint) => {
    typing.close();
    if (chain && last !== null && samePoint(last.point, point.point)) {
      return;
    }
    const startRefusal = points.length === 0 ? (rule.refusesStart?.(point) ?? null) : null;
    setRefusal(startRefusal);
    if (startRefusal !== null) {
      return;
    }
    const added = [...points, point];
    if (rule.points !== null && added.length >= rule.points) {
      finish(added, false);
      return;
    }
    setPoints(added);
    setSegments([...segments, segment]);
    setPointer(point.point);
    setPointerWalls(null);
  };

  /**
   * Creates the walls of the method through `ended`, a closed chain with `closed`. Ready for
   * the next walls at once, while the backend creates these: without a first point, the
   * angle snap does not show.
   */
  const finish = (ended: readonly ConnectedPoint[], closed: boolean) => {
    setPoints([]);
    setSegments([]);
    setSegment("straight");
    setPointer(null);
    setPointerWalls(null);
    typing.close();
    const lastEvent = lastPointer.current;
    setAidPreview(lastEvent === null ? [] : drawingAid({ pointer: lastEvent, walls, aids }).preview);
    const made = rule.walls(ended, closed, context);
    if (made.walls.length > 0) {
      // It reads the presets first: a Rückgängig sent meanwhile comes after the walls.
      void activity.inOrder((inTurn) => createWallsOf(inTurn, made));
    }
  };
  const createWallsOf = async (
    backend: BackendClient,
    { walls: made, chain: madeChain }: PlannedWalls,
  ) => {
    const loaded = loadedPresets.current ?? (await (loading.current ?? loadPresets(backend)));
    let layer = newWallLayer(aids, loaded.list);
    let notice: string | null = null;
    if (layer !== null) {
      // The active Layer may be deleted since the list was loaded (#177).
      const current = await backend.parameterList("wall");
      if (current.status === "ok") {
        ({ layer, notice } = activeLayerFallback(layer, loaded.list, current.data, made.length));
      }
    }
    const sent = made.map((wall) => newWall(storeyId, wall, loaded, layer));
    const result =
      sent.length === 1
        ? await backend.createWall(sent[0])
        : await backend.createWalls(sent, madeChain);
    handleChange(
      notice === null || result.status === "error"
        ? result
        : {
            ...result,
            data: {
              ...result.data,
              notice: [notice, result.data.notice].filter((text) => text != null).join(" "),
            },
          },
    );
  };

  /** Ends a chain of two points or more at its last point; whether it did. */
  const end = (): boolean => {
    if (!active || !chain || points.length < 2) {
      return false;
    }
    // In the first moment of a long action the chain stays (#502); a click never gets here.
    if (refused(activity.refusal(), handleChange)) {
      return false;
    }
    finish(points, false);
    return true;
  };
  // Only while a chain is being drawn, so that Enter goes to a focused button otherwise.
  useShortcuts(
    active && chain && drawing
      ? {
          Enter: () => {
            end();
          },
          // The last point goes with the Segmentart it was set with; back in a piece not
          // complete, e.g. an arc after its end, that piece is drawn on in its Segmentart. An
          // empty chain starts anew with Gerade, as after Escape.
          Backspace: () => {
            const kept = segments.slice(0, -1);
            setPoints(points.slice(0, -1));
            setSegments(kept);
            setSegment(
              kept.length === 0 ? "straight" : (pendingPiece(kept)?.segment ?? segment),
            );
            setPointerWalls(null);
          },
        }
      : {},
  );

  const endPreview = typed?.preview ?? aidPreview;
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(planned?.walls ?? []).map(
        ({ start, end: to, arcAngle }): PreviewShape => ({
          kind: "line",
          start: start.point,
          end: to.point,
          ...(arcAngle ? { arcAngle } : {}),
        }),
      ),
      ...(planned?.guides ?? []).map(
        ({ start, end: to }): PreviewShape => ({ kind: "line", start, end: to }),
      ),
      // Length and angle only while a wall is being drawn; radius and arc angle of an arc.
      ...endPreview.filter((shape) => (drawing && arcLive === null) || shape.kind !== "label"),
      ...(arcLive === null || at === null
        ? []
        : [{ kind: "label", point: at, text: arcLive } as const]),
    ],
    [planned, endPreview, drawing, arcLive, at],
  );
  return {
    preview,
    hint,
    live: drawing && active ? (arcLive ?? typed?.live?.text ?? live) : null,
    field,
    takeLength: drawing ? (metres) => typing.open("length", lengthText(metres, units)) : null,
    drawing,
    onPointer,
    onDoubleClick: () => {
      end();
    },
    cancel,
    method,
    // A chain begun with another method would not fit the new one.
    chooseMethod: (next) => {
      cancel();
      onMethodChange(next);
    },
    segment: active && chain && drawing ? segment : null,
    // Another Segmentart in the middle of a piece, e.g. an arc with its centre set, drops the
    // points set of that piece: it is drawn anew from the last point of the chain (#203).
    chooseSegment: (next) => {
      const piece = next === segment ? null : pendingPiece(segments);
      if (piece !== null) {
        setPoints(points.slice(0, -piece.set));
        setSegments(segments.slice(0, -piece.set));
      }
      setSegment(next);
      setPointerWalls(null);
    },
    reloadPresets: () => setReloads((count) => count + 1),
    presets,
    activeLayer: presets === null ? null : newWallLayer(aids, presets.list),
    savePresets: async (settings) => {
      const saved = await backend.saveToolPresets("wall", settings);
      if (saved.status === "ok") {
        const load = loadPresets(backend);
        loading.current = load;
        loadedPresets.current = null;
        const loaded = await load;
        if (loading.current === load) {
          loadedPresets.current = loaded;
        }
        setPresets(loaded);
      }
      return saved;
    },
  };
}

/**
 * The tool „Wand“ of the Tool Registry (see {@link useWallTool}), whose Konstruktionsmethode
 * holds for the session ({@link WALL_METHOD}; a new one comes from the infobox, #201).
 * Switching it on clears the selection. Before the first point of a wall, Alt+Klick on a wall
 * is the Pipette (Strg+Alt+Klick the Spritze), as in Archicad, and sets no point; beside every
 * wall and once a wall is being drawn, Alt only turns off the point snap. Its
 * Werkzeug-Voreinstellungen open with the action „Werkzeug-Voreinstellungen“ of the menu
 * „Einstellungen“, with a double click on its action and with Strg+T without a selection while
 * it is on; once saved, the tool loads them anew and the Spritze may give them.
 */
export const WALL_TOOL = {
  id: "wall",
  action: { id: "wall-tool", label: "Wand", title: "Wand (W)", icon: "wall" },
  shortcut: "W",
  changesProject: true,
  use: useWallInstance,
} as const satisfies ToolDescription;

function useWallInstance({
  storeyId,
  scene,
  aids,
  handleChange,
  selection,
  on,
  active,
  edits,
  eyedropper,
  clearTrack,
}: ToolContext): ToolInstance {
  const toolPresets = useToolPresetsDialog();
  const [method, setMethod] = useSessionSetting(WALL_METHOD);
  const tool = useWallTool({
    active,
    storeyId,
    walls: scene.walls,
    aids,
    handleChange,
    method,
    onMethodChange: setMethod,
  });
  const openPresets = () =>
    toolPresets("wall", () => {
      tool.reloadPresets();
      eyedropper.markPickedUp();
    });
  useAction({
    id: TOOL_PRESETS_DIALOG,
    label: "Werkzeug-Voreinstellungen",
    menu: "settings",
    title: "Startwerte neuer Wände",
    run: () => {
      edits.cancel();
      openPresets();
    },
  });
  return {
    active,
    preview: tool.preview,
    hint: tool.hint,
    live: tool.live,
    field: tool.field,
    infobox: [],
    palette:
      on && tool.segment !== null ? { chosen: tool.segment, choose: tool.chooseSegment } : null,
    // What a click would do on the wall under the pointer, as the last move reported it.
    pointerTool:
      active && !tool.drawing ? eyedropper.actionFor(eyedropper.wallUnderPointer) : null,
    onPointer: (pointer) => {
      const picksUp = active && !tool.drawing && pointer.kind === "click";
      const picked =
        picksUp && pointer.alt ? (wallUnder(pointer.point, 0, scene.walls, true) ?? null) : null;
      if (picked === null || !eyedropper.onPick(picked, pointer)) {
        tool.onPointer(pointer);
      }
    },
    onDoublePick: () => tool.onDoubleClick(),
    escape: () => clearTrack() || tool.cancel(),
    cancel: tool.cancel,
    start: () => {
      selection.clear();
    },
    presets: {
      presets: tool.presets,
      savePresets: tool.savePresets,
      method: tool.method,
      chooseMethod: tool.chooseMethod,
      activeLayer: tool.activeLayer,
      open: openPresets,
    },
    takeLength: tool.takeLength,
  };
}

/**
 * The new wall `wall` on `storeyId` with the presets `loaded`, as sent; its arc angle is that
 * of its method, never one of the presets (none for 0 or none, straight): one the Pipette took
 * from an arc wall would bend every wall of „Einzeln“ or „Rechteck“ (#329). With the active
 * Layer `layer` (#177) it has that one instead of the presets' (`null`: theirs).
 */
function newWall(
  storeyId: string,
  { start, end, arcAngle }: PlannedWall,
  loaded: WallPresets,
  layer: string | null,
): NewWall {
  const arced = [
    ...loaded.parameters.filter(({ key }) => key !== "arcAngle"),
    ...(arcAngle === undefined || arcAngle === 0 ? [] : [{ key: "arcAngle", value: arcAngle }]),
  ];
  const parameters =
    layer === null
      ? arced
      : [...arced.filter(({ key }) => key !== "layerRef"), { key: "layerRef", value: layer }];
  return {
    baseStorey: storeyId,
    start: [start.point.x, start.point.y],
    end: [end.point.x, end.point.y],
    parameters: [...parameters],
    connections: {
      start: [...start.connections],
      end: [...end.connections],
      ...(start.bodies?.length ? { startOnBody: [...start.bodies] } : {}),
      ...(end.bodies?.length ? { endOnBody: [...end.bodies] } : {}),
    },
  };
}

/**
 * The presets of the wall and its parameter list from `backend`; none if the backend has
 * none, so the kernel decides.
 */
async function loadPresets(backend: BackendClient): Promise<WallPresets> {
  const [parameters, list] = await Promise.all([
    backend.toolPresets("wall"),
    backend.parameterList("wall"),
  ]);
  return {
    parameters: parameters.status === "ok" ? parameters.data : [],
    list: list.status === "ok" ? list.data : [],
  };
}

/**
 * The start values of the hint, e.g. „Dicke 0.24 m · Höhe 2.80 m“ or „Aufbau Innenwand ·
 * Höhe 2.80 m“, lengths in `units`.
 */
function startValuesText(presets: WallPresets, units: ProjectUnits): string {
  const value = (key: string) => presets.parameters.find((setting) => setting.key === key)?.value;
  const length = (key: string) => {
    const metres = value(key);
    return typeof metres === "number" ? `${lengthText(metres, units)} ${lengthSymbol(units)}` : "–";
  };
  let structure: string;
  if (value("structure") === "assembly") {
    const id = value("assemblyRef");
    const option = presets.list
      .find((parameter) => parameter.key === "assemblyRef")
      ?.options.find((candidate) => candidate.value === id);
    structure = `Aufbau ${option?.label ?? String(id ?? "–")}`;
  } else {
    structure = `Dicke ${length("thickness")}`;
  }
  return `${structure} · Höhe ${length("height")}`;
}
