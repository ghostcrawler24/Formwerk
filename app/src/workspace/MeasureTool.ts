import { useEffect, useMemo, useState } from "react";

import type { ProjectUnits, SceneWall } from "../backend/BackendClient";
import { useLayoutContract, type InfoboxField } from "../layout/contract";
import { distance } from "../plan/Plane";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, SnapKind, ViewportPointer } from "../viewport";
import {
  alongAndAcross,
  axisArc,
  axisLength,
  facesAcrossAxis,
  leftOfAxis,
  lineCrossing,
} from "../plan/WallPlan";
import { drawingAid } from "./DrawingAid";
import { userZero, type InputAids } from "./InputAids";
import {
  EMPTY_TEXTS,
  usePointerField,
  type PointerField,
  type TrackerReadout,
} from "./PointerField";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import {
  angleText,
  areaSymbol,
  areaText,
  directionDegrees,
  directionText,
  lengthSymbol,
  lengthText,
  lengthWithSymbol,
  useUnits,
} from "./Units";

/**
 * The reference (Bezug) a click on a wall is measured at: its reference line
 * (`"referenceLine"`), its inner or outer edge (`"inner"`, `"outer"`) or the middle of its
 * thickness (`"middle"`). Between two walls the inner edges face each other and the outer
 * ones face away; of a wall alone the inner edge is its left long face, seen from the start
 * of its axis, and the outer one its right long face.
 */
export type MeasureReference = "referenceLine" | "inner" | "outer" | "middle";

/**
 * The references in the order the field „Bezug“ of the infobox goes through them, each with
 * its name and the abbreviation the tracker shows for it (Kürzel).
 */
export const MEASURE_REFERENCES: readonly {
  readonly reference: MeasureReference;
  readonly name: string;
  readonly abbreviation: string;
}[] = [
  { reference: "referenceLine", name: "Bezugslinie", abbreviation: "BL" },
  { reference: "inner", name: "Innenkante", abbreviation: "IK" },
  { reference: "outer", name: "Außenkante", abbreviation: "AK" },
  { reference: "middle", name: "Mitte", abbreviation: "WM" },
];

/**
 * A measurement of walls (Wandmessung), by `kind`: of a wall along the line of its reference
 * (`"wall"`), or between two walls (`"between"`).
 */
export type WallMeasurement =
  | {
      readonly kind: "wall";
      /** The wall measured. */
      readonly wall: SceneWall;
      readonly reference: MeasureReference;
    }
  | {
      readonly kind: "between";
      readonly walls: readonly [SceneWall, SceneWall];
      /** The perpendicular distance of their references if they are parallel, else `null`. */
      readonly distance: number | null;
      /** The angle between them in degrees, in [0°, 90°]. */
      readonly angle: number;
      readonly reference: MeasureReference;
    };

/**
 * The tool „Messen“ lies over, called with M in the middle of it (#164): its name for the
 * hint, e.g. „Wand“; how it takes a measured length into the field „Länge“ of its tracker,
 * `null` while it takes none (without an origin); and how „Messen“ goes back to it.
 */
export interface MeasureOver {
  readonly name: string;
  readonly takeLength: ((metres: number) => void) | null;
  readonly back: () => void;
}

/** What the measure tool gives the tools of the floor plan. */
export interface MeasureTool {
  /**
   * The preview: the segments between the points and to the pointer as lines, from two
   * points the polygon through them and the pointer as a grey area, and the snap marker of
   * the drawing aid. No dimension lines.
   */
  readonly preview: readonly PreviewShape[];
  /** The walls of the measurement of walls, to show highlighted; none without one. */
  readonly highlighted: ReadonlySet<string>;
  /**
   * The tracker at the pointer while something is measured: of points the fields of the
   * segment to the pointer (read-only until a key opens it for typing) with „Summe“ and
   * „Fläche“ from two points; of walls their values only. `null` otherwise.
   */
  readonly field: PointerField | null;
  /** While the tool is on, what the hint text says: the next step. */
  readonly hint: string | null;
  /** While the tool is on, its field „Bezug“ of the infobox; none otherwise. */
  readonly infobox: readonly InfoboxField[];
  /** Hands the tool the pointer of the viewport, in project coordinates; its moves only. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /**
   * Hands the tool a click of the viewport: the ID of the component whose body it hits,
   * `null` beside every one, and the click.
   */
  readonly onPick: (entityId: string | null, pointer: ViewportPointer) => void;
  /** Ends the measurement: drops its points or its walls. Whether there was one. */
  readonly cancel: () => boolean;
}

/**
 * The measure tool (Messen) of the floor plan, outside the viewport, as in Archicad: it draws
 * no dimension lines and is wholly temporary (#163). While `active`, each click sets a point,
 * set by the drawing aid among `walls` (see {@link drawingAid}), which here also snaps onto
 * the long edges of the walls from outside their bodies (Fangart „Kante“), and begins a new
 * segment from it. The tracker at the pointer ({@link MeasureTool.field}) and the field
 * `measurement` of the status bar show length, angle, Δx and Δy of the segment from the last
 * point to the pointer, and from two points also the sum (Summe) of all segments, the one to
 * the pointer included, and the area (Fläche) of the polygon through the points and the
 * pointer (Gaussian shoelace formula, its amount, self-crossings unchecked), which the plan
 * shows as a grey area. Typing a digit, a minus or a bracket opens the tracker for typing
 * (see {@link usePointerField}); Enter sets the next point like a click. Backspace takes
 * back the last point; {@link MeasureTool.cancel} (Escape), switching the tool off and a
 * new tab end the measurement, and nothing of it stays.
 *
 * A click on the body of a wall before the first point that snaps to no point, or into the
 * body onto its reference line or another snap that gives way to the body (see
 * {@link measuresWall}), measures the wall instead, at the reference chosen in the field
 * „Bezug“ of the infobox (see {@link MEASURE_REFERENCES}), which stands there while the tool
 * is on: its length along the line of the reference (along the arc for an arc wall),
 * thickness, height, area (length × height, without openings until M5) and place (see
 * {@link measurementText}). Such a click right after one on another wall measures between
 * the two instead (see {@link betweenWalls}): the perpendicular distance of their references
 * if they are parallel, else the angle between them. A measurement of walls highlights its
 * walls and shows its values with the abbreviation of its reference only in the tracker and
 * the status bar.
 *
 * Laid `over` another tool (see {@link MeasureOver}), Enter ends the measurement and goes back
 * to that tool, which takes its value into the field „Länge“ of its tracker if it has an
 * origin: the sum of the segments, the one to the pointer included, which of one segment is
 * its length (#164). Without a length, e.g. before the first point or with walls measured,
 * Enter only goes back. Escape goes back without the value, which is up to the tools of the
 * floor plan, like the hint names.
 *
 * Measurements belong to the tool, not to the project: nothing of them goes through
 * `BackendClient`, into the history or into the Working Changes. Which tool is on, and the
 * other keys, are up to the tools of the floor plan (see `useTools`).
 */
export function useMeasureTool({
  active,
  walls,
  aids,
  onMeasured,
  over = null,
}: {
  active: boolean;
  /** The walls of the Storey, whose ends and reference lines the points snap to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  /** Called once walls are measured, the end of the tool (Abschluss). */
  onMeasured?: () => void;
  /** The tool „Messen“ lies over; `null` or missing while it is a tool of its own. */
  over?: MeasureOver | null;
}): MeasureTool {
  const contract = useLayoutContract();
  const units = useUnits();
  // The points set, and the pointer since the first.
  const [points, setPoints] = useState<readonly ProjectPoint[]>([]);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  // The reference of clicks on walls; it stays while the floor plan is open.
  const [reference, setReference] = useState<MeasureReference>("referenceLine");
  // The measurement of walls; a click on another wall after one alone measures between them.
  const [measured, setMeasured] = useState<WallMeasurement | null>(null);
  const last = points.at(-1) ?? null;

  const referenceIndex = MEASURE_REFERENCES.findIndex(
    (candidate) => candidate.reference === reference,
  );
  // While the tool is on, the reference is the field „Bezug“ of the infobox.
  const infobox: readonly InfoboxField[] = active
    ? [
        {
          kind: "cycle",
          id: "measure-reference",
          label: "Bezug",
          value: MEASURE_REFERENCES[referenceIndex].name,
          onNext: () =>
            setReference(
              MEASURE_REFERENCES[(referenceIndex + 1) % MEASURE_REFERENCES.length].reference,
            ),
        },
      ]
    : [];

  const addPoint = (point: ProjectPoint) => {
    setMeasured(null);
    setPoints((set) => [...set, point]);
    setPointer(point);
  };
  const typing = usePointerField({
    active,
    origin: last,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      typing.close();
      addPoint(typed.point.point);
    },
  });

  const cancel = () => {
    setPoints([]);
    setPointer(null);
    setMeasured(null);
    typing.close();
    return points.length > 0 || measured !== null;
  };

  // Switched off, the tool drops its measurement and shows nothing.
  useEffect(() => {
    if (!active) {
      setPoints([]);
      setPointer(null);
      setAidPreview([]);
      setMeasured(null);
    }
  }, [active]);

  // Backspace takes back the last point, before it deletes anything selected.
  useShortcuts(
    active && points.length > 0
      ? {
          Backspace: () => {
            typing.close();
            setPoints((set) => set.slice(0, -1));
            if (points.length === 1) {
              setPointer(null);
            }
          },
        }
      : {},
    { overriding: true },
  );

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: last ?? undefined, aids, edges: true });
    setAidPreview(aid.preview);
    if (event.kind === "move" && last !== null) {
      setPointer(aid.point.point);
    }
  };

  const onPick = (entityId: string | null, event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: last ?? undefined, aids, edges: true });
    const wall = walls.find((candidate) => candidate.entityId === entityId);
    if (last === null && wall !== undefined && measuresWall(wall, event.point, aid.snap)) {
      setMeasured(
        measured?.kind === "wall" && measured.wall.entityId !== wall.entityId
          ? betweenWalls(measured.wall, wall, reference)
          : { kind: "wall", wall, reference },
      );
      onMeasured?.();
      return;
    }
    addPoint(aid.point.point);
  };

  // The end of the segment begun: the typed point, else the pointer.
  const end = last === null ? null : (typing.typed?.point.point ?? pointer ?? last);
  const chain = useMemo(
    (): readonly ProjectPoint[] => (end === null ? points : [...points, end]),
    [points, end],
  );
  const values = last === null || end === null ? null : chainValues(chain);
  // What Enter hands on to the tool beneath: the sum, of one segment its length.
  const value = values === null || values.sum === 0 ? null : values.sum;
  const takesValue = over?.takeLength != null && value !== null;

  // Laid over a tool, Enter goes back to it with the value.
  useShortcuts(
    active && over !== null
      ? {
          Enter: () => {
            over.back();
            if (value !== null) {
              over.takeLength?.(value);
            }
          },
        }
      : {},
  );

  const status = !active
    ? null
    : measured !== null
      ? measurementText(measured, units)
      : values === null
        ? null
        : pointsText(values, points.length, units);
  useEffect(() => {
    contract.setStatus("measurement", status);
    return () => contract.setStatus("measurement", null);
  }, [contract, status]);

  // How the measurement ends: alone with Escape, over a tool with Enter or Escape back to it.
  const ending =
    over === null
      ? "Escape beendet die Messung."
      : takesValue
        ? `Enter übernimmt den Wert in die Länge von „${over.name}“, Escape kehrt ohne ihn zurück.`
        : `Enter oder Escape kehrt zu „${over.name}“ zurück.`;
  const hint = !active
    ? null
    : last !== null
      ? `Messen: nächsten Punkt klicken, Backspace nimmt den letzten zurück, ${ending}`
      : measured !== null
        ? `Messen: Wand oder Anfangspunkt klicken, ${ending}`
        : over === null
          ? "Messen: Anfangspunkt klicken."
          : `Messen: Anfangspunkt klicken, ${ending}`;

  const preview = useMemo((): readonly PreviewShape[] => {
    // Of no length, a segment shows nothing, e.g. the one to the point just set.
    const segments = chain.slice(1).flatMap((point, index): PreviewShape[] => {
      const start = chain[index];
      return point.x === start.x && point.y === start.y
        ? []
        : [{ kind: "line", start, end: point }];
    });
    const area: PreviewShape[] =
      points.length >= 2 && chain.length >= 3 ? [{ kind: "area", points: chain }] : [];
    return [...area, ...segments, ...aidPreview];
  }, [chain, points.length, aidPreview]);

  const highlighted = useMemo(
    (): ReadonlySet<string> =>
      new Set(
        measured === null
          ? []
          : measured.kind === "wall"
            ? [measured.wall.entityId]
            : measured.walls.map((wall) => wall.entityId),
      ),
    [measured],
  );

  const readouts =
    values === null || points.length < 2
      ? []
      : [
          { name: "Summe", text: lengthText(values.sum, units), unit: lengthSymbol(units) },
          { name: "Fläche", text: areaText(values.area, units), unit: areaSymbol(units) },
        ];
  const field: PointerField | null = !active
    ? null
    : typing.field !== null
      ? { ...typing.field, readouts }
      : values !== null && end !== null
        ? shownTracker(values, end, readouts, aids, units)
        : measured !== null
          ? shownTracker(null, null, wallReadouts(measured, units), aids, units)
          : null;

  return { preview, highlighted, field, hint, infobox, onPointer, onPick, cancel };
}

/**
 * The tool „Messen“ of the Tool Registry (see {@link useMeasureTool}): M lays it over „Wand“,
 * which keeps its state (#164). Escape ends the measurement and the kept points of the track
 * with it at once, also after the pointer rested on a snap point (US 141); walls measured are
 * the end of the tool and clear them as well.
 */
export const MEASURE_TOOL = {
  id: "measure",
  action: { id: "measure-tool", label: "Messen", title: "Messen (M)", icon: "measure" },
  shortcut: "M",
  liesOver: ["wall"],
  use: useMeasureInstance,
} as const satisfies ToolDescription;

function useMeasureInstance({
  scene,
  aids,
  active,
  beneath,
  clearTrack,
}: ToolContext): ToolInstance {
  const tool = useMeasureTool({
    active,
    walls: scene.walls,
    aids,
    onMeasured: () => clearTrack(),
    over: beneath,
  });
  const endingTrack = () => {
    if (!tool.cancel()) {
      return false;
    }
    clearTrack();
    return true;
  };
  return {
    active,
    preview: tool.preview,
    hint: tool.hint,
    field: tool.field,
    infobox: tool.infobox,
    pointerTool: null,
    highlighted: tool.highlighted,
    onPointer: tool.onPointer,
    onPick: (entityId, pointer) => tool.onPick(entityId, pointer),
    escape: () => endingTrack() || clearTrack(),
    cancel: tool.cancel,
  };
}

/** The values of a chain of measured points: of its last segment, the sum and the area. */
interface ChainValues {
  /** Δx and Δy of the last segment. */
  readonly dx: number;
  readonly dy: number;
  /** The sum of the lengths of all segments. */
  readonly sum: number;
  /** The area of the polygon through all points, its amount (Gaussian shoelace formula). */
  readonly area: number;
}

/** The values of the chain through `chain`, at least two points. */
function chainValues(chain: readonly ProjectPoint[]): ChainValues {
  const from = chain[chain.length - 2];
  const to = chain[chain.length - 1];
  let sum = 0;
  let twice = 0;
  chain.forEach((point, index) => {
    if (index > 0) {
      const before = chain[index - 1];
      sum += distance(point, before);
    }
    const next = chain[(index + 1) % chain.length];
    twice += point.x * next.y - next.x * point.y;
  });
  return { dx: to.x - from.x, dy: to.y - from.y, sum, area: Math.abs(twice) / 2 };
}

/**
 * The text of a measurement of `count` points in `units`, apart by „ · “: of the segment to
 * the pointer its length with the symbol of the length unit, the angle of its direction,
 * counter-clockwise from +x in [0°, 360°), and Δx and Δy, e.g. „5.00 m · 53.1° · Δx 3.00 ·
 * Δy 4.00“; from two points then the sum and the area, „· Summe 7.00 m · Fläche 6.00 m²“.
 */
function pointsText(values: ChainValues, count: number, units: ProjectUnits): string {
  const { dx, dy } = values;
  const segment = [
    lengthWithSymbol(Math.hypot(dx, dy), units),
    `${directionText(directionDegrees(dx, dy), units)}°`,
    `Δx ${lengthText(dx, units)}`,
    `Δy ${lengthText(dy, units)}`,
  ];
  const chain =
    count < 2
      ? []
      : [
          `Summe ${lengthWithSymbol(values.sum, units)}`,
          `Fläche ${areaText(values.area, units)} ${areaSymbol(units)}`,
        ];
  return [...segment, ...chain].join(" · ");
}

/**
 * The tracker that only shows the values of a measurement (see {@link PointerField.readOnly}):
 * with `values` the fields of the segment to `end`, X and Y of `end` from the user origin,
 * and `readouts` after them; without, `readouts` alone.
 */
function shownTracker(
  values: ChainValues | null,
  end: ProjectPoint | null,
  readouts: readonly TrackerReadout[],
  aids: InputAids,
  units: ProjectUnits,
): PointerField {
  const length = (metres: number) => lengthText(metres, units);
  const zero = userZero(aids.userOrigin);
  const live =
    values === null || end === null
      ? EMPTY_TEXTS
      : {
          ...EMPTY_TEXTS,
          length: length(Math.hypot(values.dx, values.dy)),
          angle: directionText(directionDegrees(values.dx, values.dy), units),
          dx: length(values.dx),
          dy: length(values.dy),
          x: length(end.x - zero.x),
          y: length(end.y - zero.y),
        };
  const nothing = () => {};
  return {
    fields: values === null ? [] : ["length", "angle", "dx", "dy", "x", "y"],
    texts: EMPTY_TEXTS,
    live,
    focus: "length",
    invalid: new Set(),
    onChange: nothing,
    onTab: nothing,
    onEnter: nothing,
    onEscape: nothing,
    readouts,
    readOnly: true,
  };
}

/**
 * The values of the measurement of walls `measured` in the tracker: the abbreviation of its
 * reference (Bezug), then of a wall its length, thickness, height and area, between two its
 * distance (if parallel) and angle.
 */
function wallReadouts(measured: WallMeasurement, units: ProjectUnits): readonly TrackerReadout[] {
  const metres = (name: string, value: number): TrackerReadout => ({
    name,
    text: lengthText(value, units),
    unit: lengthSymbol(units),
  });
  const bezug: TrackerReadout = {
    name: "Bezug",
    text: referenceAbbreviation(measured.reference),
    unit: "",
  };
  if (measured.kind === "between") {
    const angle: TrackerReadout = {
      name: "Winkel",
      text: angleText(measured.angle, units),
      unit: "°",
    };
    return measured.distance === null
      ? [bezug, angle]
      : [bezug, metres("Abstand", measured.distance), angle];
  }
  const { wall, reference } = measured;
  const length = lengthAcross(wall, acrossOfWall(wall, reference));
  return [
    bezug,
    metres("Länge", length),
    metres("Dicke", wall.thickness),
    metres("Höhe", wall.height),
    { name: "Fläche", text: areaText(length * wall.height, units), unit: areaSymbol(units) },
  ];
}

/**
 * The kinds of snap (Fangarten) that go before the body of a wall when „Messen“ is clicked
 * into it: a click there that snaps to one of these sets a point.
 * All after them, the reference line, the edge, the track lines and the grid, give way to the
 * body (#135): at 50 px per metre the reference line of a wall up to 0.4 m thick lies within
 * the snap radius from everywhere on its body.
 */
const SNAPS_BEFORE_BODY: ReadonlySet<SnapKind> = new Set<SnapKind>([
  "endpoint",
  "userOrigin",
  "midpoint",
  "center",
  "division",
  "distance",
  "intersection",
  "perpendicular",
  "tangent",
]);

/**
 * Whether a click of „Messen“ at `pointer` on `wall`, which the drawing aid snapped as
 * `snap`, measures the wall: without a snap, or with one that gives way to the body (see
 * {@link SNAPS_BEFORE_BODY}) if the pointer lies in the body, between its ends and its long
 * faces. Beside the body, e.g. on its edge from outside, the snap stays.
 */
function measuresWall(wall: SceneWall, pointer: ProjectPoint, snap: SnapKind | null): boolean {
  if (snap === null) {
    return true;
  }
  if (SNAPS_BEFORE_BODY.has(snap)) {
    return false;
  }
  const { along, across, length } = alongAndAcross(wall, pointer);
  const [right, left] = facesAcrossAxis(wall);
  return along >= 0 && along <= length && across >= right && across <= left;
}

/**
 * The values of the measurement of walls `measurement` in `units`, apart by „ · “. Of a
 * wall: its length along the line of its reference, thickness and height with the symbol of
 * the length unit, its area, length × height, with that of the area unit, and its place, the
 * start and end of its axis, e.g. „Länge 4.00 m · Dicke 0.24 m · Höhe 2.80 m · Fläche
 * 11.20 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00“. Between two walls: „Abstand 3.76 m ·
 * Winkel 0.0°“ for parallel ones, else only the angle, „Winkel 90.0°“.
 */
export function measurementText(measurement: WallMeasurement, units: ProjectUnits): string {
  switch (measurement.kind) {
    case "wall":
      return wallText(measurement.wall, measurement.reference, units);
    case "between": {
      const { distance, angle } = measurement;
      const angleValue = `Winkel ${angleText(angle, units)}°`;
      return distance === null
        ? angleValue
        : `Abstand ${lengthWithSymbol(distance, units)} · ${angleValue}`;
    }
  }
}

/** The abbreviation of `reference` (see {@link MEASURE_REFERENCES}). */
function referenceAbbreviation(reference: MeasureReference): string {
  return MEASURE_REFERENCES.find((candidate) => candidate.reference === reference)!.abbreviation;
}

/**
 * How far the line of `reference` of `wall` alone lies beside its axis, towards its left (as
 * {@link facesAcrossAxis} measures): the inner edge is the left long face, the outer edge the
 * right one.
 */
function acrossOfWall(wall: SceneWall, reference: MeasureReference): number {
  const [right, left] = facesAcrossAxis(wall);
  switch (reference) {
    case "referenceLine":
      return 0;
    case "inner":
      return left;
    case "outer":
      return right;
    case "middle":
      return (right + left) / 2;
  }
}

/** The length of the line `across` metres beside the axis of `wall`, along the arc on one. */
function lengthAcross(wall: SceneWall, across: number): number {
  const arc = axisArc(wall);
  return arc === null
    ? axisLength(wall.axis)
    : Math.abs(arc.sweep) * (arc.radius - Math.sign(arc.sweep) * across);
}

/**
 * The measurement between `a` and `b` at `reference`, both by the chord of their axis: for
 * parallel walls the perpendicular distance between the lines of the reference; otherwise
 * the angle where their lines cross, without a distance.
 */
function betweenWalls(a: SceneWall, b: SceneWall, reference: MeasureReference): WallMeasurement {
  const across = leftOfAxis(a.axis);
  const acrossB = leftOfAxis(b.axis);
  // The chords cross unless they are parallel, as the drawing aid decides.
  if (lineCrossing(a.axis, b.axis) !== null) {
    const cosine = Math.abs(across.x * acrossB.x + across.y * acrossB.y);
    const angle = (Math.acos(Math.min(1, cosine)) * 180) / Math.PI;
    return { kind: "between", walls: [a, b], distance: null, angle, reference };
  }
  // Where a line beside the axis of a wall lies across `a`, from the origin of the plan.
  const sense = Math.sign(across.x * acrossB.x + across.y * acrossB.y);
  const lineOf = (wall: SceneWall, offset: number, wallSense: number) => {
    const [x, y] = wall.axis[0];
    return x * across.x + y * across.y + wallSense * offset;
  };
  const [rightA, leftA] = facesAcrossAxis(a).map((offset) => lineOf(a, offset, 1));
  const [rightB, leftB] = facesAcrossAxis(b).map((offset) => lineOf(b, offset, sense));
  const middleA = (rightA + leftA) / 2;
  const middleB = (rightB + leftB) / 2;
  // Whether `b` lies to the left of `a`, so the inner edges are the left one of `a` and the
  // one of `b` lower across `a`.
  const bLeft = middleB >= middleA;
  const [lineA, lineB] = {
    referenceLine: [lineOf(a, 0, 1), lineOf(b, 0, sense)],
    middle: [middleA, middleB],
    inner: bLeft
      ? [Math.max(rightA, leftA), Math.min(rightB, leftB)]
      : [Math.min(rightA, leftA), Math.max(rightB, leftB)],
    outer: bLeft
      ? [Math.min(rightA, leftA), Math.max(rightB, leftB)]
      : [Math.max(rightA, leftA), Math.min(rightB, leftB)],
  }[reference];
  return {
    kind: "between",
    walls: [a, b],
    distance: Math.abs(lineB - lineA),
    angle: 0,
    reference,
  };
}

/**
 * The values of the measurement of `wall` at `reference` in `units` (see
 * {@link measurementText}): length and area along the line of the reference.
 */
function wallText(wall: SceneWall, reference: MeasureReference, units: ProjectUnits): string {
  const length = lengthAcross(wall, acrossOfWall(wall, reference));
  const metres = (value: number) => lengthWithSymbol(value, units);
  const place = ([x, y]: readonly [number, number]) =>
    `${lengthText(x, units)}, ${lengthText(y, units)}`;
  return [
    `Länge ${metres(length)}`,
    `Dicke ${metres(wall.thickness)}`,
    `Höhe ${metres(wall.height)}`,
    `Fläche ${areaText(length * wall.height, units)} ${areaSymbol(units)}`,
    `Anfang ${place(wall.axis[0])}`,
    `Ende ${place(wall.axis[1])}`,
  ].join(" · ");
}
