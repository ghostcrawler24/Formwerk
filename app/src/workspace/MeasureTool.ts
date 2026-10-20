import { useEffect, useMemo, useState } from "react";

import type { ProjectUnits, SceneWall } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import {
  axisArc,
  axisLength,
  facesAcrossAxis,
  leftOfAxis,
  pointBeside,
  wallLength,
} from "../plan/WallPlan";
import { drawingAid } from "./DrawingAid";
import { angleText, areaSymbol, areaText, lengthSymbol, lengthText, useUnits } from "./Units";

/**
 * The reference (Bezug) a click on a wall is measured at: its reference line
 * (`"referenceLine"`), its inner or outer edge (`"inner"`, `"outer"`) or the middle of its
 * thickness (`"middle"`). Between two walls the inner edges face each other and the outer
 * ones face away; of a wall alone the inner edge is its left long face, seen from the start
 * of its axis, and the outer one its right long face.
 */
export type MeasureReference = "referenceLine" | "inner" | "outer" | "middle";

/**
 * The references in the order the action „Bezug“ goes through them, each with its name and
 * the abbreviation the dimension line carries (Kürzel).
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
 * A measurement (Messung), which the tool shows until it drops it: between two points, of a
 * wall along the line of its reference, or between two walls.
 */
export interface Measurement {
  readonly start: ProjectPoint;
  readonly end: ProjectPoint;
  /** The wall measured, for a measurement of a wall; left out otherwise. */
  readonly wall?: SceneWall;
  /**
   * Between two walls: the two, the perpendicular distance of their references if they are
   * parallel (else `null`), and the angle between them in degrees, in [0°, 90°].
   */
  readonly between?: {
    readonly walls: readonly [SceneWall, SceneWall];
    readonly distance: number | null;
    readonly angle: number;
  };
  /** The reference of a measurement of walls; left out between two points. */
  readonly reference?: MeasureReference;
}

/** What the measure tool gives the tools of the floor plan. */
export interface MeasureTool {
  /**
   * The preview: a dimension line for each standing measurement and, between the two
   * clicks, for the begun one to the pointer, with the snap marker of the drawing aid.
   */
  readonly preview: readonly PreviewShape[];
  /** While the tool is on, what the hint text says: the next step. */
  readonly hint: string | null;
  /** Hands the tool the pointer of the viewport, in project coordinates; its moves only. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /**
   * Hands the tool a click of the viewport: the ID of the component whose body it hits,
   * `null` beside every one, and the click.
   */
  readonly onPick: (entityId: string | null, pointer: ViewportPointer) => void;
  /** Drops the first point of the begun measurement. Whether there was one. */
  readonly cancel: () => boolean;
  /** Drops the standing measurements. Whether there were any. */
  readonly clear: () => boolean;
}

/**
 * The measure tool (Messen) of the floor plan, outside the viewport: while `active`, two
 * clicks make a measurement from the first point to the second, both set by the drawing aid
 * among `walls` (see {@link drawingAid}), which here also snaps onto the long edges of the
 * walls from outside their bodies (Fangart „Kante“). A click on the body of a wall, which
 * snaps to no point, measures the wall instead, at the reference chosen with the action
 * „Bezug“ (see {@link MEASURE_REFERENCES}): its length along the line of the reference
 * (along the arc for an arc wall), thickness, height, area (length × height, without
 * openings until M5) and place (see {@link measurementText}). Such a click right after one
 * on another wall measures between the two instead (see {@link betweenWalls}): the
 * perpendicular distance of their references if they are parallel, else the angle between
 * them. The dimension line of a measurement of walls carries the abbreviation of its
 * reference. Its states: ready → first point (the preview shows
 * the dimension line to the pointer) → the measurement stands → ready for the next one. The
 * measurements stay until {@link MeasureTool.clear} or until the tool is switched off. Each
 * dimension line has the text of {@link measurementText}, in the units of the project; the
 * field `measurement` of the status bar shows the same, of the begun measurement, else of
 * the last one.
 *
 * Measurements belong to the tool, not to the project: nothing of them goes through
 * `BackendClient`, into the history or into the Working Changes. Which tool is on, and the
 * keys, are up to the tools of the floor plan (see `useTools`).
 */
export function useMeasureTool({
  active,
  walls,
  snapping,
}: {
  active: boolean;
  /** The walls of the Storey, whose ends and reference lines the points snap to. */
  walls: readonly SceneWall[];
  /** Whether the snap is on (Schalter „Fang“, see {@link drawingAid}). */
  snapping: boolean;
}): MeasureTool {
  const contract = useLayoutContract();
  const units = useUnits();
  const [measurements, setMeasurements] = useState<readonly Measurement[]>([]);
  // The first point of the begun measurement, and the pointer since.
  const [first, setFirst] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  // The reference of clicks on walls; it stays while the floor plan is open.
  const [reference, setReference] = useState<MeasureReference>("referenceLine");
  // The wall the last click measured alone, which a click on another wall measures against.
  const [lastWall, setLastWall] = useState<SceneWall | null>(null);

  const referenceIndex = MEASURE_REFERENCES.findIndex(
    (candidate) => candidate.reference === reference,
  );
  useAction({
    id: "measure-reference",
    label: `Bezug: ${MEASURE_REFERENCES[referenceIndex].name}`,
    title: "Bezug der Messung an Wänden: Bezugslinie, Innenkante, Außenkante oder Mitte",
    disabled: !active,
    run: () =>
      setReference(
        MEASURE_REFERENCES[(referenceIndex + 1) % MEASURE_REFERENCES.length].reference,
      ),
  });

  const cancel = () => {
    setFirst(null);
    setPointer(null);
    setLastWall(null);
    return first !== null;
  };
  const clear = () => {
    setMeasurements([]);
    return measurements.length > 0;
  };

  // Switched off, the tool drops its measurements and shows nothing.
  useEffect(() => {
    if (!active) {
      setMeasurements([]);
      setFirst(null);
      setPointer(null);
      setAidPreview([]);
      setLastWall(null);
    }
  }, [active]);

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, snapping, edges: true });
    setAidPreview(aid.preview);
    if (event.kind === "move" && first !== null) {
      setPointer(aid.point.point);
    }
  };

  const onPick = (entityId: string | null, event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, snapping, edges: true });
    const { point } = aid.point;
    const wall = walls.find((candidate) => candidate.entityId === entityId);
    if (first === null && aid.snap === null && wall !== undefined) {
      if (lastWall !== null && lastWall.entityId !== wall.entityId) {
        setMeasurements((standing) => [
          ...standing,
          betweenWalls(lastWall, wall, reference),
        ]);
        setLastWall(null);
        return;
      }
      setMeasurements((standing) => [...standing, ofWall(wall, reference)]);
      setLastWall(wall);
      return;
    }
    setLastWall(null);
    if (first === null) {
      setFirst(point);
      setPointer(point);
      return;
    }
    setMeasurements((standing) => [...standing, { start: first, end: point }]);
    setFirst(null);
    setPointer(null);
  };

  // The standing measurements and the begun one, last.
  const shown = useMemo(
    (): readonly Measurement[] =>
      first === null || pointer === null
        ? measurements
        : [...measurements, { start: first, end: pointer }],
    [measurements, first, pointer],
  );

  const last = shown.at(-1);
  const status = active && last !== undefined ? measurementText(last, units) : null;
  useEffect(() => {
    contract.setStatus("measurement", status);
    return () => contract.setStatus("measurement", null);
  }, [contract, status]);

  const hint = !active
    ? null
    : first !== null
      ? "Messen: Endpunkt klicken, Escape bricht ab."
      : measurements.length > 0
        ? "Messen: Anfangspunkt klicken, Escape verwirft die Messungen."
        : "Messen: Anfangspunkt klicken.";

  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...shown.map((measurement): PreviewShape => ({
        kind: "dimension",
        start: measurement.start,
        end: measurement.end,
        text: measurementText(measurement, units),
        ...(measurement.reference === undefined
          ? {}
          : { reference: referenceAbbreviation(measurement.reference) }),
      })),
      ...aidPreview,
    ],
    [shown, aidPreview, units],
  );
  return { preview, hint, onPointer, onPick, cancel, clear };
}

/**
 * The values of `measurement` in `units`, apart by „ · “. Of a wall: its length along the
 * line of its reference, thickness and height with the symbol of the length unit, its area,
 * length × height, with that of the area unit, and its place, the start and end of its axis,
 * e.g. „Länge 4.00 m · Dicke 0.24 m · Höhe 2.80 m · Fläche 11.20 m² · Anfang 0.00, 0.00 ·
 * Ende 4.00, 0.00“. Between two walls: „Abstand 3.76 m · Winkel 0.0°“ for parallel ones,
 * else only the angle, „Winkel 90.0°“. Between two points: the distance with the symbol of
 * the length unit, the angle of the direction from start to end, counter-clockwise from +x
 * in [0°, 360°), and Δx and Δy from start to end, e.g. „5.00 m · 53.1° · Δx 3.00 · Δy 4.00“.
 */
export function measurementText(measurement: Measurement, units: ProjectUnits): string {
  if (measurement.wall !== undefined) {
    return wallText(measurement.wall, measurement.reference ?? "referenceLine", units);
  }
  if (measurement.between !== undefined) {
    const { distance, angle } = measurement.between;
    const angleValue = `Winkel ${angleText(angle, units)}°`;
    return distance === null
      ? angleValue
      : `Abstand ${lengthText(distance, units)} ${lengthSymbol(units)} · ${angleValue}`;
  }
  const dx = measurement.end.x - measurement.start.x;
  const dy = measurement.end.y - measurement.start.y;
  const degrees = ((Math.atan2(dy, dx) * 180) / Math.PI + 360) % 360;
  // Just below 360° rounds to the start of the circle.
  const angle = Number(angleText(degrees, units)) >= 360 ? 0 : degrees;
  return [
    `${lengthText(Math.hypot(dx, dy), units)} ${lengthSymbol(units)}`,
    `${angleText(angle, units)}°`,
    `Δx ${lengthText(dx, units)}`,
    `Δy ${lengthText(dy, units)}`,
  ].join(" · ");
}

/** The abbreviation of `reference` at the dimension line (see {@link MEASURE_REFERENCES}). */
function referenceAbbreviation(reference: MeasureReference): string {
  return MEASURE_REFERENCES.find((candidate) => candidate.reference === reference)!
    .abbreviation;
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
 * The measurement of `wall` at `reference`: from the start to the end of the line of the
 * reference, the axis itself for the reference line.
 */
function ofWall(wall: SceneWall, reference: MeasureReference): Measurement {
  const across = acrossOfWall(wall, reference);
  const [[startX, startY], [endX, endY]] = wall.axis;
  if (across === 0) {
    return { start: { x: startX, y: startY }, end: { x: endX, y: endY }, wall, reference };
  }
  const [x, y] = pointBeside(wall, 0, across);
  const [toX, toY] = pointBeside(wall, wallLength(wall), across);
  return { start: { x, y }, end: { x: toX, y: toY }, wall, reference };
}

/** Parallel within a sine of 1e-9 between the axes, as the drawing aid. */
const PARALLEL_SINE = 1e-9;

/**
 * The measurement between `a` and `b` at `reference`, both by the chord of their axis: for
 * parallel walls the perpendicular distance between the lines of the reference, as a
 * dimension line across them from the middle of `a`; otherwise the angle where their lines
 * cross, without a distance, its dimension line of no length on the crossing.
 */
function betweenWalls(a: SceneWall, b: SceneWall, reference: MeasureReference): Measurement {
  const across = leftOfAxis(a.axis);
  const acrossB = leftOfAxis(b.axis);
  const sine = across.x * acrossB.y - across.y * acrossB.x;
  const cosine = Math.abs(across.x * acrossB.x + across.y * acrossB.y);
  if (Math.abs(sine) > PARALLEL_SINE) {
    const angle = (Math.acos(Math.min(1, cosine)) * 180) / Math.PI;
    const crossing = chordCrossing(a, b);
    return {
      start: crossing,
      end: crossing,
      between: { walls: [a, b], distance: null, angle },
      reference,
    };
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
  const [[startX, startY], [endX, endY]] = a.axis;
  const middle = { x: (startX + endX) / 2, y: (startY + endY) / 2 };
  const onLine = (line: number): ProjectPoint => {
    const toLine = line - (middle.x * across.x + middle.y * across.y);
    return { x: middle.x + across.x * toLine + 0, y: middle.y + across.y * toLine + 0 };
  };
  return {
    start: onLine(lineA),
    end: onLine(lineB),
    between: { walls: [a, b], distance: Math.abs(lineB - lineA), angle: 0 },
    reference,
  };
}

/** Where the lines through the chords of the axes of `a` and `b`, not parallel, cross. */
function chordCrossing(a: SceneWall, b: SceneWall): ProjectPoint {
  const [[ax, ay], [aEndX, aEndY]] = a.axis;
  const [[bx, by], [bEndX, bEndY]] = b.axis;
  const [adx, ady] = [aEndX - ax, aEndY - ay];
  const [bdx, bdy] = [bEndX - bx, bEndY - by];
  const share = ((bx - ax) * bdy - (by - ay) * bdx) / (adx * bdy - ady * bdx);
  return { x: ax + share * adx + 0, y: ay + share * ady + 0 };
}

/**
 * The values of the measurement of `wall` at `reference` in `units` (see
 * {@link measurementText}): length and area along the line of the reference.
 */
function wallText(wall: SceneWall, reference: MeasureReference, units: ProjectUnits): string {
  const length = lengthAcross(wall, acrossOfWall(wall, reference));
  const metres = (value: number) => `${lengthText(value, units)} ${lengthSymbol(units)}`;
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
