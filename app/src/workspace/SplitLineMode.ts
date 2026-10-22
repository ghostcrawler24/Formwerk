import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { lineCuts, wallParts } from "../plan/LineCuts";
import { alongAndAcross, axisArc, footprint, leftOfAxis } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { drawingAid } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { pointToMillimetres } from "./Millimetres";
import type { Selection } from "./Selection";

/** What the mode „Teilen“ gives the tools of the floor plan. */
export interface SplitLineMode {
  /** Whether „Teilen“ is on: from its start until the line is complete or it is cancelled. */
  readonly active: boolean;
  /**
   * The preview once the first point of the line is set: the line without end through it and
   * the pointer, and the plan of each part of every selected wall it crosses.
   */
  readonly preview: readonly PreviewShape[];
  /** What the hint text says: the next step of „Teilen“; `null` while it is off. */
  readonly hint: string | null;
  /**
   * Starts „Teilen“ on the selection: with `first`, e.g. the click on a reference line from
   * which the Pet Palette offers it, as the first point of the line; with `null` waiting for
   * it.
   */
  readonly start: (first: ProjectPoint | null) => void;
  /** Hands the mode the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels „Teilen“; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/** The state of „Teilen“ while it is on: the first point of the line, `null` before it. */
interface Started {
  readonly first: ProjectPoint | null;
}

/**
 * The mode „Teilen“ on the `selection` of a view with the walls `walls`, outside the
 * viewport, like in ArchiCAD: the selection is split at a line from two clicks, each set by the
 * drawing aid with every snap and rounded to the millimetre („Ersten Punkt der Teilungslinie
 * klicken oder auf die Bezugslinie einer ausgewählten Wand, …“, then „Zweiten Punkt der
 * Teilungslinie klicken, …“). Every selected wall whose reference line the line without end
 * crosses falls apart there (see {@link lineCuts}); the preview shows the line and the parts.
 * As the first click, a click that snaps onto the reference line of a selected wall splits
 * that wall alone there, at the line across it (radial on an arc). The change goes to the
 * backend in one Undo Step „Teilen“; its answer goes to `handleChange`, which shows the
 * message of a split the kernel refuses, e.g. a line that crosses no selected wall.
 * Afterwards the mode is off and the selection stays.
 *
 * While the calling component is mounted, it offers the action „Teilen“, greyed out without
 * a selected wall, which first calls `onStart`, so that a begun mode stops, and starts it
 * without a first point; the Pet Palette starts it on a reference line from the click (see
 * `useTools`).
 */
export function useSplitLineMode({
  selection,
  walls,
  aids,
  onStart,
  handleChange,
}: {
  selection: Selection;
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
  onStart: () => void;
  handleChange: ChangeHandler;
}): SplitLineMode {
  const backend = useBackend();
  const [started, setStarted] = useState<Started | null>(null);
  // Where the pointer would set the second point, and the shapes of the drawing aid there.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const active = started !== null;
  const selectedWalls = useMemo(
    () => walls.filter((wall) => selection.ids.has(wall.entityId)),
    [walls, selection.ids],
  );

  const cancel = () => {
    setStarted(null);
    setPointer(null);
    setAidPreview([]);
    return active;
  };
  const start = (first: ProjectPoint | null) => {
    setStarted({ first: first === null ? null : pointToMillimetres(first) });
    setPointer(null);
    setAidPreview([]);
  };

  useAction({
    id: "split-objects",
    label: "Teilen",
    title:
      "Teilen: die Auswahl an einer Linie aus zwei Klicks teilen, oder eine Wand mit einem Klick auf ihre Bezugslinie",
    disabled: selectedWalls.length === 0,
    run: () => {
      onStart();
      start(null);
    },
  });

  async function split(entityIds: string[], from: ProjectPoint, to: ProjectPoint): Promise<void> {
    handleChange(
      await backend.splitObjects(entityIds, [
        [from.x, from.y],
        [to.x, to.y],
      ]),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (started === null) {
      return;
    }
    const { first } = started;
    const aid = drawingAid({ pointer: event, walls, origin: first ?? undefined, aids });
    const at = pointToMillimetres(aid.point.point);
    if (event.kind === "move") {
      setPointer(at);
      setAidPreview(aid.preview);
      return;
    }
    if (first === null) {
      const onLine = selectedWalls.find((wall) => aid.point.bodies?.includes(wall.entityId));
      if (onLine === undefined) {
        setStarted({ first: at });
        return;
      }
      cancel();
      const across = acrossAt(onLine, at);
      void split([onLine.entityId], at, { x: at.x + across.x, y: at.y + across.y });
      return;
    }
    if (at.x === first.x && at.y === first.y) {
      return;
    }
    cancel();
    void split(
      selectedWalls.map((wall) => wall.entityId),
      first,
      at,
    );
  };

  const first = started?.first ?? null;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (first === null || pointer === null) {
      return aidPreview;
    }
    const [dx, dy] = [pointer.x - first.x, pointer.y - first.y];
    const length = Math.hypot(dx, dy);
    if (length === 0) {
      return aidPreview;
    }
    const from: [number, number] = [first.x, first.y];
    const to: [number, number] = [pointer.x, pointer.y];
    const parts = selectedWalls.flatMap((wall) => {
      const cuts = lineCuts(wall, from, to);
      return cuts.length === 0
        ? []
        : wallParts(wall, cuts).map(
            (part): PreviewShape => ({
              kind: "polygon",
              points: footprint({ ...wall, ...part, arcAngle: part.arcAngle ?? 0 }),
            }),
          );
    });
    return [
      {
        kind: "guideLine",
        point: first,
        direction: { x: dx / length, y: dy / length },
        text: "Teilen",
      },
      ...parts,
      ...aidPreview,
    ];
  }, [first, pointer, aidPreview, selectedWalls]);

  const hint =
    started === null
      ? null
      : started.first === null
        ? "Ersten Punkt der Teilungslinie klicken oder auf die Bezugslinie einer ausgewählten Wand, Escape bricht ab."
        : "Zweiten Punkt der Teilungslinie klicken, Escape bricht ab.";
  return { active, preview, hint, start, onPointer, cancel };
}

/**
 * The unit vector across the reference line of `wall` at `point` on it: to the left of a
 * straight axis, or radial on an arc.
 */
function acrossAt(wall: SceneWall, point: ProjectPoint): ProjectPoint {
  const arc = axisArc(wall);
  if (arc === null) {
    return leftOfAxis(wall.axis);
  }
  const { along } = alongAndAcross(wall, point);
  const angle = arc.startAngle + (Math.sign(arc.sweep) * along) / arc.radius;
  return { x: Math.cos(angle), y: Math.sin(angle) };
}
