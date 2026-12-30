import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import {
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
import { PLANE_TOLERANCE } from "../plan/Plane";
import { drawingAid } from "./DrawingAid";
import type { HotspotOf } from "./HotspotActions";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { usePointerField, type PointerField } from "./PointerField";
import { angleText, lengthWithSymbol, useUnits } from "./Units";

/**
 * The Edit Action „Kante krümmen“, on the reference line of the selection (see
 * {@link useCurveAction}).
 */
export const CURVE_ACTION: EditActionDescription = {
  id: "curve",
  name: "Kante krümmen",
  icon: "curve",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["referenceLine"],
  use: useCurveAction,
};

/** What the Edit Action „Kante krümmen“ gives the tools of the floor plan. */
export interface CurveAction extends EditActionInstance {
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
  /** While a bend is on and its point is typed, the Eingabefeld am Zeiger; `null` otherwise. */
  readonly field: PointerField | null;
  /**
   * Starts a bend of the wall whose reference line the click hit; the reference line of a
   * wall not in the scene, another hotspot and no click start nothing.
   */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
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
 * The Edit Action „Kante krümmen“ on the walls `walls` of a view, outside the viewport: like in
 * ArchiCAD, chosen in the Pet Palette on the reference line of a selected wall, the next click
 * is the point the arc of the wall runs through, set by the drawing aid among `walls` (see
 * {@link drawingAid}), so that it snaps e.g. onto the centre of an arc wall („Punkt klicken,
 * durch den der Bogen gehen soll, Escape bricht ab.“, with the wall on the arc through the
 * pointer as preview and radius and arc angle in {@link CurveAction.live}, → click). The wall
 * keeps its ends; the click bends it through `BackendClient`. The point goes out from the
 * click on the reference line that started the bend: the drawing aid measures from there, and
 * typing a length (and an angle) or coordinates opens the Eingabefeld am Zeiger for it (see
 * {@link usePointerField}), whose point shows the arc and Enter bends through it. A clicked
 * point within the strip of the reference line on the screen ({@link REFERENCE_LINE_PIXELS})
 * around the chord between the ends lies on the chord and makes the wall straight, a typed
 * one only exactly on it; one on the line of the axis beyond its ends, Escape and any other
 * cancel change nothing. Afterwards the Edit Action is off and the
 * selection stays. The answer of the backend goes to `handleChange`, which shows the message
 * of a bend the kernel blocks or of an error. When it is started and the keys are up to the
 * tools of the floor plan (see `useEditActions`).
 */
function useCurveAction({ walls, aids, handleChange }: EditActionContext): CurveAction {
  const backend = useBackend();
  const units = useUnits();
  // The wall being bent and the click on its reference line that started the bend; `null`
  // without a bend.
  const [bent, setBent] = useState<{ wall: SceneWall; from: ProjectPoint } | null>(null);
  const wall = bent?.wall ?? null;
  // The point the pointer sets, and the shapes of the drawing aid there, e.g. the snap marker.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  // The strip of the reference line on the screen, in metres at the last pointer.
  const [strip, setStrip] = useState(PLANE_TOLERANCE);
  const active = bent !== null;

  const cancel = () => {
    setBent(null);
    setPointer(null);
    setAidPreview([]);
    typing.close();
    return active;
  };
  const start = (hotspot: HotspotOf<"referenceLine">) => {
    const hit = walls.find((candidate) => candidate.entityId === hotspot.entityId);
    if (hit === undefined) {
      return;
    }
    // The click lies on the reference line: the arc it has now.
    setBent({ wall: hit, from: hotspot.point });
    setPointer(hotspot.point);
  };

  async function curveWall(wallId: string, through: [number, number]): Promise<void> {
    handleChange(await backend.curveWall({ wallId, through }));
  }

  /** Ends the bend through `point`; one on the line of the axis beyond the ends bends nothing. */
  const finish = (bending: SceneWall, point: ProjectPoint, within: number) => {
    cancel();
    const next = bendThrough(bending, point, within);
    if (next !== null) {
      void curveWall(bending.entityId, next.through);
    }
  };

  // The Eingabefeld am Zeiger from the click on the reference line; Enter bends like a click.
  const typing = usePointerField({
    active,
    origin: bent?.from ?? null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (wall !== null) {
        finish(wall, typed.point.point, PLANE_TOLERANCE);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (bent === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: bent.from, aids, units });
    const within = Math.max(REFERENCE_LINE_PIXELS / event.pixelsPerMetre, PLANE_TOLERANCE);
    if (event.kind === "move") {
      setPointer(aid.point.point);
      setAidPreview(aid.preview);
      setStrip(within);
      return;
    }
    finish(bent.wall, aid.point.point, within);
  };

  // The point the typed values set stands for the pointer; it lies exactly where typed.
  const target = typed?.point.point ?? pointer;
  const bend = useMemo(
    (): Bend | null =>
      wall === null || target === null
        ? null
        : bendThrough(wall, target, typed === null ? strip : PLANE_TOLERANCE),
    [wall, target, typed, strip],
  );

  const live = useMemo((): string | null => {
    if (wall === null || bend === null) {
      return null;
    }
    const arc = axisArc({ axis: wall.axis, arcAngle: bend.arcAngle });
    return arc === null
      ? "gerade"
      : `${lengthWithSymbol(arc.radius, units)} · ${angleText(bend.arcAngle, units)}°`;
  }, [wall, bend, units]);

  // The shapes of the drawing aid, without its length and angle: radius and arc angle stand
  // at the pointer instead.
  const targetPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    const shapes = targetPreview.filter((shape) => shape.kind !== "label");
    if (wall === null || bend === null || target === null || live === null) {
      return shapes;
    }
    return [
      { kind: "polygon", points: footprint({ ...wall, arcAngle: bend.arcAngle }) },
      ...shapes,
      { kind: "label", point: target, text: live },
    ];
  }, [wall, bend, target, live, targetPreview]);

  const hint = !active
    ? null
    : typing.field !== null
      ? "Enter krümmt, Tab wechselt das Feld, Escape schließt das Feld."
      : "Punkt klicken, durch den der Bogen gehen soll, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: active ? live : null,
    field: typing.field,
    start: (from) => {
      if (from?.hotspot.kind === "referenceLine") {
        start(from.hotspot);
      }
    },
    onPointer,
    cancel,
  };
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
  if (along > PLANE_TOLERANCE && along < length - PLANE_TOLERANCE) {
    return { through: [startX + along * ux, startY + along * uy], arcAngle: 0 };
  }
  return null;
}
