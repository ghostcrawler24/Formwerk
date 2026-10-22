import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import {
  COLLINEAR_TOLERANCE,
  arcAngleThrough,
  axisArc,
  axisLength,
  footprint,
} from "../plan/WallPlan";
import {
  REFERENCE_LINE_PIXELS,
  type PreviewShape,
  type ProjectPoint,
  type ViewportPointer,
} from "../viewport";
import type { ChangeHandler } from "./Changes";
import { drawingAid } from "./DrawingAid";
import type { HotspotOf } from "./HotspotActions";
import type { InputAids } from "./InputAids";
import { angleText, lengthWithSymbol, useUnits } from "./Units";

/** What the mode „Kante krümmen“ gives the tools of the floor plan. */
export interface CurveMode {
  /** Whether a bend is on: from its start until its point or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a bend is on: the plan of the wall on the arc through the pointer, a
   * closed outline with its thickness and reference side, and radius and arc angle beside
   * the pointer, with the shapes of the drawing aid (e.g. the snap marker).
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a bend; `null` without one. */
  readonly hint: string | null;
  /**
   * While a bend is on, radius and arc angle of the arc through the pointer as text for the
   * status bar (Live-Anzeige), e.g. „2.00 m · 180.0°“, or „gerade“ on the chord; `null`
   * otherwise.
   */
  readonly live: string | null;
  /**
   * Starts a bend of the wall whose reference line the click `hotspot` hit; the reference
   * line of a wall not in the scene starts nothing.
   */
  readonly start: (hotspot: HotspotOf<"referenceLine">) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a bend; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** The arc a bend gives a wall: the point it is sent to run through, and its arc angle. */
interface Bend {
  readonly through: [number, number];
  readonly arcAngle: number;
}

/**
 * The mode „Kante krümmen“ on the walls `walls` of a view, outside the viewport: like in
 * ArchiCAD, chosen in the Pet Palette on the reference line of a selected wall, the next click
 * is the point the arc of the wall runs through, set by the drawing aid among `walls` (see
 * {@link drawingAid}), so that it snaps e.g. onto the centre of an arc wall („Punkt klicken,
 * durch den der Bogen gehen soll, Escape bricht ab.“, with the wall on the arc through the
 * pointer as preview and radius and arc angle in {@link CurveMode.live}, → click). The wall
 * keeps its ends; the click bends it through `BackendClient`. A point within the strip of the
 * reference line on the screen ({@link REFERENCE_LINE_PIXELS}) around the chord between the
 * ends lies on the chord and makes the wall straight; one on the line of the axis beyond its
 * ends, Escape and any other cancel change nothing. Afterwards the mode is off and the
 * selection stays. The answer of the backend goes to `handleChange`, which shows the message
 * of a bend the kernel blocks or of an error. When the mode is started and the keys are up to
 * the tools of the floor plan (see `useTools`).
 */
export function useCurveMode({
  walls,
  aids,
  handleChange,
}: {
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  handleChange: ChangeHandler;
}): CurveMode {
  const backend = useBackend();
  const units = useUnits();
  // The wall being bent; `null` without a bend.
  const [wall, setWall] = useState<SceneWall | null>(null);
  // The arc through the point the pointer sets; `null` on the line beyond the ends.
  const [bend, setBend] = useState<Bend | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const active = wall !== null;

  const cancel = () => {
    setWall(null);
    setBend(null);
    setPointer(null);
    setAidPreview([]);
    return active;
  };
  const start = (hotspot: HotspotOf<"referenceLine">) => {
    const hit = walls.find((candidate) => candidate.entityId === hotspot.entityId);
    if (hit === undefined) {
      return;
    }
    setWall(hit);
    // The click lies on the reference line: the arc it has now.
    setBend({ through: [hotspot.point.x, hotspot.point.y], arcAngle: hit.arcAngle });
    setPointer(hotspot.point);
  };

  async function curveWall(wallId: string, through: [number, number]): Promise<void> {
    handleChange(await backend.curveWall({ wallId, through }));
  }

  const onPointer = (event: ViewportPointer) => {
    if (wall === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, aids });
    const strip = Math.max(REFERENCE_LINE_PIXELS / event.pixelsPerMetre, COLLINEAR_TOLERANCE);
    const next = bendThrough(wall, aid.point.point, strip);
    if (event.kind === "move") {
      setBend(next);
      setPointer(aid.point.point);
      setAidPreview(aid.preview);
      return;
    }
    cancel();
    if (next !== null) {
      void curveWall(wall.entityId, next.through);
    }
  };

  const live = useMemo((): string | null => {
    if (wall === null || bend === null) {
      return null;
    }
    const arc = axisArc({ axis: wall.axis, arcAngle: bend.arcAngle });
    return arc === null
      ? "gerade"
      : `${lengthWithSymbol(arc.radius, units)} · ${angleText(bend.arcAngle, units)}°`;
  }, [wall, bend, units]);

  const preview = useMemo((): readonly PreviewShape[] => {
    if (wall === null || bend === null || pointer === null || live === null) {
      return aidPreview;
    }
    return [
      { kind: "polygon", points: footprint({ ...wall, arcAngle: bend.arcAngle }) },
      ...aidPreview,
      { kind: "label", point: pointer, text: live },
    ];
  }, [wall, bend, pointer, live, aidPreview]);

  const hint = active ? "Punkt klicken, durch den der Bogen gehen soll, Escape bricht ab." : null;
  return { active, preview, hint, live: active ? live : null, start, onPointer, cancel };
}

/**
 * The arc of `wall` through `point`, like the Project Kernel: a point within `strip` metres of
 * the line of its axis lies on it, projected onto the chord between the ends (straight), or
 * beyond the ends (`null`, no arc runs through it).
 */
function bendThrough(wall: SceneWall, point: ProjectPoint, strip: number): Bend | null {
  const [[startX, startY], [endX, endY]] = wall.axis;
  const length = axisLength(wall.axis);
  if (!(length > 0)) {
    return null;
  }
  const [ux, uy] = [(endX - startX) / length, (endY - startY) / length];
  const [dx, dy] = [point.x - startX, point.y - startY];
  const along = dx * ux + dy * uy;
  const across = ux * dy - uy * dx;
  if (Math.abs(across) > strip) {
    const through: [number, number] = [point.x, point.y];
    return { through, arcAngle: arcAngleThrough(wall.axis, through) };
  }
  if (along > COLLINEAR_TOLERANCE && along < length - COLLINEAR_TOLERANCE) {
    return { through: [startX + along * ux, startY + along * uy], arcAngle: 0 };
  }
  return null;
}
