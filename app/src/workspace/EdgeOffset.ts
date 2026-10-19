import { useMemo, useState } from "react";

import { useBackend } from "../backend/BackendContext";
import type { SceneWall } from "../backend/BackendClient";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { pointToMillimetres, roundToMillimetres } from "./Millimetres";

/** A long edge of a wall, looking from the start to the end point of its axis. */
export type WallSide = "left" | "right";

/**
 * What a new position of a long edge of a wall does: the edge on the reference line moves
 * the wall across its axis by `offset` (`"move"`); any other edge gives it the thickness
 * `thickness` (`"thickness"`), and the reference line stays.
 */
export type EdgeOffset =
  | { readonly kind: "move"; readonly offset: ProjectPoint }
  | { readonly kind: "thickness"; readonly thickness: number };

/**
 * „Kante versetzen“: what the long edge `side` of `wall` does when it is put through `point`.
 * Only the share of `point` across the axis counts. The edge on the reference line (the left
 * one with the reference side `left`, the right one with `right`) moves the wall across its
 * axis, by an offset to the millimetre. Any other edge keeps the reference line and gives the
 * wall the thickness of the distance from it to `point`, twice that with `center`, to the
 * millimetre; with `point` on the other side of the reference line it is zero or less.
 */
export function offsetEdge(wall: SceneWall, side: WallSide, point: ProjectPoint): EdgeOffset {
  const { start, left } = axisFrame(wall);
  // How far `point` lies to the left of the axis.
  const across = (point.x - start.x) * left.x + (point.y - start.y) * left.y;
  if (wall.referenceSide === side) {
    return { kind: "move", offset: pointToMillimetres({ x: left.x * across, y: left.y * across }) };
  }
  const distance = side === "left" ? across : -across;
  const factor = wall.referenceSide === "center" ? 2 : 1;
  return { kind: "thickness", thickness: roundToMillimetres(factor * distance) };
}

/**
 * The plan of `wall` after `offset`, as a closed outline through its four corners: the wall
 * moved, or with the thickness, around the same reference line.
 */
export function offsetOutline(wall: SceneWall, offset: EdgeOffset): PreviewShape {
  const { start, end, left } = axisFrame(wall);
  const thickness = offset.kind === "thickness" ? offset.thickness : wall.thickness;
  const shift = offset.kind === "move" ? offset.offset : { x: 0, y: 0 };
  // How far the left long edge lies to the left of the axis; the right one lies `thickness`
  // further right.
  const leftEdge = { left: 0, center: thickness / 2, right: thickness }[wall.referenceSide];
  const beside = (corner: ProjectPoint, distance: number): ProjectPoint => ({
    x: corner.x + left.x * distance + shift.x,
    y: corner.y + left.y * distance + shift.y,
  });
  return {
    kind: "polygon",
    points: [
      beside(start, leftEdge - thickness),
      beside(end, leftEdge - thickness),
      beside(end, leftEdge),
      beside(start, leftEdge),
    ],
  };
}

/** The start and end point of the axis of `wall` and the unit vector to its left. */
function axisFrame(wall: SceneWall): {
  start: ProjectPoint;
  end: ProjectPoint;
  left: ProjectPoint;
} {
  const [[startX, startY], [endX, endY]] = wall.axis;
  const length = Math.hypot(endX - startX, endY - startY);
  return {
    start: { x: startX, y: startY },
    end: { x: endX, y: endY },
    left:
      length === 0
        ? { x: 0, y: 0 }
        : { x: -(endY - startY) / length + 0, y: (endX - startX) / length + 0 },
  };
}

/** What the mode „Kante versetzen“ gives the tools of the floor plan. */
export interface EdgeOffsetMode {
  /** Whether it is on: from its start until the click on the new position or until cancelled. */
  readonly active: boolean;
  /** The preview while it is on: the plan of the wall with the edge at the pointer. */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step; `null` while it is off. */
  readonly hint: string | null;
  /**
   * „Kante versetzen“ in the Pet Palette: starts it on the long edge `side` of `wall`, from
   * the click `point` that opened the palette.
   */
  readonly start: (wall: SceneWall, side: WallSide, point: ProjectPoint) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels it; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/**
 * The mode „Kante versetzen“ of a view, outside the viewport: like in ArchiCAD, the click
 * after „Kante versetzen“ in the Pet Palette sets the new position of the long edge of a wall
 * the palette was opened on („Neue Lage der Kante klicken, Escape bricht ab.“, with the
 * preview, → click; see {@link offsetEdge}). The edge on the reference line moves the wall
 * through `moveObjects` (Undo Step „Verschieben“), any other edge changes its thickness
 * through `changeThickness` („Dicke ändern“). A click that changes nothing sends nothing.
 * Afterwards the mode is off and the selection stays; the answer of the backend goes to
 * `handleChange`. When the mode is started and the keys are up to the tools of the floor plan
 * (see `useTools`).
 */
export function useEdgeOffset({ handleChange }: { handleChange: ChangeHandler }): EdgeOffsetMode {
  const backend = useBackend();
  // The wall and its edge being offset, and the pointer since; `null` while off.
  const [edge, setEdge] = useState<{ wall: SceneWall; side: WallSide } | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const active = edge !== null;

  const cancel = () => {
    setEdge(null);
    setPointer(null);
    return active;
  };

  async function apply(wall: SceneWall, offset: EdgeOffset): Promise<void> {
    handleChange(
      offset.kind === "move"
        ? await backend.moveObjects([wall.entityId], [offset.offset.x, offset.offset.y])
        : await backend.changeThickness(wall.entityId, offset.thickness),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (edge === null) {
      return;
    }
    if (event.kind === "move") {
      setPointer(event.point);
      return;
    }
    cancel();
    const offset = offsetEdge(edge.wall, edge.side, event.point);
    const changes =
      offset.kind === "move"
        ? offset.offset.x !== 0 || offset.offset.y !== 0
        : offset.thickness !== edge.wall.thickness;
    if (changes) {
      void apply(edge.wall, offset);
    }
  };

  const preview = useMemo((): readonly PreviewShape[] => {
    if (edge === null || pointer === null) {
      return [];
    }
    return [offsetOutline(edge.wall, offsetEdge(edge.wall, edge.side, pointer))];
  }, [edge, pointer]);

  return {
    active,
    preview,
    hint: active ? "Neue Lage der Kante klicken, Escape bricht ab." : null,
    start: (wall, side, point) => {
      setEdge({ wall, side });
      setPointer(point);
    },
    onPointer,
    cancel,
  };
}
