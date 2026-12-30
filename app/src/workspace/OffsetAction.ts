import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { offsetAxes } from "../plan/WallOffset";
import { alongAndAcross, footprint, pointBeside } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type { HotspotOf } from "./HotspotActions";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { roundToMillimetres } from "./Millimetres";
import { usePointerField, type PointerField } from "./PointerField";
import { lengthWithSymbol, useUnits } from "./Units";

/**
 * The Edit Action „Versetzen“, on the body of the selection, refused unless one component is
 * selected (see {@link useOffsetAction}).
 */
export const OFFSET_ACTION: EditActionDescription = {
  id: "offset",
  name: "Versetzen",
  icon: "offset",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["body"],
  refusal: (selection, walls) =>
    selection.size !== 1
      ? "Nur eine Wand auf einmal lässt sich versetzen."
      : walls.some((wall) => selection.has(wall.entityId))
        ? null
        : "Nur eine Wand lässt sich versetzen.",
  use: useOffsetAction,
};

/** What the Edit Action „Versetzen“ gives the tools of the floor plan. */
export interface OffsetAction extends EditActionInstance {
  /** Whether an offset is on: from its start until the new place or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while an offset is on: the line from the reference point to the pointer,
   * the plan of the wall at its new place and of the neighbours that follow at its corners
   * (see {@link offsetAxes}) as closed outlines, and the shapes of the drawing aid at the
   * pointer.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of an offset; `null` without one. */
  readonly hint: string | null;
  /** While an offset is on, its distance as text for the status bar, e.g. „-0.62 m“. */
  readonly live: string | null;
  /** While an offset is on and a distance is typed, the Eingabefeld am Zeiger. */
  readonly field: PointerField | null;
  /**
   * „Versetzen“ from the Pet Palette of a click on the body of a selected wall: starts an
   * offset of that wall from the reference point, that click as the drawing aid sets it.
   * The body of a component that is no wall of the scene, another hotspot and no click start
   * nothing.
   */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels an offset; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** An offset being placed. */
interface Offset {
  readonly wall: SceneWall;
  /** The click that started it, as the drawing aid set it. */
  readonly reference: ProjectPoint;
  /** How far the reference point lies to the left of the wall's reference line. */
  readonly across: number;
  /** The unit vector to the left of the reference line at the reference point. */
  readonly normal: ProjectPoint;
}

/**
 * The Edit Action „Versetzen“ (#149) on the walls `walls` of a view, outside the viewport: like
 * *Versetzen* in ArchiCAD, the wall whose body was clicked goes across its reference line by
 * as far as the next click lies across it from the first one, in parallel, or on an arc
 * concentrically („Neue Lage klicken oder Abstand tippen, Escape bricht ab.“, with the wall
 * at its new place as preview, → click). Both points are set by the drawing aid among
 * `walls` (see {@link drawingAid}), so that the wall snaps onto a wall end, a middle or a
 * crossing; the way between them does not snap to angles, only its part across the wall
 * counts. Typing a distance opens the Eingabefeld am Zeiger (see {@link usePointerField}): the
 * wall goes that far to the side of the pointer, and Enter offsets it. The distance goes to
 * the millimetre through `BackendClient.offsetWall`, positive to the left of the wall; the
 * kernel takes the neighbours at its corners along, and so does the preview. A distance of 0
 * changes nothing.
 * Afterwards the Edit Action is off and the selection stays. The answer of the backend goes to
 * `handleChange`. When it is started and the keys are up to the tools of the floor
 * plan (see `useEditActions`).
 */
function useOffsetAction({ walls, aids, handleChange }: EditActionContext): OffsetAction {
  const backend = useBackend();
  const units = useUnits();
  const [offset, setOffset] = useState<Offset | null>(null);
  // The pointer, moved onto the line across the wall through the reference point.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const active = offset !== null;

  const cancel = () => {
    setOffset(null);
    setPointer(null);
    setAidPreview([]);
    typing.close();
    return active;
  };
  const start = (event: ViewportPointer, hotspot: HotspotOf<"body">) => {
    const wall = walls.find(({ entityId }) => entityId === hotspot.entityId);
    if (wall === undefined) {
      return;
    }
    const { point } = drawingAid({ pointer: event, walls, aids }).point;
    const { along, across } = alongAndAcross(wall, point);
    const [x, y] = pointBeside(wall, along, across);
    const [leftX, leftY] = pointBeside(wall, along, across + 1);
    setOffset({ wall, reference: point, across, normal: { x: leftX - x, y: leftY - y } });
    setPointer(point);
  };

  async function offsetWall(wallId: string, distance: number): Promise<void> {
    handleChange(await backend.offsetWall(wallId, distance));
  }

  /** Ends the offset at `target`; one of 0 changes nothing. */
  const finish = (from: Offset, target: ProjectPoint) => {
    cancel();
    const distance = distanceTo(from, target);
    if (distance !== 0) {
      void offsetWall(from.wall.entityId, distance);
    }
  };

  // The Eingabefeld am Zeiger; the typed length goes along the line across the wall, to the
  // side of the pointer.
  const typing = usePointerField({
    active,
    origin: offset?.reference ?? null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (offset !== null) {
        finish(offset, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (offset === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, aids });
    const { point } = aid.point;
    if (event.kind === "move") {
      setPointer(across(offset, point));
      setAidPreview(aid.preview);
      return;
    }
    finish(offset, point);
  };

  const target = typed?.point.point ?? pointer;
  const targetPreview = typed?.preview ?? aidPreview;
  const distance = offset === null || target === null ? null : distanceTo(offset, target);
  const preview = useMemo((): readonly PreviewShape[] => {
    if (offset === null || target === null || distance === null) {
      return [];
    }
    // The wall at its new place and the neighbours that follow, as the kernel takes them.
    const moved = [...offsetAxes(offset.wall, distance, walls)].map(
      ([id, axis]): PreviewShape => ({
        kind: "polygon",
        points: footprint({
          ...(walls.find(({ entityId }) => entityId === id) ?? offset.wall),
          axis,
        }),
      }),
    );
    return [{ kind: "line", start: offset.reference, end: target }, ...moved, ...targetPreview];
  }, [offset, target, distance, targetPreview, walls]);

  const hint = !active
    ? null
    : typing.field !== null
      ? "Enter versetzt, Tab wechselt das Feld, Escape schließt das Feld."
      : "Neue Lage klicken oder Abstand tippen, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: distance === null ? null : lengthWithSymbol(distance, units),
    field: typing.field,
    start: (from) => {
      if (from?.hotspot.kind === "body") {
        start(from.pointer, from.hotspot);
      }
    },
    onPointer,
    cancel,
  };
}

/** How far `point` lies across the wall of `offset` from its reference point, to the millimetre. */
function distanceTo(offset: Offset, point: ProjectPoint): number {
  return roundToMillimetres(alongAndAcross(offset.wall, point).across - offset.across);
}

/** `point` moved onto the line across the wall of `offset` through its reference point. */
function across(offset: Offset, point: ProjectPoint): ProjectPoint {
  const distance = alongAndAcross(offset.wall, point).across - offset.across;
  return {
    x: offset.reference.x + offset.normal.x * distance,
    y: offset.reference.y + offset.normal.y * distance,
  };
}
