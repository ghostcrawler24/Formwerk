import { useMemo, useState } from "react";

import type { SceneWall, WallEnd, WallEndRef } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { axisPoint, endIndex, footprint } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { HotspotOf } from "./HotspotActions";
import { drawingAid, type ConnectedPoint } from "./DrawingAid";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { usePointerField, type PointerField } from "./PointerField";
import { useUnits } from "./Units";

/**
 * The Edit Action „Ecke verschieben“, at an end point of the selection, where a click starts
 * it at once (see {@link useCornerAction}).
 */
export const CORNER_ACTION: EditActionDescription = {
  id: "corner",
  name: "Ecke verschieben",
  icon: "corner",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["endpoint"],
  use: useCornerAction,
};

/** What the Edit Action „Ecke verschieben“ gives the tools of the floor plan. */
export interface CornerAction extends EditActionInstance {
  /** Whether a corner move is on: from its start until the new end or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a corner move is on: the plan of each wall of the corner with its end
   * at the pointer, a closed outline with its thickness and reference side, with the shapes
   * of the drawing aid at the pointer (snap marker or guide line, and the label with length
   * and angle).
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a corner move; `null` without one. */
  readonly hint: string | null;
  /**
   * While a corner move is on, length and angle of the wall clicked from its end that stays
   * to the new end as text for the status bar (Live-Anzeige); `null` otherwise.
   */
  readonly live: string | null;
  /**
   * While a corner move is on and a length is typed, the Eingabefeld am Zeiger; `null`
   * otherwise.
   */
  readonly field: PointerField | null;
  /**
   * A click on an end point of a selected wall's axis: starts moving that end point. An end
   * point of a wall not in the scene, another hotspot and no click start nothing.
   */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a corner move; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/** One end of the corner being moved, with its wall as it is. */
interface MovingEnd {
  readonly wall: SceneWall;
  readonly end: WallEnd;
}

/**
 * The Edit Action „Ecke verschieben“ (Strecken) on the walls `walls` of a view, outside the
 * viewport: like in ArchiCAD, the end point of the axis of a selected wall that a click hit
 * goes to the next click, rounded to millimetres, through `BackendClient` („Neues Ende klicken,
 * Escape bricht ab.“, with the walls with their new ends as preview, → click); the other
 * end stays. The wall ends connected to it (Verknüpfung) of the walls in `selection` go
 * along; a partner not selected stays in place (`staying`, #208), and the kernel turns
 * the connection into a T joint or dissolves it. Like the wall tool, the
 * pointer snaps onto a wall end within the snap radius (see {@link drawingAid}), with the
 * snap marker in the preview, and the
 * corner is connected to that end and the ends connected to it; on the reference line of
 * another wall it is connected to its body (T). Beside a snap, the direction of the wall
 * clicked from its end that stays snaps onto the axes of the plan and the directions of
 * straight walls, unless Alt is held (Winkel-Einrasten); its length and angle from there
 * stand at the pointer and in {@link CornerAction.live}. Typing a length (and an angle) opens
 * the Eingabefeld am Zeiger (see {@link usePointerField}), and Enter sets the new end there
 * like a click, as when drawing a wall. Afterwards the Edit Action is off
 * and the selection stays. A click on the end itself moves nothing. The answer of the
 * backend goes to `handleChange`, which shows the message of a move the kernel blocks or of
 * an error. When it is started and the keys are up to the tools of the floor plan
 * (see `useEditActions`).
 */
function useCornerAction({
  selection,
  walls,
  aids,
  handleChange,
}: EditActionContext): CornerAction {
  const backend = useBackend();
  const units = useUnits();
  // The ends of the corner being moved, the one clicked first, and the target
  // since; `null` without a corner move.
  const [corner, setCorner] = useState<readonly MovingEnd[] | null>(null);
  // IDs of the partners not selected, whose ends stay in place.
  const [staying, setStaying] = useState<readonly string[]>([]);
  // Where the corner would go, and the wall ends it would be connected to there.
  const [target, setTarget] = useState<ConnectedPoint | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = corner !== null;
  // The other end of the wall clicked, which stays.
  const fixed = useMemo(
    () =>
      corner === null ? null : pointOf(corner[0].wall, corner[0].end === "start" ? "end" : "start"),
    [corner],
  );

  const cancel = () => {
    setCorner(null);
    setStaying([]);
    setTarget(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    return active;
  };
  const start = (hotspot: HotspotOf<"endpoint">) => {
    const wall = walls.find((candidate) => candidate.entityId === hotspot.entityId);
    if (wall === undefined) {
      return;
    }
    const { end } = hotspot;
    const ends = connectedEnds({ wall, end }, walls, selection.ids);
    setCorner(ends.moving);
    setStaying(ends.staying);
    setTarget({ point: pointOf(wall, end), connections: [] });
  };

  async function moveCorner(
    moving: MovingEnd,
    to: ConnectedPoint,
    leaving: readonly string[],
  ): Promise<void> {
    handleChange(
      await backend.moveCorner({
        corner: { wallId: moving.wall.entityId, end: moving.end },
        target: [to.point.x, to.point.y],
        connections: [...to.connections],
        ...(to.bodies?.length ? { bodies: [...to.bodies] } : {}),
        ...(leaving.length > 0 ? { staying: [...leaving] } : {}),
      }),
    );
  }

  /** Where the corner `moving` goes for the point `snapped` sets, and what it is connected to. */
  const targetOf = (moving: readonly MovingEnd[], snapped: ConnectedPoint): ConnectedPoint => {
    // The ends of the corner itself go along; it is not connected to them anew.
    const isMoving = (end: WallEndRef) =>
      moving.some((other) => other.wall.entityId === end.wallId && other.end === end.end);
    // Nor to the body of a wall whose end moves with it.
    const bodies = (snapped.bodies ?? []).filter(
      (wallId) => !moving.some((end) => end.wall.entityId === wallId),
    );
    return {
      point: snapped.point,
      connections: snapped.connections.filter((end) => !isMoving(end)),
      ...(bodies.length > 0 ? { bodies } : {}),
    };
  };

  /** Ends the corner move of `first` at `to`; a click on the end itself moves nothing. */
  const finish = (first: MovingEnd, to: ConnectedPoint) => {
    const leaving = staying;
    cancel();
    const current = pointOf(first.wall, first.end);
    if (
      to.point.x !== current.x ||
      to.point.y !== current.y ||
      to.connections.length > 0 ||
      (to.bodies?.length ?? 0) > 0
    ) {
      void moveCorner(first, to, leaving);
    }
  };

  // The Eingabefeld am Zeiger; Enter sets the new end like a click at the typed point.
  const typing = usePointerField({
    active,
    origin: fixed,
    pointer: target?.point ?? null,
    walls,
    aids,
    onEnter: (typed) => {
      if (corner !== null) {
        finish(corner[0], targetOf(corner, typed.point));
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (corner === null || fixed === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: fixed, aids, units });
    const to = targetOf(corner, aid.point);
    if (event.kind === "move") {
      setTarget(to);
      setAidPreview(aid.preview);
      setLive(aid.live?.text ?? null);
      return;
    }
    finish(corner[0], to);
  };

  // The new end the typed values set stands for the pointer in the preview.
  const end = typed?.point.point ?? target?.point ?? null;
  const endPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (corner === null || end === null) {
      return [];
    }
    const walls = corner.map(({ wall, end: moving }): PreviewShape => {
      const moved: SceneWall["axis"] = [...wall.axis];
      moved[endIndex(moving)] = [end.x, end.y];
      // The plan of the wall with the new axis, as a closed outline.
      return { kind: "polygon", points: footprint({ ...wall, axis: moved }) };
    });
    return [...walls, ...endPreview];
  }, [corner, end, endPreview]);

  const hint = !active
    ? null
    : typing.field !== null
      ? "Enter setzt das neue Ende, Tab wechselt das Feld, Escape schließt das Feld."
      : "Neues Ende klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: active ? (typed?.live?.text ?? live) : null,
    field: typing.field,
    start: (from) => {
      if (from?.hotspot.kind === "endpoint") {
        start(from.hotspot);
      }
    },
    onPointer,
    cancel,
  };
}

/**
 * `corner` and the ends of `walls` connected to it, directly or through other ends, like
 * the kernel moves them; `corner` first. Only ends of walls in `selection` go along; the
 * IDs of the other partners stay (`staying`), and nothing beyond them goes along. It
 * mirrors `connected_ends` in `crates/project-kernel/src/corner_move.rs`, so that the
 * preview shows what the kernel does; change both together.
 */
function connectedEnds(
  corner: MovingEnd,
  walls: readonly SceneWall[],
  selection: ReadonlySet<string>,
): { readonly moving: readonly MovingEnd[]; readonly staying: readonly string[] } {
  const ends = [corner];
  const staying: string[] = [];
  for (let next = 0; next < ends.length; next++) {
    const { wall, end } = ends[next];
    for (const partner of wall.connections[end]) {
      const partnerWall = walls.find((candidate) => candidate.entityId === partner.wallId);
      const known = ends.some(
        (other) => other.wall.entityId === partner.wallId && other.end === partner.end,
      );
      if (partnerWall === undefined || known) {
        continue;
      }
      if (!selection.has(partner.wallId) && partner.wallId !== corner.wall.entityId) {
        if (!staying.includes(partner.wallId)) {
          staying.push(partner.wallId);
        }
        continue;
      }
      ends.push({ wall: partnerWall, end: partner.end });
    }
  }
  return { moving: ends, staying };
}

/** The end point `end` of the axis of `wall`. */
function pointOf(wall: SceneWall, end: WallEnd): ProjectPoint {
  const [x, y] = axisPoint(wall.axis, end);
  return { x, y };
}
