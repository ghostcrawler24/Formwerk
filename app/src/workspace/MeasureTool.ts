import { useEffect, useMemo, useState } from "react";

import type { ProjectUnits, SceneWall } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import { angleText, lengthSymbol, lengthText, useUnits } from "./Units";

/** A measurement between two points (Messung), which the tool shows until it drops it. */
export interface Measurement {
  readonly start: ProjectPoint;
  readonly end: ProjectPoint;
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
  /** Hands the tool the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Drops the first point of the begun measurement. Whether there was one. */
  readonly cancel: () => boolean;
  /** Drops the standing measurements. Whether there were any. */
  readonly clear: () => boolean;
}

/**
 * The measure tool (Messen) of the floor plan, outside the viewport: while `active`, two
 * clicks make a measurement from the first point to the second, both set by the drawing aid
 * among `walls` (see {@link drawingAid}). Its states: ready → first point (the preview shows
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

  const cancel = () => {
    setFirst(null);
    setPointer(null);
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
    }
  }, [active]);

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, snapping });
    const { point } = aid.point;
    setAidPreview(aid.preview);
    if (event.kind === "move") {
      if (first !== null) {
        setPointer(point);
      }
      return;
    }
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
      })),
      ...aidPreview,
    ],
    [shown, aidPreview, units],
  );
  return { preview, hint, onPointer, cancel, clear };
}

/**
 * The values of `measurement` in `units`, apart by „ · “: the distance with the symbol of
 * the length unit, the angle of the direction from start to end, counter-clockwise from +x
 * in [0°, 360°), and Δx and Δy from start to end, e.g. „5.00 m · 53.1° · Δx 3.00 · Δy 4.00“.
 */
export function measurementText(measurement: Measurement, units: ProjectUnits): string {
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
