import { useMemo, useState } from "react";

import type { SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction } from "../layout/contract";
import { lineCuts, wallParts } from "../plan/LineCuts";
import { alongAndAcross, axisArc, footprint, leftOfAxis } from "../plan/WallPlan";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { createdIds } from "./Changes";
import { drawingAid } from "./DrawingAid";
import type {
  EditActionContext,
  EditActionDescription,
  EditActionInstance,
  HotspotClick,
} from "./EditActions";
import { pointToMillimetres } from "./Millimetres";
import { usePointerField, type PointerField } from "./PointerField";
import { useUnits } from "./Units";

/**
 * The Edit Action „Teilen“, on the reference line of the selection, the click there the first
 * point of its line, and from its action (see {@link useSplitLineAction}).
 */
export const SPLIT_LINE_ACTION: EditActionDescription = {
  id: "split-line",
  name: "Teilen",
  icon: "split",
  shortcut: null,
  kinds: ["wall"],
  hotspots: ["referenceLine"],
  topbarOrder: 1,
  use: useSplitLineAction,
};

/** What the Edit Action „Teilen“ gives the tools of the floor plan. */
export interface SplitLineAction extends EditActionInstance {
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
   * From the first point on, length and angle of the line from it to the pointer as text for
   * the status bar (Live-Anzeige), e.g. „1.91 m · 42.9°“; `null` otherwise.
   */
  readonly live: string | null;
  /** From the first point on, while the second is typed, the Eingabefeld am Zeiger. */
  readonly field: PointerField | null;
  /**
   * Starts „Teilen“ on the selection: from the click on a reference line from which the Pet
   * Palette offers it, as the first point of the line; without one waiting for it.
   */
  readonly start: (from: HotspotClick | null) => void;
  /** Hands the Edit Action the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Cancels „Teilen“; the selection stays. Whether it was on. */
  readonly cancel: () => boolean;
}

/** The state of „Teilen“ while it is on: the first point of the line, `null` before it. */
interface Started {
  readonly first: ProjectPoint | null;
}

/**
 * The Edit Action „Teilen“ on the `selection` of a view with the walls `walls`, outside the
 * viewport, like in ArchiCAD: the selection is split at a line from two clicks, each set by the
 * drawing aid with every snap and rounded to the millimetre („Ersten Punkt der Teilungslinie
 * klicken oder auf die Bezugslinie einer ausgewählten Wand, …“, then „Zweiten Punkt der
 * Teilungslinie klicken, …“). Every selected wall whose reference line the line without end
 * crosses falls apart there (see {@link lineCuts}); the preview shows the line and the parts,
 * and length and angle from the first point stand at the pointer and in
 * {@link SplitLineAction.live}. Typing a length (and an angle) opens the Eingabefeld am Zeiger
 * for the second point (see {@link usePointerField}), and Enter splits there. As the first
 * click, a click that snaps onto the reference line of a selected wall splits
 * that wall alone there, at the line across it (radial on an arc). The change goes to the
 * backend in one Undo Step „Teilen“; its answer goes to `handleChange`, which shows the
 * message of a split the kernel refuses, e.g. a line that crosses no selected wall.
 * Afterwards the Edit Action is off, and the walls sent and their new parts are selected
 * (US 132).
 *
 * While the calling component is mounted, it offers the action „Teilen“, greyed out without
 * a selected wall, which first calls `before`, so that a begun Edit Action stops, and starts
 * it without a first point; the Pet Palette starts it on a reference line from the click (see
 * `useEditActions`).
 */
function useSplitLineAction({
  selection,
  walls,
  aids,
  before,
  handleChange,
}: EditActionContext): SplitLineAction {
  // The walls of an accepted split and their new parts are selected afterwards.
  const onSplit = selection.selectNew;
  const backend = useBackend();
  const units = useUnits();
  const [started, setStarted] = useState<Started | null>(null);
  // Where the pointer would set the second point, the shapes of the drawing aid there and
  // its live display.
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const active = started !== null;
  const first = started?.first ?? null;
  const selectedWalls = useMemo(
    () => walls.filter((wall) => selection.ids.has(wall.entityId)),
    [walls, selection.ids],
  );

  const cancel = () => {
    setStarted(null);
    setPointer(null);
    setAidPreview([]);
    setLive(null);
    typing.close();
    return active;
  };
  const start = (from: ProjectPoint | null) => {
    setStarted({ first: from === null ? null : pointToMillimetres(from) });
    setPointer(null);
    setAidPreview([]);
    setLive(null);
  };

  useAction({
    id: "split-objects",
    changesProject: true,
    icon: SPLIT_LINE_ACTION.icon,
    label: "Teilen",
    title:
      "Teilen: die Auswahl an einer Linie aus zwei Klicks teilen, oder eine Wand mit einem Klick auf ihre Bezugslinie",
    disabled: selectedWalls.length === 0,
    run: () => {
      before();
      start(null);
    },
  });

  async function split(entityIds: string[], from: ProjectPoint, to: ProjectPoint): Promise<void> {
    const result = await backend.splitObjects(entityIds, [
      [from.x, from.y],
      [to.x, to.y],
    ]);
    if (handleChange(result) === "accepted") {
      onSplit([...entityIds, ...createdIds(result)]);
    }
  }

  /**
   * Splits the selection at the line from `from` to `to`; a second point on the first sets
   * none.
   */
  const finish = (from: ProjectPoint, to: ProjectPoint) => {
    if (to.x === from.x && to.y === from.y) {
      return;
    }
    cancel();
    void split(
      selectedWalls.map((wall) => wall.entityId),
      from,
      to,
    );
  };

  // The Eingabefeld am Zeiger for the second point; Enter splits there like a click.
  const typing = usePointerField({
    active: first !== null,
    origin: first,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (first !== null) {
        finish(first, pointToMillimetres(typed.point.point));
      }
    },
  });
  const { typed } = typing;

  const onPointer = (event: ViewportPointer) => {
    if (started === null) {
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: first ?? undefined, aids, units });
    const at = pointToMillimetres(aid.point.point);
    if (event.kind === "move") {
      setPointer(at);
      setAidPreview(aid.preview);
      setLive(first === null ? null : (aid.live?.text ?? null));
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
    finish(first, at);
  };

  // The second point the typed values set stands for the pointer in the preview.
  const target = typed === null ? pointer : pointToMillimetres(typed.point.point);
  const targetPreview = typed?.preview ?? aidPreview;
  const preview = useMemo((): readonly PreviewShape[] => {
    if (first === null || target === null) {
      return targetPreview;
    }
    const [dx, dy] = [target.x - first.x, target.y - first.y];
    const length = Math.hypot(dx, dy);
    if (length === 0) {
      return targetPreview;
    }
    const from: [number, number] = [first.x, first.y];
    const to: [number, number] = [target.x, target.y];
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
      ...targetPreview,
    ];
  }, [first, target, targetPreview, selectedWalls]);

  const hint =
    started === null
      ? null
      : started.first === null
        ? "Ersten Punkt der Teilungslinie klicken oder auf die Bezugslinie einer ausgewählten Wand, Escape bricht ab."
        : typing.field !== null
          ? "Enter teilt, Tab wechselt das Feld, Escape schließt das Feld."
          : "Zweiten Punkt der Teilungslinie klicken, Escape bricht ab.";
  return {
    active,
    preview,
    hint,
    live: first === null ? null : (typed?.live?.text ?? live),
    field: typing.field,
    start: (from) => start(from?.hotspot.kind === "referenceLine" ? from.hotspot.point : null),
    onPointer,
    cancel,
  };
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
