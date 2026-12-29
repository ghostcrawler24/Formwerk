import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { PLANE_TOLERANCE, distance as distanceBetween } from "../plan/Plane";
import { axisLength, footprint, onLineOfAxis } from "../plan/WallPlan";
import { REFERENCE_LINE_PIXELS, type PreviewShape, type ViewportPointer } from "../viewport";
import type { HotspotOf } from "./HotspotActions";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { roundToMillimetres } from "./Millimetres";
import { drawingAid, type ConnectedPoint } from "./DrawingAid";

/**
 * The Edit Action „Wand teilen“, on the reference line of the selection, where a click starts
 * it at once (see {@link useSplitAction}).
 */
export const SPLIT_ACTION: EditActionDescription = {
  id: "split",
  name: "Wand teilen",
  icon: "split-wall",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["referenceLine"],
  use: useSplitAction,
};

/** What the Edit Action „Wand teilen“ gives the tools of the floor plan. */
export interface SplitAction extends EditActionInstance {
  /** Whether a split is on: from the new point until its target or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a split is on: the plan of both halves of the wall, bent at the
   * pointer, each a closed outline with its thickness and reference side.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a split; `null` without one. */
  readonly hint: string | null;
  /**
   * A click on the reference line of a selected wall: sets a new point there. The reference
   * line of a wall not in the scene, another hotspot and no click start nothing.
   */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a split; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** The new point of a split: the wall, and how far from the start of its axis it lies. */
interface NewPoint {
  readonly wall: SceneWall;
  readonly distance: number;
}

/**
 * The Edit Action „Wand teilen“ on the walls `walls` of a view, outside the viewport: like in
 * ArchiCAD, a click on the reference line of a selected wall sets a new point there, projected
 * onto the line and to the millimetre from its start, and the next click is its new place
 * („Neue Lage des Punkts klicken, Escape bricht ab.“, with both halves of the wall as preview,
 * → click). Like the wall tool, the pointer snaps onto a wall end within the snap radius (see
 * {@link drawingAid}), with the snap marker in the preview, and both halves are connected to
 * that end and the ends connected to
 * it. Only a target beside the line of the axis makes a new corner and splits the wall
 * through `BackendClient` into two walls; a target on the line, which is within the strip of
 * the reference line on the screen ({@link REFERENCE_LINE_PIXELS}, also beyond its ends),
 * Escape and any other cancel change nothing. Afterwards the Edit Action is off and the
 * selection stays. The answer of the backend goes to `handleChange`, which shows the message
 * of a split the kernel blocks or of an error. When it is started and the keys are up to the
 * tools of the floor plan (see `useEditActions`).
 */
function useSplitAction({ walls, aids, handleChange }: EditActionContext): SplitAction {
  const backend = useBackend();
  // The new point being placed; `null` without a split.
  const [point, setPoint] = useState<NewPoint | null>(null);
  // Where the new point would go, and the wall ends it would be connected to there.
  const [target, setTarget] = useState<ConnectedPoint | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const active = point !== null;

  const cancel = () => {
    setPoint(null);
    setTarget(null);
    setAidPreview([]);
    return active;
  };
  const start = (hotspot: HotspotOf<"referenceLine">) => {
    const wall = walls.find((candidate) => candidate.entityId === hotspot.entityId);
    if (wall === undefined) {
      return;
    }
    const [[startX, startY]] = wall.axis;
    const distance = roundToMillimetres(
      distanceBetween(hotspot.point, { x: startX, y: startY }),
    );
    setPoint({ wall, distance });
    setTarget({ point: alongAxis(wall, distance), connections: [] });
  };

  async function splitWall(at: NewPoint, to: ConnectedPoint): Promise<void> {
    handleChange(
      await backend.splitWall({
        wallId: at.wall.entityId,
        distance: at.distance,
        target: [to.point.x, to.point.y],
        connections: [...to.connections],
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (point === null) {
      return;
    }
    // With Shift, the direction goes out from where the new point lay on the wall.
    const origin = alongAxis(point.wall, point.distance);
    const aid = drawingAid({ pointer: event, walls, origin, aids });
    const to = aid.point;
    if (event.kind === "move") {
      setTarget(to);
      setAidPreview(aid.preview);
      return;
    }
    cancel();
    // On the line of the axis there is no new corner, so nothing to split: within the strip
    // in which a click hits the reference line, e.g. a click back on the new point, whose
    // millimetres lie beside the line of a sloped wall.
    const strip = Math.max(REFERENCE_LINE_PIXELS / event.pixelsPerMetre, PLANE_TOLERANCE);
    if (!onLineOfAxis(point.wall.axis, [to.point.x, to.point.y], strip)) {
      void splitWall(point, to);
    }
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (point === null || target === null) {
      return [];
    }
    const { wall } = point;
    const bend: [number, number] = [target.point.x, target.point.y];
    const halves: SceneWall["axis"][] = [
      [wall.axis[0], bend],
      [bend, wall.axis[1]],
    ];
    // The plan of each half, as a closed outline.
    return [
      ...halves.map(
        (axis): PreviewShape => ({ kind: "polygon", points: footprint({ ...wall, axis }) }),
      ),
      ...aidPreview,
    ];
  }, [point, target, aidPreview]);

  const hint = active ? "Neue Lage des Punkts klicken, Escape bricht ab." : null;
  return {
    active,
    preview,
    hint,
    start: (from) => {
      if (from?.hotspot.kind === "referenceLine") {
        start(from.hotspot);
      }
    },
    onPointer,
    cancel,
  };
}

/** The point of the axis of `wall` at `distance` from its start. */
function alongAxis(wall: SceneWall, distance: number): { x: number; y: number } {
  const [[startX, startY], [endX, endY]] = wall.axis;
  const share = distance / axisLength(wall.axis);
  return { x: startX + share * (endX - startX), y: startY + share * (endY - startY) };
}
