import { useMemo, useState } from "react";

import type { SceneOpening, SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid } from "./DrawingAid";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { pointBeside, wallLength } from "../plan/WallPlan";
import { snapOpening, type OpeningSnapFound } from "./OpeningSnap";
import { usePointerField, type PointerField } from "./PointerField";
import { lengthWithSymbol, useUnits } from "./Units";

/**
 * The Edit Action „Entlang der Wand verschieben“ (#337), on the body of a selected window or
 * door, the click there its reference point (see {@link useMoveAlongAction}). On a selection
 * of openings it is the only action of the Pet Palette; the walls have their own.
 */
export const MOVE_ALONG_ACTION: EditActionDescription = {
  id: "move-along",
  name: "Entlang der Wand verschieben",
  icon: "move-along",
  shortcut: null,
  kinds: ["window", "door"],
  hotspots: ["body"],
  use: useMoveAlongAction,
};

/** What the Edit Action „Entlang der Wand verschieben“ gives the tools of the floor plan. */
export interface MoveAlongAction extends EditActionInstance {
  /** Whether a move is on: from its start until the target point or until it is cancelled. */
  readonly active: boolean;
  /**
   * The preview while a move is on: the line from the reference point to the pointer and the
   * outline of each opening where it stands afterwards, moved along its wall, with the shapes
   * of the drawing aid.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of a move; `null` without one. */
  readonly hint: string | null;
  /**
   * While a move is on, how far the first opening moves along its wall as text for the status
   * bar (Live-Anzeige), e.g. „0.30 m“; `null` otherwise.
   */
  readonly live: string | null;
  /** While a move is on and a distance is typed, the Eingabefeld am Zeiger; `null` otherwise. */
  readonly field: PointerField | null;
  /**
   * A click on the body of a selected opening: starts a move of the selection from the
   * reference point, that click as the drawing aid sets it. Without a click, or with a
   * selection that is not only openings, nothing starts.
   */
  readonly start: (from: HotspotClick | null) => void | false;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels a move, with its reference point; the selection stays. Whether one was on. */
  readonly cancel: () => boolean;
}

/**
 * The Edit Action „Entlang der Wand verschieben“ on the openings selected in a view, outside
 * the viewport: the reference point (the click on the body that started it) and the target
 * point (the next click) move each selected window and door along its own wall by the part of
 * the way between the two points that runs along the wall, to the millimetre, through
 * `BackendClient` in one change („Zielpunkt klicken, Escape bricht ab.“, with the preview, →
 * click). With a Markierungsbereich only those in it move (#473). Only the distance of the
 * centre changes; the points are set by the drawing aid, as with „Verschieben“; the first opening's new centre snaps to the middle of the wall, to the
 * same gaps and edges of the openings that stay and to their flushes (see `OpeningSnap.ts`),
 * and the others keep their way relative to it. Typing a distance (and an angle) opens the Eingabefeld am Zeiger (see
 * {@link usePointerField}), and Enter moves there. Afterwards the Edit Action is off and the
 * selection stays; an opening that then reaches beyond its wall is allowed (ADR 0018), one off
 * its wall and an overlap are blocked, and the answer of the backend goes to `handleChange`, which shows the message.
 */
function useMoveAlongAction({
  selection,
  walls,
  openings = [],
  aids,
  handleChange,
  subjects: limited,
}: EditActionContext): MoveAlongAction {
  const backend = useBackend();
  const units = useUnits();
  // The reference point of the move, and the target since; `null` without a move.
  const [reference, setReference] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  // The openings selected when the move started, in the Markierungsbereich if there is one.
  const [subjects, setSubjects] = useState<readonly SceneOpening[]>([]);
  const active = reference !== null;

  const cancel = () => {
    setReference(null);
    setPointer(null);
    setAidPreview([]);
    typing.close();
    return active;
  };
  const start = (from: HotspotClick | null) => {
    if (from === null) {
      return;
    }
    const selected = openings.filter(({ entityId }) => selection.ids.has(entityId));
    if (selected.length === 0 || selected.length !== selection.ids.size) {
      return;
    }
    const inside = limited();
    if (inside === null) {
      return false;
    }
    const { point } = drawingAid({ pointer: from.pointer, walls, aids }).point;
    setReference(point);
    setPointer(point);
    setSubjects(selected.filter(({ entityId }) => inside.includes(entityId)));
  };

  const finish = (from: ProjectPoint, target: ProjectPoint) => {
    const moves = snappedMoves(subjects, from, target, walls, openings).moves.filter(
      ({ along }) => along !== 0,
    );
    cancel();
    if (moves.length > 0) {
      void backend
        .moveOpenings(
          moves.map(({ opening, along }) => ({
            entityId: opening.entityId,
            centerDistance: roundToMillimetre(opening.centerDistance + along),
          })),
        )
        .then(handleChange);
    }
  };

  // The Eingabefeld am Zeiger; Enter moves to the typed target like a click there.
  const typing = usePointerField({
    active,
    origin: reference,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (reference !== null) {
        finish(reference, typed.point.point);
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (reference === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: reference, aids, units });
    if (event.kind === "move") {
      setPointer(aid.point.point);
      setAidPreview(aid.preview);
      return;
    }
    finish(reference, aid.point.point);
  };

  // The target the typed values set stands for the pointer in the preview.
  const target = typed?.point.point ?? pointer;
  const targetPreview = typed?.preview ?? aidPreview;
  const snapped = useMemo(
    () =>
      reference === null || target === null
        ? null
        : snappedMoves(subjects, reference, target, walls, openings, typed === null),
    [reference, target, subjects, walls, openings, typed],
  );
  const moves = snapped?.moves ?? [];
  const preview = useMemo((): readonly PreviewShape[] => {
    if (reference === null || target === null) {
      return [];
    }
    return [
      { kind: "line", start: reference, end: target },
      ...moves.map(
        ({ opening, direction, along }): PreviewShape => ({
          kind: "outlines",
          entityIds: [opening.entityId],
          offset: { x: direction[0] * along, y: direction[1] * along },
        }),
      ),
      ...targetPreview,
      ...(snapped?.marker == null ? [] : [snapped.marker]),
    ];
  }, [reference, target, moves, targetPreview, snapped]);

  const hint = !active
    ? null
    : typing.field !== null
      ? "Enter verschiebt, Tab wechselt das Feld, Escape schließt das Feld."
      : "Zielpunkt klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: active && moves.length > 0 ? lengthWithSymbol(moves[0].along, units) : null,
    field: typing.field,
    start,
    onPointer,
    cancel,
  };
}

/** How far an opening moves along its wall, and the direction of the wall there. */
interface AlongMove {
  readonly opening: SceneOpening;
  /** The unit vector along the axis of its wall, from its start towards its end, in plan. */
  readonly direction: readonly [number, number];
  /** The part of the way that runs along the wall, in metres, to the millimetre; signed. */
  readonly along: number;
}

/**
 * The way from `from` to `to` for each of `openings`, projected onto its wall: the direction
 * of the chord between its two ends, which is the wall's axis there (on an arc wall the chord
 * of the opening).
 */
function alongTheirWalls(
  openings: readonly SceneOpening[],
  from: ProjectPoint,
  to: ProjectPoint,
): readonly AlongMove[] {
  const [dx, dy] = [to.x - from.x, to.y - from.y];
  return openings.flatMap((opening): AlongMove[] => {
    const [[startX, startY], [endX, endY]] = opening.ends;
    const length = Math.hypot(endX - startX, endY - startY);
    if (!(length > 0)) {
      return [];
    }
    const direction: [number, number] = [(endX - startX) / length, (endY - startY) / length];
    return [
      {
        opening,
        direction,
        along: roundToMillimetre(dx * direction[0] + dy * direction[1]),
      },
    ];
  });
}

/**
 * {@link alongTheirWalls}, with the way of every opening corrected so that the first one's new
 * centre snaps (see {@link snapOpening}) to the middle of its wall, to the gaps, edges and
 * flushes of the other openings of the wall not among `subjects`; the `marker` of the snap, if
 * any. With `snapping` false (a typed target) nothing snaps.
 */
function snappedMoves(
  subjects: readonly SceneOpening[],
  from: ProjectPoint,
  to: ProjectPoint,
  walls: readonly SceneWall[],
  openings: readonly SceneOpening[],
  snapping = true,
): { moves: readonly AlongMove[]; marker: PreviewShape | null } {
  const moves = alongTheirWalls(subjects, from, to);
  const [first] = moves;
  const wall = first === undefined ? undefined : walls.find(({ entityId }) => entityId === first.opening.hostId);
  if (!snapping || first === undefined || wall === undefined) {
    return { moves, marker: null };
  }
  const { opening } = first;
  const staying = openings.filter(
    (other) =>
      other.hostId === opening.hostId && !subjects.some(({ entityId }) => entityId === other.entityId),
  );
  const found = snapOpening({
    centre: opening.centerDistance + first.along,
    width: opening.width,
    bottom: opening.bottom,
    top: opening.top,
    wallLength: wallLength(wall),
    neighbours: staying,
  });
  if (found.snap === null) {
    return { moves, marker: null };
  }
  const correction = roundToMillimetre(found.centre - opening.centerDistance) - first.along;
  return {
    moves: moves.map((move) => ({ ...move, along: roundToMillimetre(move.along + correction) })),
    marker: snapMarker(wall, found.snap),
  };
}

/** The marker of `snap` at its place along `wall`, on the axis. */
function snapMarker(wall: SceneWall, snap: OpeningSnapFound): PreviewShape {
  const [x, y] = pointBeside(wall, snap.along, 0);
  return { kind: "snapMarker", snap: snap.kind, point: { x, y }, text: snap.text };
}

/** `metres` rounded to the millimetre, without a negative zero. */
function roundToMillimetre(metres: number): number {
  return Math.round(metres * 1000) / 1000 + 0;
}
