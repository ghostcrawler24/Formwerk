/*
 * The drawing of the outline of a slab (#303, #304), shared by the tool *Decke* (`SLAB_TOOL` in
 * `SlabTool.ts`) and the Edit Actions „Polygon addieren“ and „Polygon abziehen“ (#310,
 * `SlabPolygonActions.ts`): the methods of the tool, the clicks that turn into the outline with
 * the drawing aid, the preview, the hint and the Eingabefeld am Zeiger. What is done with the
 * finished outline is the caller's: a new slab, a cut-out, or a polygon added to or taken from a
 * slab.
 */

import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackendActivity } from "../backend/BackendContext";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import { distance, samePoint } from "../plan/Plane";
import { bulgeOfArcAngle, type Vertex } from "../plan/Polygon";
import { roundCoordinate } from "../plan/WallPlan";
import { useHeldKey } from "../shortcuts/useHeldKey";
import { useShortcuts, type Letter } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { refused, type ChangeHandler } from "./Changes";
import { drawingAid, liveValues, snapRadiusAt, type ConnectedPoint } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { usePointerField, type PointerField } from "./PointerField";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import type { SegmentChoice } from "./ToolRegistry";
import { lengthText, useUnits } from "./Units";
import {
  nextSegmentStep,
  pendingPiece,
  wallMethod,
  type PlannedWall,
  type PlannedWalls,
  type WallMethodContext,
  type WallMethodRule,
  type WallSegment,
} from "./WallMethods";

/**
 * The methods of the tool *Decke* (#303), as the infobox field „Methode“ offers them:
 * „Polygon“ (point by point, closed on the first point, with a double click or Enter; each
 * piece straight or an arc as the palette „Segment“ says, #304), „Rechteck“ (two opposite
 * corners), „Gedrehtes Rechteck“ (a side, then its depth) and „Kreis“ (centre and radius,
 * #304). Each draws its outline with the rule of the wall method of the same shape (see
 * {@link WALL_METHODS}), with the same tracker and preview, the circle as two half arcs; the
 * outline is the start points of its walls, each with the bulge of its arc. „Zauberstab“ (#317)
 * draws nothing: a click into an area that walls enclose makes the slab of it (see
 * {@link MAGIC_WAND_KEY}).
 */
export type SlabMethod = "polygon" | "rectangle" | "rotatedRectangle" | "circle" | "magicWand";

/** The method of the tool *Decke*, for every tab and the session; not stored. */
export const SLAB_METHOD = sessionSetting<SlabMethod>("polygon");

/**
 * The key that, held down, makes a click of any method of the tool *Decke* the magic wand
 * (#317): Z for Zauberstab. The space bar stays „Ansicht verschieben“.
 */
export const MAGIC_WAND_KEY: Letter = "Z";

/** How a method of the tool *Decke* turns its points into walls along the outline. */
type SlabDrawing = Omit<WallMethodRule, "value" | "label" | "icon">;

/** A method of the tool *Decke* and the rule that draws its outline. */
interface SlabMethodRule {
  readonly value: SlabMethod;
  /** Its name in the infobox, e.g. „Polygon“. */
  readonly label: string;
  /** Its symbol in the infobox. */
  readonly icon: ActionIcon;
  /**
   * The rule whose walls run along the outline: a wall method's, or that of the circle; `null`
   * for the magic wand, which draws nothing.
   */
  readonly draws: SlabDrawing | null;
}

/**
 * The circle of „Kreis“ (#304): round the first point through the second, as two half arcs
 * from the second point to the one opposite and back, each turning counter-clockwise (arc
 * angle -180°, bulge 1), with the radius as a guide.
 */
const CIRCLE: SlabDrawing = {
  points: 2,
  first: "Mittelpunkt",
  steps: ["Radius"],
  walls: ([centre, rim]) => {
    if (centre === undefined || rim === undefined || samePoint(centre.point, rim.point)) {
      return { walls: [], chain: "closed" };
    }
    const opposite = {
      point: {
        x: roundCoordinate(2 * centre.point.x - rim.point.x),
        y: roundCoordinate(2 * centre.point.y - rim.point.y),
      },
      connections: [],
    };
    const start = { point: rim.point, connections: [] };
    return {
      walls: [
        { start, end: opposite, arcAngle: -180 },
        { start: opposite, end: start, arcAngle: -180 },
      ],
      chain: "closed",
      guides: [{ start: centre.point, end: rim.point }],
    };
  },
};

/** The rule of „Polygon“, which the magic wand keeps for the clicks without its key. */
const POLYGON: SlabDrawing = wallMethod("polywall");

/** The methods, in the order of the infobox; the first one is the start. */
export const SLAB_METHODS: readonly SlabMethodRule[] = [
  { value: "polygon", label: "Polygon", icon: "polygon", draws: POLYGON },
  { value: "rectangle", label: "Rechteck", icon: "rectangle", draws: wallMethod("rectangle") },
  {
    value: "rotatedRectangle",
    label: "Gedrehtes Rechteck",
    icon: "rotated-rectangle",
    draws: wallMethod("rotatedRectangle"),
  },
  { value: "circle", label: "Kreis", icon: "circle", draws: CIRCLE },
  { value: "magicWand", label: "Zauberstab", icon: "magic-wand", draws: null },
];

/** What {@link useSlabDrawing} takes. */
export interface SlabDrawingOptions {
  /** The walls of the Storey of the view, which the points snap to. */
  readonly walls: readonly SceneWall[];
  readonly aids: InputAids;
  /** Whether the drawing takes clicks. */
  readonly active: boolean;
  /** Clears the kept points of the track, the first step of Escape; missing without a track. */
  readonly clearTrack?: () => boolean;
  /** The start of the hint, e.g. „Decke: Dicke 0.25 m“; `null` for none. */
  readonly startValues: string | null;
  /** Takes the reason why an outline cannot be closed now, while a long action runs (#502). */
  readonly handleChange: ChangeHandler;
  /** Takes the outline of a finished drawing, each point with the bulge of its piece. */
  readonly onFinished: (outline: Vertex[]) => void;
  /**
   * Takes the click of the magic wand (#317): with the method „Zauberstab“, or with
   * {@link MAGIC_WAND_KEY} held down before the first point. Missing where there is no magic
   * wand: then the field „Methode“ does not offer it, and „Zauberstab“ draws as „Polygon“.
   */
  readonly onWand?: (point: ProjectPoint) => void;
}

/** What {@link useSlabDrawing} gives the tool or the Edit Action. */
export interface SlabDrawingState {
  /** The field „Methode“ of the infobox. */
  readonly methodField: InfoboxField;
  readonly preview: readonly PreviewShape[];
  readonly hint: string | null;
  /** Length and angle of the piece being drawn; `null` before the first point. */
  readonly live: string | null;
  readonly field: PointerField | null;
  /** The palette „Segment“ of a polygon being drawn; `null` otherwise. */
  readonly palette: SegmentChoice | null;
  /** Whether a first point is set. */
  readonly drawing: boolean;
  /** Whether a click is the magic wand (see {@link SlabDrawingOptions.onWand}). */
  readonly wand: boolean;
  /** Whether the method „Zauberstab“ is chosen or its key is held down, with `onWand`. */
  readonly wandShown: boolean;
  readonly onPointer: (event: ViewportPointer) => void;
  /** Closes the polygon at its last point once it has three; whether it did. */
  readonly close: () => boolean;
  /** Escape: the kept points of the track, else the outline begun. */
  readonly escape: () => boolean;
  /** Takes back the whole outline begun. Whether there was one. */
  readonly cancel: () => boolean;
  /** Types a length into the Eingabefeld am Zeiger, while drawing. */
  readonly takeLength: ((metres: number) => void) | null;
}

/**
 * The drawing of an outline with the method of the infobox (see {@link SLAB_METHODS}), while
 * `options.active`: a polygon closes with a click on its first point (from the third point on),
 * with Enter or a double click (`close`), and from its first point on, the palette „Segment“
 * chooses the kind of the next piece (see {@link WALL_SEGMENTS}). Backspace takes back the last
 * point. Rechteck and Kreis end with their second click, Gedrehtes Rechteck with its third. The
 * points snap like those of the wall tool, and the preview shows the edges up to the pointer.
 * Points are rounded to 1e-9 m. A finished outline goes to `options.onFinished`.
 */
export function useSlabDrawing({
  walls,
  aids,
  active,
  clearTrack,
  startValues,
  handleChange,
  onFinished,
  onWand,
}: SlabDrawingOptions): SlabDrawingState {
  const activity = useBackendActivity();
  const units = useUnits();
  const [method, setMethod] = useSessionSetting(SLAB_METHOD);
  const slabRule = SLAB_METHODS.find((rule) => rule.value === method) ?? SLAB_METHODS[0];
  const rule = slabRule.draws ?? POLYGON;
  const held = useHeldKey(MAGIC_WAND_KEY, active && onWand !== undefined);
  // The points set so far, and the pointer since.
  const [points, setPoints] = useState<readonly ConnectedPoint[]>([]);
  // For a polygon, the Segmentart each point was set with (see `WallMethodContext.segments`),
  // so that Backspace takes it back with the point, and the one of the next piece (#304).
  const [segments, setSegments] = useState<readonly WallSegment[]>([]);
  const [segment, setSegment] = useState<WallSegment>("straight");
  // The walls the method made for the pointer as it last moved, which an arc round its centre
  // follows.
  const [pointerWalls, setPointerWalls] = useState<PlannedWalls | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const last = points.at(-1) ?? null;
  const drawing = last !== null;
  // A click is the magic wand: its method, or its key held down before the first point.
  const wandShown = onWand !== undefined && (slabRule.draws === null || held);
  const wand = wandShown && !drawing;
  const chain = rule.points === null;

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
  const context = useMemo(
    (): WallMethodContext => ({ walls, previous: pointerWalls, segments: [...segments, segment] }),
    [walls, pointerWalls, segments, segment],
  );
  const at = typed?.point.point ?? pointer;
  // The edges of the outline up to the pointer, for the preview.
  const planned = useMemo(
    () =>
      points.length === 0 || at === null
        ? null
        : rule.walls([...points, { point: at, connections: [] }], false, context),
    [points, at, rule, context],
  );

  /** Drops the points drawn so far, as a cancel and the finished outline do. */
  const reset = () => {
    setPoints([]);
    setSegments([]);
    setSegment("straight");
    setPointerWalls(null);
    setPointer(null);
    typing.close();
  };

  const cancel = () => {
    reset();
    setAidPreview((shapes) => shapes.filter((shape) => shape.kind !== "guideLine"));
    return drawing;
  };

  /** The first point, if the polygon has three points or more and `event` lies on it. */
  const closesOn = (event: ViewportPointer): ConnectedPoint | null => {
    const first = points[0];
    if (!chain || points.length < 3 || first === undefined) {
      return null;
    }
    const radius = snapRadiusAt(aids.environment, event.pixelsPerMetre);
    return distance(event.point, first.point) <= radius ? first : null;
  };

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    if (wand) {
      setAidPreview([]);
      setLive(null);
      if (event.kind !== "move") {
        onWand?.(event.point);
      }
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: last?.point, aids, units });
    const closing = closesOn(event);
    const moved = last === null ? null : (rule.nextPoint?.(points, aid.point.point, context) ?? null);
    const movedLive = moved === null || last === null ? null : liveValues(last.point, moved, units);
    const point = closing ?? (moved === null ? aid.point : { point: moved, connections: [] });
    setAidPreview(
      closing !== null
        ? [{ kind: "snapMarker", snap: "endpoint", point: closing.point, text: "Umriss schließen" }]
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
      if (points.length > 0) {
        setPointerWalls(rule.walls([...points, point], false, context));
      }
      return;
    }
    if (closing !== null) {
      finish(points);
      return;
    }
    add(point);
  };

  /** Sets `point` as the next point; with as many points as the method takes, the outline is done. */
  const add = (point: ConnectedPoint) => {
    typing.close();
    if (last !== null && samePoint(last.point, point.point)) {
      return;
    }
    const added = [...points, point];
    if (rule.points !== null && added.length >= rule.points) {
      finish(added);
      return;
    }
    setPoints(added);
    setSegments([...segments, segment]);
    setPointer(point.point);
    setPointerWalls(null);
  };

  const close = (): boolean => {
    if (!active || !chain || points.length < 3) {
      return false;
    }
    // In the first moment of a long action the outline stays (#502); a click never gets here.
    if (refused(activity.refusal(), handleChange)) {
      return false;
    }
    finish(points);
    return true;
  };

  /** Hands on the outline the method makes of `ended`, a polygon closed back to its first point. */
  const finish = (ended: readonly ConnectedPoint[]) => {
    reset();
    const outline = outlineOf(rule.walls(ended, true, context).walls);
    if (outline.length >= 2) {
      onFinished(outline);
    }
  };

  useShortcuts(
    active && chain && drawing
      ? {
          Enter: () => {
            close();
          },
          // The last point goes with the Segmentart it was set with; back in a piece not
          // complete, that piece is drawn on in its Segmentart, as with the Polywand.
          Backspace: () => {
            const kept = segments.slice(0, -1);
            setPoints(points.slice(0, -1));
            setSegments(kept);
            setSegment(kept.length === 0 ? "straight" : (pendingPiece(kept)?.segment ?? segment));
            setPointerWalls(null);
          },
        }
      : {},
  );

  // Another Segmentart in the middle of a piece, e.g. an arc with its centre set, drops the
  // points set of that piece, as with the Polywand.
  const chooseSegment = (next: WallSegment) => {
    const piece = next === segment ? null : pendingPiece(segments);
    if (piece !== null) {
      setPoints(points.slice(0, -piece.set));
      setSegments(segments.slice(0, -piece.set));
    }
    setSegment(next);
    setPointerWalls(null);
  };

  const ends = rule.points !== null && points.length + 1 >= rule.points;
  const next = rule.steps?.[points.length - 1] ?? (ends ? "Endpunkt" : "Nächsten Punkt");
  const step = chain
    ? `${nextSegmentStep(segments, segment)} klicken; Klick auf den ersten Punkt, Doppelklick oder Enter schließt den Umriss, Backspace nimmt den letzten Punkt zurück, Escape bricht ab.`
    : method === "rectangle"
      ? "Gegenüberliegende Ecke klicken, Escape bricht ab."
      : `${next} klicken, Escape bricht ab.`;
  const lead = startValues === null ? "" : `${startValues}. `;
  const hint = !active
    ? null
    : field !== null
      ? `${lead}Enter setzt den Punkt, Tab wechselt das Feld, Escape schließt das Feld.`
      : drawing
        ? `${lead}${step}`
        : `${lead}${rule.first ?? "Anfangspunkt"} klicken.`;

  const endPreview = typed?.preview ?? aidPreview;
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(planned?.walls ?? []).map(
        ({ start, end, arcAngle }): PreviewShape => ({
          kind: "line",
          start: start.point,
          end: end.point,
          ...(arcAngle ? { arcAngle } : {}),
        }),
      ),
      ...(planned?.guides ?? []).map(
        ({ start, end }): PreviewShape => ({ kind: "line", start, end }),
      ),
      ...endPreview.filter((shape) => drawing || shape.kind !== "label"),
    ],
    [planned, endPreview, drawing],
  );

  return {
    methodField: methodField(method, onWand !== undefined, (chosen) => {
      cancel();
      setMethod(chosen);
    }),
    preview,
    hint,
    live: drawing && active ? (typed?.live?.text ?? live) : null,
    field,
    palette: active && chain && drawing ? { chosen: segment, choose: chooseSegment } : null,
    drawing,
    wand,
    wandShown,
    onPointer,
    close,
    escape: () => (clearTrack?.() ?? false) || cancel(),
    cancel,
    takeLength: drawing ? (metres) => typing.open("length", lengthText(metres, units)) : null,
  };
}

/**
 * The outline along `walls`, a closed chain: the start of each wall with the bulge of its arc;
 * if the last wall does not end at the first start (a last piece not complete yet), its end
 * with a straight piece back. Rounded to 1e-9 m like the kernel.
 */
function outlineOf(walls: readonly PlannedWall[]): Vertex[] {
  const rounded = ({ x, y }: ProjectPoint): [number, number] => [
    roundCoordinate(x),
    roundCoordinate(y),
  ];
  const outline: Vertex[] = walls.map(({ start, arcAngle }) => ({
    point: rounded(start.point),
    bulge: bulgeOfArcAngle(arcAngle ?? 0),
  }));
  const [first, last] = [walls[0], walls.at(-1)];
  if (first !== undefined && last !== undefined && !samePoint(last.end.point, first.start.point)) {
    outline.push({ point: rounded(last.end.point), bulge: 0 });
  }
  return outline;
}

/**
 * The field „Methode“ of the tool *Decke*: a symbol button per method (see
 * {@link SLAB_METHODS}), `method` chosen; a new one goes to `onChoose`, for the session.
 * „Zauberstab“ only `withWand`.
 */
function methodField(
  method: SlabMethod,
  withWand: boolean,
  onChoose: (method: SlabMethod) => void,
): InfoboxField {
  return {
    kind: "choice",
    id: "slab-method",
    label: "Methode",
    value: method,
    options: SLAB_METHODS.filter(({ draws }) => withWand || draws !== null).map(
      ({ value, label, icon }) => ({ value, label, icon }),
    ),
    onChoose: (value) => {
      const chosen = SLAB_METHODS.find((rule) => rule.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

